//! Finding the best deals (ADR 0012). Every source station is paired with every delivery system it
//! reaches, each pair gets an upper bound on its profit, and pairs are filled exactly in order of
//! that bound until no other can beat what was found. Near-identical deals are merged.

use super::fill::{Ask, Bid, Candidate, Fill, Share, Sold, fill};
use super::flags::{Flags, NEW_SECONDS, is_far_above};
use super::steady::{Asks, LOWEST_NEAR, steady};
use super::tax::{StationTax, Taxes};
use super::{Deal, Limits, Line, Other, Params, SortKey, Spot, per_jump};
use crate::esi::markets::{FIRST_STRUCTURE_ID, MarketOrder, Side};
use crate::graph::{Graph, UNREACHABLE};
use crate::market::query::{Ends, Query};
use crate::market::reach::Reach;
use crate::market::snapshot::Snapshot;
use crate::static_data::StaticData;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// How many pairs are filled at once. Fixed, so the result does not depend on the machine.
const CHUNK: usize = 64;

/// The most other delivery places kept for one deal.
const MOST_OTHERS: usize = 20;

/// The share of its profit a deal has in common with a better one to be the same haul.
const SAME_HAUL: f64 = 0.8;

/// Bounds are raised by this much, so rounding never makes one too low.
const ROUND_UP: f64 = 1.0 + 1e-9;

/// What a search looks at.
#[derive(Clone, Copy)]
pub struct Market<'a> {
    pub statics: &'a StaticData,
    pub graph: &'a Graph,
    pub reach: &'a Reach,
    pub snapshot: &'a Snapshot,
    /// CCP's average price by type.
    pub averages: &'a HashMap<i32, f64>,
    /// The stations with a sales tax of their own.
    pub taxes: &'a [StationTax],
    /// In unix seconds.
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    /// Best first.
    pub deals: Vec<Deal>,
    /// How many pairs of a source station and a delivery system could be profitable.
    pub pairs: usize,
    /// How many of them had to be filled.
    pub filled: usize,
}

/// A type's sell orders at one station, a range of the snapshot's list.
struct Offer {
    kind: usize,
    start: usize,
    end: usize,
    /// The cheapest.
    ask: f64,
    units: f64,
}

struct Source {
    station: i64,
    number: usize,
    /// By kind.
    offers: Vec<Offer>,
}

/// A type with orders on both sides.
struct Kind<'a> {
    type_id: i32,
    volume: f64,
    sells: &'a [MarketOrder],
    /// The buy orders the search may sell to, highest first: NPC buy orders only with
    /// `include_npc` (ADR 0029). Everything below reads this list, so this is the one place that
    /// decides.
    buys: Vec<&'a MarketOrder>,
    /// The delivery systems with a buyer, by the most that is left of a sale there.
    wanted: Vec<Wanted>,
    /// The regions with exactly one buy order.
    lone_buy: BTreeSet<i32>,
    /// What is for sale in each region, when a bid filter compares with it.
    asks: HashMap<i32, Asks>,
}

/// What a delivery system wants of a type.
#[derive(Clone, Copy)]
struct Wanted {
    system: usize,
    /// The highest price.
    bid: f64,
    /// What is left of it after the lowest tax there.
    net: f64,
    units: f64,
}

/// A type, and its offers with the station and the system each is in.
type Built<'a> = (Kind<'a>, Vec<(i64, usize, Offer)>);

/// An offer, and the buy orders that reach the delivery system.
type Item<'a> = (&'a Offer, Vec<&'a MarketOrder>);

/// A source station and a delivery system, with the most its deals can score.
#[derive(Clone, Copy)]
struct Pair {
    bound: f64,
    source: u32,
    system: u32,
    jumps: u16,
}

/// What a pair's items add up to, before it is capped by the limits.
#[derive(Clone, Copy, Default)]
struct Sum {
    profit: f64,
    per_m3: f64,
    per_cost: f64,
    per_sale: f64,
}

pub fn search(market: &Market, query: &Query, ends: &Ends, params: &Params) -> Found {
    search_in_chunks(market, query, ends, params, CHUNK)
}

fn search_in_chunks(
    market: &Market,
    query: &Query,
    ends: &Ends,
    params: &Params,
    size: usize,
) -> Found {
    search_in_chunks_with(market, query, ends, params, size, &[]).0
}

/// [`search`], and for each of `extra`, the pair of a source and a delivery place, what
/// [`between`] gives, from the index the search built. A pair needs both of its ends among `ends`,
/// as one that the search covers does, or it has no deal here.
pub fn search_with(
    market: &Market,
    query: &Query,
    ends: &Ends,
    params: &Params,
    extra: &[(Spot, Spot)],
) -> (Found, Vec<Option<Deal>>) {
    search_in_chunks_with(market, query, ends, params, CHUNK, extra)
}

fn search_in_chunks_with(
    market: &Market,
    query: &Query,
    ends: &Ends,
    params: &Params,
    size: usize,
    extra: &[(Spot, Spot)],
) -> (Found, Vec<Option<Deal>>) {
    let index = Index::new(market, ends, params);
    let mut pairs = index.pairs(market, query, params);
    pairs.par_sort_unstable_by(|a, b| {
        b.bound
            .total_cmp(&a.bound)
            .then((a.source, a.system).cmp(&(b.source, b.system)))
    });
    let mut best = Best::new(params);
    let mut filled = 0;
    let mut chunks = pairs.chunks(size).peekable();
    while let Some(chunk) = chunks.next() {
        filled += chunk.len();
        let deals: Vec<Vec<Deal>> = chunk
            .par_iter()
            .map(|pair| index.deals(market, params, pair, None))
            .collect();
        best.add(deals.into_iter().flatten());
        // No deal still to come scores above the next bound, so those that do are settled.
        let next = chunks
            .peek()
            .map_or(f64::NEG_INFINITY, |chunk| chunk[0].bound);
        if best.settle(next) {
            break;
        }
    }
    let found = Found {
        deals: best.finish(),
        pairs: pairs.len(),
        filled,
    };
    let deals = extra
        .iter()
        .map(|&(from, to)| index.between(market, query, params, from, to))
        .collect();
    (found, deals)
}

/// The deal between two places that `search` would find there, whether or not it would list it.
/// `None` when nothing is profitable or the minimums are not met.
pub fn between(
    market: &Market,
    query: &Query,
    params: &Params,
    from: Spot,
    to: Spot,
) -> Option<Deal> {
    between_each(market, query, params, &[(from, to)])
        .pop()
        .flatten()
}

/// [`between`] for each of `pairs`, from one index that has all their ends, so that the orders
/// are gone over once whatever the number of pairs.
pub fn between_each(
    market: &Market,
    query: &Query,
    params: &Params,
    pairs: &[(Spot, Spot)],
) -> Vec<Option<Deal>> {
    if pairs.is_empty() {
        return Vec::new();
    }
    let numbers = |end: fn(&(Spot, Spot)) -> Spot| -> Vec<usize> {
        let numbers = pairs
            .iter()
            .filter_map(|pair| market.graph.number(end(pair).system));
        numbers.collect::<BTreeSet<usize>>().into_iter().collect()
    };
    let ends = Ends {
        sources: numbers(|pair| pair.0),
        destinations: numbers(|pair| pair.1),
    };
    let index = Index::new(market, &ends, params);
    pairs
        .iter()
        .map(|&(from, to)| index.between(market, query, params, from, to))
        .collect()
}

/// The deals that `search` would find for each item if it were the only one on the market: the
/// best `params.depth` hauls of it alone in the hold, merged as the search merges them. Items without
/// a profitable haul are left out (ADR 0015).
pub fn alone(
    market: &Market,
    query: &Query,
    ends: &Ends,
    params: &Params,
) -> BTreeMap<i32, Vec<Deal>> {
    let index = Index::new(market, ends, params);
    let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
    // Every kind needs them, so each source system's are found once.
    let systems: BTreeSet<usize> = index.sources.iter().map(|source| source.number).collect();
    let distances: HashMap<usize, Vec<u16>> = systems
        .into_par_iter()
        .map(|number| {
            let found = market
                .graph
                .distances(&[number], query.route_security, limit);
            (number, found)
        })
        .collect();
    let mut offers: Vec<Vec<(usize, &Offer)>> = vec![Vec::new(); index.kinds.len()];
    for (number, source) in index.sources.iter().enumerate() {
        for offer in &source.offers {
            offers[offer.kind].push((number, offer));
        }
    }
    offers
        .into_par_iter()
        .enumerate()
        .filter_map(|(kind, offers)| {
            let mut pairs = Vec::new();
            for (source, offer) in offers {
                let distances = &distances[&index.sources[source].number];
                let mut sums: HashMap<usize, Sum> = HashMap::new();
                index.add(&mut sums, offer, distances, &params.limits);
                pairs.extend(sums.into_iter().filter_map(|(system, sum)| {
                    bounded(sum, source, system, distances[system], params)
                }));
            }
            pairs.sort_unstable_by(|a, b| {
                b.bound
                    .total_cmp(&a.bound)
                    .then((a.source, a.system).cmp(&(b.source, b.system)))
            });
            let mut best = Best::new(params);
            for (at, pair) in pairs.iter().enumerate() {
                best.add(index.deals(market, params, pair, Some(kind)).into_iter());
                let next = pairs
                    .get(at + 1)
                    .map_or(f64::NEG_INFINITY, |next| next.bound);
                if best.settle(next) {
                    break;
                }
            }
            let deals = best.finish();
            (!deals.is_empty()).then(|| (index.kinds[kind].type_id, deals))
        })
        .collect()
}

/// The pair of a source and a delivery system with the most its deals can score, when they can be
/// profitable and meet the minimums.
///
/// Every deal of the pair has its jumps, so the extra cost (ADR 0034) is taken from the bound of
/// the profit as it is from the deal's: subtracting the same amount from a larger number leaves the
/// larger one. The return and the profit per m³ keep the bounds of the profit before it, which are
/// looser: the extra lowers a profit and raises a cost, and the goods' cost is not known here.
fn bounded(sum: Sum, source: usize, system: usize, jumps: u16, params: &Params) -> Option<Pair> {
    let limits = &params.limits;
    let profit = sum
        .profit
        .min(limits.cargo * sum.per_m3)
        .min(limits.budget * sum.per_cost)
        .min(limits.collateral * sum.per_sale)
        * ROUND_UP
        - params.extra.of(jumps);
    let roi = sum.per_cost * ROUND_UP;
    let bound = match params.sort {
        SortKey::ProfitPerJump => per_jump(profit, jumps),
        SortKey::Profit => profit,
        SortKey::Roi => roi,
        SortKey::ProfitPerM3 => sum.per_m3 * ROUND_UP,
    };
    (profit >= params.min_profit && roi >= params.min_roi).then_some(Pair {
        bound,
        source: source as u32,
        system: system as u32,
        jumps,
    })
}

struct Index<'a> {
    kinds: Vec<Kind<'a>>,
    sources: Vec<Source>,
    /// For each delivery system, the kinds wanted there.
    wanted_at: Vec<Vec<u32>>,
    taxes: Taxes,
    /// For each system, the most of a sale that is left there after tax. Bounds use it, since a
    /// place with a lower tax than the others has to be found too.
    keeps: Vec<f64>,
}

impl<'a> Index<'a> {
    fn new(market: &Market<'a>, ends: &Ends, params: &Params) -> Self {
        let taxes = Taxes::new(market.taxes, market.statics, params.tax, market.now);
        let keeps: Vec<f64> = (0..market.graph.len())
            .map(|number| 1.0 - taxes.lowest_in(market.graph.id(number)))
            .collect();
        // Of every system something can be delivered to.
        let most = ends.destinations.iter().map(|&number| keeps[number]);
        let most = most.fold(1.0 - params.tax, f64::max);
        let members = |numbers: &[usize]| {
            let mut set = vec![false; market.graph.len()];
            numbers.iter().for_each(|&number| set[number] = true);
            set
        };
        let (is_source, is_destination) = (members(&ends.sources), members(&ends.destinations));
        let types: Vec<(&i32, &Vec<MarketOrder>)> = market.snapshot.sells.iter().collect();
        let built: Vec<Built> = types
            .into_par_iter()
            .filter_map(|(&type_id, sells)| {
                let all = market.snapshot.buys.get(&type_id)?;
                let volume = market.statics.item(type_id)?.volume;
                if volume > params.limits.cargo {
                    return None;
                }
                let buys: Vec<&MarketOrder> =
                    all.iter().filter(|order| params.sells_to(order)).collect();
                let highest = buys.first()?.price * most;
                let mut offers = Vec::new();
                let mut start = 0;
                for group in sells.chunk_by(|a, b| a.location_id == b.location_id) {
                    let end = start + group.len();
                    let number = market.graph.number(group[0].system_id);
                    if let Some(number) = number
                        && is_source[number]
                        && group[0].price < highest
                    {
                        let offer = Offer {
                            kind: 0,
                            start,
                            end,
                            ask: group[0].price,
                            units: group.iter().map(|o| f64::from(o.volume_remain)).sum(),
                        };
                        offers.push((group[0].location_id, number, offer));
                    }
                    start = end;
                }
                let lowest = offers.iter().map(|o| o.2.ask).min_by(f64::total_cmp)?;
                let mut wanted: HashMap<usize, (f64, f64)> = HashMap::new();
                for order in buys.iter().take_while(|order| order.price * most > lowest) {
                    market.reach.for_each_system(order, |number| {
                        if is_destination[number] && order.price * keeps[number] > lowest {
                            let entry = wanted.entry(number).or_insert((order.price, 0.0));
                            entry.1 += f64::from(order.volume_remain);
                        }
                    });
                }
                if wanted.is_empty() {
                    return None;
                }
                let mut wanted: Vec<Wanted> = wanted
                    .into_iter()
                    .map(|(system, (bid, units))| Wanted {
                        system,
                        bid,
                        net: bid * keeps[system],
                        units,
                    })
                    .collect();
                wanted
                    .sort_unstable_by(|a, b| b.net.total_cmp(&a.net).then(a.system.cmp(&b.system)));
                let lone_buy = lone_regions(buys.iter().copied(), market.graph);
                let kind = Kind {
                    type_id,
                    volume,
                    sells,
                    buys,
                    wanted,
                    lone_buy,
                    asks: match params.bids.needs_asks() {
                        true => asks_by_region(sells, market.graph),
                        false => HashMap::new(),
                    },
                };
                Some((kind, offers))
            })
            .collect();

        let mut kinds = Vec::with_capacity(built.len());
        let mut sources: Vec<Source> = Vec::new();
        let mut source_at: HashMap<i64, usize> = HashMap::new();
        let mut wanted_at = vec![Vec::new(); market.graph.len()];
        for (number, (kind, offers)) in built.into_iter().enumerate() {
            for wanted in &kind.wanted {
                wanted_at[wanted.system].push(number as u32);
            }
            for (station, system, offer) in offers {
                let source = *source_at.entry(station).or_insert_with(|| {
                    sources.push(Source {
                        station,
                        number: system,
                        offers: Vec::new(),
                    });
                    sources.len() - 1
                });
                sources[source].offers.push(Offer {
                    kind: number,
                    ..offer
                });
            }
            kinds.push(kind);
        }
        Self {
            kinds,
            sources,
            wanted_at,
            taxes,
            keeps,
        }
    }

    /// The deal between two places that `search` would find there, from this index, which has
    /// both places among its ends.
    fn between(
        &self,
        market: &Market,
        query: &Query,
        params: &Params,
        from: Spot,
        to: Spot,
    ) -> Option<Deal> {
        let source = market.graph.number(from.system)?;
        let system = market.graph.number(to.system)?;
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        let distances = market
            .graph
            .distances(&[source], query.route_security, limit);
        if distances[system] == UNREACHABLE {
            return None;
        }
        let at = |source: &Source| source.station == from.location;
        let pair = Pair {
            bound: f64::INFINITY,
            source: self.sources.iter().position(at)? as u32,
            system: system as u32,
            jumps: distances[system],
        };
        let items = self.items(market, params, &pair, None);
        self.deal(market, params, &pair, &items, to.location)
    }

    /// Every pair that can be profitable and meet the minimums, with its bound.
    fn pairs(&self, market: &Market, query: &Query, params: &Params) -> Vec<Pair> {
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        (0..self.sources.len())
            .into_par_iter()
            .flat_map_iter(|source_index| {
                let source = &self.sources[source_index];
                let distances =
                    market
                        .graph
                        .distances(&[source.number], query.route_security, limit);
                let mut sums: HashMap<usize, Sum> = HashMap::new();
                for offer in &source.offers {
                    self.add(&mut sums, offer, &distances, &params.limits);
                }
                sums.into_iter().filter_map(move |(system, sum)| {
                    bounded(sum, source_index, system, distances[system], params)
                })
            })
            .collect()
    }

    /// Adds what an offer can earn in each delivery system that it reaches to `sums`.
    fn add(
        &self,
        sums: &mut HashMap<usize, Sum>,
        offer: &Offer,
        distances: &[u16],
        limits: &Limits,
    ) {
        let kind = &self.kinds[offer.kind];
        for &Wanted {
            system,
            bid,
            net,
            units,
        } in &kind.wanted
        {
            let margin = net - offer.ask;
            if margin <= 0.0 {
                break;
            }
            if distances[system] == UNREACHABLE {
                continue;
            }
            let room = (limits.cargo / kind.volume)
                .min(limits.budget / offer.ask)
                .min(limits.collateral / bid);
            let sum = sums.entry(system).or_default();
            sum.profit += margin * offer.units.min(units).min(room);
            sum.per_m3 = sum.per_m3.max(margin / kind.volume);
            sum.per_cost = sum.per_cost.max(margin / offer.ask);
            sum.per_sale = sum.per_sale.max(margin / bid);
        }
    }

    /// The offers of a pair's source that have buy orders reaching its delivery system, with them.
    /// With `only`, the offer of that kind alone.
    fn items(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        only: Option<usize>,
    ) -> Vec<Item<'_>> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let keep = self.keeps[system];

        // The offers of kinds wanted in the delivery system. Both lists are in order of kind.
        let mut wanted = self.wanted_at[system]
            .iter()
            .map(|&kind| kind as usize)
            .peekable();
        let mut items: Vec<Item> = Vec::new();
        let offers = source.offers.iter();
        for offer in offers.filter(|offer| only.is_none_or(|kind| kind == offer.kind)) {
            while wanted.next_if(|&kind| kind < offer.kind).is_some() {}
            if wanted.peek() != Some(&offer.kind) {
                continue;
            }
            let kind = &self.kinds[offer.kind];
            let buys: Vec<&MarketOrder> = kind
                .buys
                .iter()
                .copied()
                .take_while(|order| order.price * keep > lowest_bid(offer.ask, params))
                .filter(|order| market.reach.reaches(order, system))
                .collect();
            if !buys.is_empty() {
                items.push((offer, buys));
            }
        }
        items
    }

    /// The deals of one pair: one for each place of the delivery system whose buy orders or tax
    /// differ.
    fn deals(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        only: Option<usize>,
    ) -> Vec<Deal> {
        let items = self.items(market, params, pair, only);
        self.places(market, params, pair, &items)
            .into_iter()
            .filter_map(|place| self.deal(market, params, pair, &items, place))
            .collect()
    }

    /// The places of a pair's delivery system to fill: those with buy orders, those with a tax of
    /// their own, and an NPC station that stands for the rest of them (ADR 0024).
    fn places(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        items: &[Item],
    ) -> BTreeSet<i64> {
        let source = self.sources[pair.source as usize].station;
        let here = market.graph.id(pair.system as usize);
        let stations = market
            .statics
            .system(here)
            .map_or(&[][..], |system| &system.stations);
        // One with a tax of its own has another profit, so it stands for itself alone.
        let (own_tax, usual): (Vec<i64>, Vec<i64>) = stations
            .iter()
            .filter(|&&id| id != source)
            .partition(|&&id| self.taxes.own(id).is_some());
        let mut places: BTreeSet<i64> = own_tax.into_iter().collect();
        let own = items
            .iter()
            .flat_map(|(_, buys)| buys)
            .filter(|order| order.system_id == here && order.location_id != source);
        places.extend(own.map(|order| order.location_id));

        // NPC stations without orders that only they can fill all have the same ones, so one stands
        // for them. It is the first, unless that has such orders itself.
        let Some(&first) = usual.first() else {
            return places;
        };
        if places.insert(first) {
            return places;
        }
        let (alone, shared) = self.only_there(market, params, pair, items);
        let stands = |id: i64| {
            id < FIRST_STRUCTURE_ID && self.taxes.own(id).is_none() && !alone.contains(&id)
        };
        if shared && !places.iter().any(|&id| stands(id)) {
            places.extend(usual.into_iter().find(|&id| stands(id)));
        }
        places
    }

    /// The places with orders that can be filled nowhere else, and whether there are any that earn
    /// something at every NPC station with the usual tax.
    ///
    /// Orders that have no part in a fill there are passed over: those the flag toggle leaves out,
    /// and those too low. What a bid filter leaves out is not, since it decides what else is. With
    /// one, an order just below the profitable ones has a part if there is one for it to stand
    /// behind.
    fn only_there(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        items: &[Item],
    ) -> (HashSet<i64>, bool) {
        let keep = 1.0 - params.tax;
        let mut alone = HashSet::new();
        let mut any = false;
        for item @ (offer, _) in items {
            let least = lowest_bid(offer.ask, params);
            // The orders come highest first, so this is settled before one that earns nothing.
            let mut shared = false;
            for order in self.shown(market, params, pair, item) {
                let left = order.price * keep;
                let earns = left > offer.ask;
                if !Reach::is_filled_only_there(order) {
                    shared |= earns;
                } else if earns || (shared && left > least) {
                    alone.insert(order.location_id);
                }
            }
            any |= shared;
        }
        (alone, any)
    }

    /// The buy orders of an item that the flag toggle leaves.
    fn shown<'i>(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        (offer, buys): &'i Item,
    ) -> impl Iterator<Item = &'i MarketOrder> {
        let kind = &self.kinds[offer.kind];
        let from = self.sources[pair.source as usize].station;
        let to_region = market.graph.region(pair.system as usize);
        let hide = params.hide_flagged;
        let hidden = hide && (kind.lone_buy.contains(&to_region) || from >= FIRST_STRUCTURE_ID);
        let average = market.averages.get(&kind.type_id).copied();
        let now = market.now;
        let shown = if hidden { &[][..] } else { &buys[..] };
        shown
            .iter()
            .copied()
            .filter(move |order| !hide || !order_flags(order, average, now).any())
    }

    fn deal(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        items: &[Item],
        place: i64,
    ) -> Option<Deal> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let from_region = market.graph.region(source.number);
        let to_region = market.graph.region(system);
        let tax = self.taxes.at(place);
        let mut books: Vec<Book> = Vec::new();
        for item @ (offer, _) in items {
            let kind = &self.kinds[offer.kind];
            let bids = self
                .shown(market, params, pair, item)
                .filter(|order| Reach::fills_at(order, place))
                .collect();
            books.push(Book {
                kind,
                sells: &kind.sells[offer.start..offer.end],
                bids,
                asks: kind.asks.get(&to_region).copied(),
                floor: offer.ask / (1.0 - tax),
            });
        }
        let (kept, candidates, filled) = fill_books(books, params, tax)?;
        let mut lines = Vec::new();
        for ((share, candidate), (kind, bids)) in
            filled.shares.into_iter().zip(&candidates).zip(&kept)
        {
            if share.units == 0 {
                continue;
            }
            let average = market.averages.get(&kind.type_id).copied();
            let mut flags = Flags {
                price: false,
                single: kind.lone_buy.contains(&to_region),
                new: false,
                structure: source.station >= FIRST_STRUCTURE_ID || place >= FIRST_STRUCTURE_ID,
            };
            for sold in &share.bids {
                if let Some(order) = bids.iter().find(|order| order.order_id == sold.order_id) {
                    flags = flags.merge(order_flags(order, average, market.now));
                }
            }
            lines.push(Line {
                type_id: kind.type_id,
                units: share.units,
                cost: share.cost,
                sale: share.sale,
                profit: share.sale * (1.0 - tax) - share.cost,
                volume: share.units as f64 * candidate.volume,
                highest_ask: share.highest_ask,
                lowest_bid: share.lowest_bid,
                bids: share.bids,
                flags,
            });
        }
        lines.sort_by(|a, b| {
            b.profit
                .total_cmp(&a.profit)
                .then(a.type_id.cmp(&b.type_id))
        });
        let total = |of: fn(&Line) -> f64| lines.iter().map(of).sum::<f64>();
        let mut used = vec![(from_region, Side::Sell), (to_region, Side::Buy)];
        if params.bids.needs_asks() {
            used.push((to_region, Side::Sell));
        }
        let taken = |line: &Line| {
            let type_id = line.type_id;
            used.iter()
                .filter_map(move |&(region, side)| market.snapshot.taken(region, side, type_id))
                .min()
        };
        let deal = Deal {
            from: Spot {
                system: market.graph.id(source.number),
                location: source.station,
            },
            to: Spot {
                system: market.graph.id(system),
                location: place,
            },
            jumps: pair.jumps,
            cost: total(|line| line.cost),
            sale: total(|line| line.sale),
            // The fill chose the goods by their profit alone: the extra is the same for any cargo of
            // the pair, so it moves no choice of the fill (ADR 0034).
            profit: total(|line| line.profit) - params.extra.of(pair.jumps),
            extra: params.extra,
            volume: total(|line| line.volume),
            as_of: lines.iter().filter_map(taken).min(),
            flags: lines
                .iter()
                .fold(Flags::default(), |all, line| all.merge(line.flags)),
            lines,
            own_tax: self.taxes.own(place),
            others: Vec::new(),
        };
        deal.meets_minimums(params).then_some(deal)
    }
}

/// An item's orders at both ends of a deal.
struct Book<'a> {
    kind: &'a Kind<'a>,
    sells: &'a [MarketOrder],
    /// Those that can be filled at the delivery place, highest first.
    bids: Vec<&'a MarketOrder>,
    /// What is for sale in the delivery region.
    asks: Option<Asks>,
    /// The highest bid that earns nothing, at the tax of the delivery place.
    floor: f64,
}

impl Book<'_> {
    fn candidate(&self, bids: &[&MarketOrder]) -> Candidate {
        Candidate {
            type_id: self.kind.type_id,
            volume: self.kind.volume,
            asks: self
                .sells
                .iter()
                .map(|order| Ask {
                    price: order.price,
                    units: order.volume_remain as u64,
                })
                .collect(),
            bids: bids
                .iter()
                .map(|order| Bid {
                    order_id: order.order_id,
                    price: order.price,
                    units: order.volume_remain as u64,
                    min_units: order.min_volume.max(1) as u64,
                })
                .collect(),
        }
    }
}

/// A filled hold: each item with the bids it may count on, and what was offered to the fill.
type Filled<'a> = (
    Vec<(&'a Kind<'a>, Vec<&'a MarketOrder>)>,
    Vec<Candidate>,
    Fill,
);

/// Fills the hold from the bids a cargo may count on.
///
/// A bid that the cargo leaves too few units for, after those above it, cannot be sold into. It must
/// neither stand behind the others nor be the one that is skipped, since the best bid that can be
/// used would then be counted on. How much is carried is known only after the fill, so such bids
/// are taken out and the hold is filled again, until there are none.
fn fill_books<'a>(mut books: Vec<Book<'a>>, params: &Params, tax: f64) -> Option<Filled<'a>> {
    loop {
        let mut items = Vec::new();
        let mut candidates = Vec::new();
        for (index, book) in books.iter().enumerate() {
            let bids = steady(&book.bids, book.asks, &params.bids, book.floor);
            if !bids.is_empty() {
                candidates.push(book.candidate(&bids));
                items.push((index, bids));
            }
        }
        let filled = fill(&candidates, &params.limits, tax)?;
        let mut changed = false;
        if params.bids.is_active() {
            for (share, (index, offered)) in filled.shares.iter().zip(&items) {
                if share.units == 0 {
                    continue;
                }
                let unusable = unusable(&books[*index].bids, offered, share);
                let book = &mut books[*index];
                book.bids
                    .retain(|order| !unusable.contains(&order.order_id));
                changed |= !unusable.is_empty();
            }
        }
        if !changed {
            let kept = items
                .into_iter()
                .map(|(index, bids)| (books[index].kind, bids))
                .collect();
            return Some((kept, candidates, filled));
        }
    }
}

/// The bids that a share's units do not reach the minimum of: when they are sold to all the bids,
/// best first, or to those the fill was offered, or by their number alone.
fn unusable(bids: &[&MarketOrder], offered: &[&MarketOrder], share: &Share) -> HashSet<i64> {
    let least = |order: &MarketOrder| order.min_volume.min(order.volume_remain).max(1) as u64;
    let mut found = HashSet::new();
    let mut left = share.units;
    for order in bids {
        let count = left.min(order.volume_remain as u64);
        if least(order) > share.units || (count > 0 && count < least(order)) {
            found.insert(order.order_id);
        } else {
            left -= count;
        }
    }
    // The fill passed over a bid above the last one it used only for its minimum.
    let used = |order: &&&MarketOrder| {
        share
            .bids
            .iter()
            .any(|sold| sold.order_id == order.order_id)
    };
    if let Some(last) = offered.iter().rposition(|order| used(&order)) {
        let passed = offered[..last].iter().filter(|order| !used(order));
        found.extend(passed.map(|order| order.order_id));
    }
    found
}

/// Bids above this, before tax is paid on them, are looked at where goods cost `ask`. A bid filter
/// also looks at those just below the profitable ones.
fn lowest_bid(ask: f64, params: &Params) -> f64 {
    match params.bids.is_active() {
        true => ask * LOWEST_NEAR,
        false => ask,
    }
}

/// What is for sale in each region.
fn asks_by_region(sells: &[MarketOrder], graph: &Graph) -> HashMap<i32, Asks> {
    let mut regions: HashMap<i32, Vec<&MarketOrder>> = HashMap::new();
    for order in sells {
        if let Some(number) = graph.number(order.system_id) {
            regions.entry(graph.region(number)).or_default().push(order);
        }
    }
    let asks = |(region, orders): (i32, Vec<&MarketOrder>)| {
        Some((region, Asks::of(orders.iter().copied())?))
    };
    regions.into_iter().filter_map(asks).collect()
}

/// The flags a buy order brings by itself.
fn order_flags(order: &MarketOrder, average: Option<f64>, now: i64) -> Flags {
    Flags {
        price: is_far_above(order.price, average),
        single: false,
        new: now - order.issued < NEW_SECONDS,
        structure: order.in_structure(),
    }
}

/// The regions with exactly one of the orders.
fn lone_regions<'a>(orders: impl Iterator<Item = &'a MarketOrder>, graph: &Graph) -> BTreeSet<i32> {
    let mut counts: HashMap<i32, usize> = HashMap::new();
    for order in orders {
        if let Some(number) = graph.number(order.system_id) {
            *counts.entry(graph.region(number)).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .filter(|(_, count)| *count == 1)
        .map(|(region, _)| region)
        .collect()
}

/// Best first. Equal scores are in order of place, so the list is the same every time.
fn order(sort: SortKey, a: &Deal, b: &Deal) -> Ordering {
    b.key(sort)
        .total_cmp(&a.key(sort))
        .then((a.from, a.to).cmp(&(b.from, b.to)))
}

/// What a sale is compared by. The same order has the same key, and so do two orders for one type
/// at one price, such as those that buy one thing at one price at many stations.
fn key(line: &Line, sold: &Sold) -> (i32, u64) {
    (line.type_id, sold.price.to_bits())
}

/// A deal that will be listed, and what it sells: the types with the prices they sell for.
struct Row {
    deal: Deal,
    sold: HashSet<(i32, u64)>,
}

impl Row {
    fn new(deal: Deal) -> Self {
        let sold = deal
            .lines
            .iter()
            .flat_map(|line| line.bids.iter().map(|sold| key(line, sold)))
            .collect();
        Self { deal, sold }
    }

    /// The share of `deal`'s profit that comes from what this row sells too, at the same price. A
    /// line's profit is spread evenly over its units. The profit is that of the cargo, before the
    /// extra cost, which is no part of what is sold.
    fn shared(&self, deal: &Deal) -> f64 {
        let (shared, gross) = deal.lines.iter().fold((0.0, 0.0), |(shared, gross), line| {
            let in_both = line
                .bids
                .iter()
                .filter(|sold| self.sold.contains(&key(line, sold)));
            let units: u64 = in_both.map(|sold| sold.units).sum();
            let part = line.profit * units as f64 / line.units as f64;
            (shared + part, gross + line.profit)
        });
        shared / gross
    }

    fn is_same_haul(&self, deal: &Deal) -> bool {
        self.deal.from == deal.from && self.shared(deal) >= SAME_HAUL
    }
}

/// The best deals so far, with near-identical ones merged (ADR 0019).
///
/// A deal joins the best row it shares enough of its profit with, so it matters which deals are
/// rows before it. Deals therefore wait until none better can still come, and are then taken best
/// first.
struct Best {
    sort: SortKey,
    depth: usize,
    waiting: Vec<Deal>,
    rows: Vec<Row>,
}

impl Best {
    fn new(params: &Params) -> Self {
        Self {
            sort: params.sort,
            depth: params.depth.max(1),
            waiting: Vec::new(),
            rows: Vec::new(),
        }
    }

    fn add(&mut self, deals: impl Iterator<Item = Deal>) {
        self.waiting.extend(deals);
    }

    /// Takes the waiting deals that score above `bound`, the most any deal still to come can.
    /// `true` when there are enough rows, so nothing to come can change them.
    fn settle(&mut self, bound: f64) -> bool {
        let sort = self.sort;
        let (mut ready, waiting): (Vec<Deal>, Vec<Deal>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|deal| deal.key(sort) > bound);
        self.waiting = waiting;
        ready.sort_by(|a, b| order(sort, a, b));
        for deal in ready {
            self.place(deal);
        }
        self.rows.len() >= self.depth
    }

    /// Joins the deal to the best row it is the same haul as, or makes it one while there is room.
    fn place(&mut self, deal: Deal) {
        let full = self.rows.len() >= self.depth;
        match self.rows.iter_mut().find(|row| row.is_same_haul(&deal)) {
            Some(row) => row.deal.others.push(Other {
                to: deal.to,
                jumps: deal.jumps,
                profit: deal.profit,
                own_tax: deal.own_tax,
            }),
            None if !full => self.rows.push(Row::new(deal)),
            None => {}
        }
    }

    fn finish(mut self) -> Vec<Deal> {
        // What was filled beyond the last row can still be another place to deliver one.
        self.settle(f64::NEG_INFINITY);
        self.rows
            .into_iter()
            .map(|row| {
                let mut deal = row.deal;
                let score = |other: &Other| per_jump(other.profit, other.jumps);
                deal.others
                    .sort_by(|a, b| score(b).total_cmp(&score(a)).then(a.to.cmp(&b.to)));
                deal.others.truncate(MOST_OTHERS);
                deal
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
