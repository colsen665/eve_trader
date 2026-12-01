//! Finding the best deals (ADR 0012). Every source station is paired with every delivery system it
//! reaches, each pair gets an upper bound on its profit, and pairs are filled exactly in order of
//! that bound until no other can beat what was found. Near-identical deals are merged.

use super::fill::{Ask, Bid, Candidate, Fill, Share, Sold, fill};
use super::flags::{Flags, NEW_SECONDS, is_far_above};
use super::steady::{Asks, LOWEST_NEAR, steady};
use super::{Deal, Line, Params, SortKey, Spot, per_jump};
use crate::esi::markets::{FIRST_STRUCTURE_ID, MarketOrder, Side};
use crate::graph::{Graph, UNREACHABLE};
use crate::market::query::{Ends, Query};
use crate::market::reach::Reach;
use crate::market::snapshot::Snapshot;
use crate::static_data::StaticData;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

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
    buys: &'a [MarketOrder],
    /// The delivery systems with a buyer, by the highest price there: the system, that price, and
    /// the units wanted.
    wanted: Vec<(usize, f64, f64)>,
    /// The regions with exactly one buy order.
    lone_buy: BTreeSet<i32>,
    /// What is for sale in each region, when a bid filter compares with it.
    asks: HashMap<i32, Asks>,
}

/// A type, and its offers with the station and the system each is in.
type Built<'a> = (Kind<'a>, Vec<(i64, usize, Offer)>);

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
            .map(|pair| index.deals(market, params, pair))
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
    Found {
        deals: best.finish(),
        pairs: pairs.len(),
        filled,
    }
}

struct Index<'a> {
    kinds: Vec<Kind<'a>>,
    sources: Vec<Source>,
    /// For each delivery system, the kinds wanted there.
    wanted_at: Vec<Vec<u32>>,
}

impl<'a> Index<'a> {
    fn new(market: &Market<'a>, ends: &Ends, params: &Params) -> Self {
        let keep = 1.0 - params.tax;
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
                let buys = market.snapshot.buys.get(&type_id)?;
                let volume = market.statics.item(type_id)?.volume;
                if volume > params.limits.cargo {
                    return None;
                }
                let highest = buys.first()?.price * keep;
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
                for order in buys.iter().take_while(|order| order.price * keep > lowest) {
                    market.reach.for_each_system(order, |number| {
                        if is_destination[number] {
                            let entry = wanted.entry(number).or_insert((order.price, 0.0));
                            entry.1 += f64::from(order.volume_remain);
                        }
                    });
                }
                if wanted.is_empty() {
                    return None;
                }
                let mut wanted: Vec<(usize, f64, f64)> = wanted
                    .into_iter()
                    .map(|(number, (price, units))| (number, price, units))
                    .collect();
                wanted.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                let kind = Kind {
                    type_id,
                    volume,
                    sells,
                    buys,
                    wanted,
                    lone_buy: lone_regions(buys, market.graph),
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
            for &(system, _, _) in &kind.wanted {
                wanted_at[system].push(number as u32);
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
        }
    }

    /// Every pair that can be profitable and meet the minimums, with its bound.
    fn pairs(&self, market: &Market, query: &Query, params: &Params) -> Vec<Pair> {
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        let keep = 1.0 - params.tax;
        let limits = &params.limits;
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
                    let kind = &self.kinds[offer.kind];
                    for &(system, bid, units) in &kind.wanted {
                        let margin = bid * keep - offer.ask;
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
                sums.into_iter().filter_map(move |(system, sum)| {
                    let jumps = distances[system];
                    let profit = sum
                        .profit
                        .min(limits.cargo * sum.per_m3)
                        .min(limits.budget * sum.per_cost)
                        .min(limits.collateral * sum.per_sale)
                        * ROUND_UP;
                    let roi = sum.per_cost * ROUND_UP;
                    let bound = match params.sort {
                        SortKey::ProfitPerJump => per_jump(profit, jumps),
                        SortKey::Profit => profit,
                        SortKey::Roi => roi,
                        SortKey::ProfitPerM3 => sum.per_m3 * ROUND_UP,
                    };
                    (profit >= params.min_profit && roi >= params.min_roi).then_some(Pair {
                        bound,
                        source: source_index as u32,
                        system: system as u32,
                        jumps,
                    })
                })
            })
            .collect()
    }

    /// The deals of one pair: one for each place of the delivery system whose buy orders differ.
    fn deals(&self, market: &Market, params: &Params, pair: &Pair) -> Vec<Deal> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let keep = 1.0 - params.tax;

        // The offers of kinds wanted in the delivery system. Both lists are in order of kind.
        let mut wanted = self.wanted_at[system]
            .iter()
            .map(|&kind| kind as usize)
            .peekable();
        let mut items: Vec<(&Offer, Vec<&MarketOrder>)> = Vec::new();
        for offer in &source.offers {
            while wanted.next_if(|&kind| kind < offer.kind).is_some() {}
            if wanted.peek() != Some(&offer.kind) {
                continue;
            }
            let kind = &self.kinds[offer.kind];
            let buys: Vec<&MarketOrder> = kind
                .buys
                .iter()
                .take_while(|order| order.price * keep > lowest_bid(offer.ask, params))
                .filter(|order| market.reach.reaches(order, system))
                .collect();
            if !buys.is_empty() {
                items.push((offer, buys));
            }
        }

        // NPC stations without orders of their own all have the same ones, so one stands for them.
        let here = market.graph.id(system);
        let stations = market
            .statics
            .system(here)
            .map_or(&[][..], |system| &system.stations);
        let mut places: BTreeSet<i64> = stations
            .iter()
            .copied()
            .filter(|&id| id != source.station)
            .take(1)
            .collect();
        let own = items
            .iter()
            .flat_map(|(_, buys)| buys)
            .filter(|order| order.system_id == here && order.location_id != source.station);
        places.extend(own.map(|order| order.location_id));
        places
            .into_iter()
            .filter_map(|place| self.deal(market, params, pair, &items, place))
            .collect()
    }

    fn deal(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        items: &[(&Offer, Vec<&MarketOrder>)],
        place: i64,
    ) -> Option<Deal> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let from_region = market.graph.region(source.number);
        let to_region = market.graph.region(system);
        let hide = params.hide_flagged;
        let mut books: Vec<Book> = Vec::new();
        for (offer, buys) in items {
            let kind = &self.kinds[offer.kind];
            let average = market.averages.get(&kind.type_id).copied();
            let lone = kind.lone_buy.contains(&to_region);
            if hide && (lone || source.station >= FIRST_STRUCTURE_ID) {
                continue;
            }
            let bids = buys
                .iter()
                .copied()
                .filter(|order| Reach::fills_at(order, place))
                .filter(|order| !hide || !order_flags(order, average, market.now).any())
                .collect();
            books.push(Book {
                kind,
                sells: &kind.sells[offer.start..offer.end],
                bids,
                asks: kind.asks.get(&to_region).copied(),
                floor: offer.ask / (1.0 - params.tax),
            });
        }
        let (kept, candidates, filled) = fill_books(books, params)?;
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
                profit: share.sale * (1.0 - params.tax) - share.cost,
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
        let as_of = |region, side| market.snapshot.as_of.get(&(region, side)).copied();
        let compared = params
            .bids
            .needs_asks()
            .then(|| as_of(to_region, Side::Sell))
            .flatten();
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
            profit: total(|line| line.profit),
            volume: total(|line| line.volume),
            as_of: as_of(from_region, Side::Sell)
                .into_iter()
                .chain(as_of(to_region, Side::Buy))
                .chain(compared)
                .min(),
            flags: lines
                .iter()
                .fold(Flags::default(), |all, line| all.merge(line.flags)),
            lines,
            others: Vec::new(),
        };
        (deal.profit >= params.min_profit && deal.roi() >= params.min_roi).then_some(deal)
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
    /// The highest bid that earns nothing.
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
fn fill_books<'a>(mut books: Vec<Book<'a>>, params: &Params) -> Option<Filled<'a>> {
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
        let filled = fill(&candidates, &params.limits, params.tax)?;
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
fn lone_regions(orders: &[MarketOrder], graph: &Graph) -> BTreeSet<i32> {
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
    /// line's profit is spread evenly over its units.
    fn shared(&self, deal: &Deal) -> f64 {
        let shared: f64 = deal
            .lines
            .iter()
            .map(|line| {
                let in_both = line
                    .bids
                    .iter()
                    .filter(|sold| self.sold.contains(&key(line, sold)));
                let units: u64 = in_both.map(|sold| sold.units).sum();
                line.profit * units as f64 / line.units as f64
            })
            .sum();
        shared / deal.profit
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
            Some(row) => row.deal.others.push((deal.to, deal.jumps, deal.profit)),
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
                let score = |other: &(Spot, u16, f64)| per_jump(other.2, other.1);
                deal.others
                    .sort_by(|a, b| score(b).total_cmp(&score(a)).then(a.0.cmp(&b.0)));
                deal.others.truncate(MOST_OTHERS);
                deal
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
