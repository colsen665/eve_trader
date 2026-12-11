//! Finding the best deals (ADR 0012). Every source station is paired with every delivery system it
//! reaches, each pair gets an upper bound on its profit, and pairs are filled exactly in order of
//! that bound until no other can beat what was found. Near-identical deals are merged.

use super::fill::{Ask, Bid, Candidate, Fill, Part, Share, Sold, fill};
use super::flags::{Flags, NEW_SECONDS, is_far_above};
use super::steady::{Asks, BidFilter, LOWEST_NEAR, steady};
use super::tax::{StationTax, Taxes};
use super::{
    AssetLine, Assets, Deal, Left, Limits, Line, Lot, LotItem, Other, Params, SortKey, Spot,
    per_jump, returns,
};
use crate::esi::contracts::ContractItem;
use crate::esi::markets::{FIRST_STRUCTURE_ID, MarketOrder, Side};
use crate::graph::{Graph, UNREACHABLE};
use crate::market::query::{Ends, Query};
use crate::market::reach::Reach;
use crate::market::snapshot::{HeldAt, OpenContract, Snapshot};
use crate::static_data::{ItemKind, StaticData};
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

/// The most contracts tried in the hold of one deal, those that could earn the most first. Each
/// costs up to two fills of the place (ADR 0030).
const MOST_LOTS: usize = 20;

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
    /// The contracts that start here, by their index in the index's list.
    lots: Vec<usize>,
    /// The assets each character holds here, in order of character (ADR 0037).
    held: Vec<Holding>,
}

/// A character's assets at a source (ADR 0037).
struct Holding {
    character: u64,
    /// In order of kind.
    parts: Vec<HoldingPart>,
}

/// The units of one kind a character holds at a source.
#[derive(Clone, Copy)]
struct HoldingPart {
    kind: usize,
    units: u64,
    /// What a unit counts as costing: the best usable bid at the source after the sales tax there,
    /// 0 with none (ADR 0037).
    value: f64,
}

/// A contract that could be bought at a source (ADR 0030).
struct IndexLot<'a> {
    open: &'a OpenContract,
    price: f64,
    /// Its items, one per type and kind of blueprint.
    parts: Vec<LotPart>,
}

/// The units of one type that a contract gives.
struct LotPart {
    type_id: i32,
    /// The kind that sells them. `None` where nothing can: a blueprint copy, a type with no usable
    /// buy order or not known, or one too large for the hold. Such units are valued at 0.
    kind: Option<usize>,
    units: u64,
    /// Of one unit, where the static data knows the type.
    volume: Option<f64>,
    blueprint_copy: bool,
    /// Of the units, those of a ship, which may be assembled.
    assembled: u64,
    /// Rigs taken as fitted to a ship of the contract, which repackaging destroys: the part holds
    /// those alone, and nothing sells them (`kind` is `None`).
    lost: bool,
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
    /// Where a contract gives the type: every delivery system with a buyer, whatever it pays, by
    /// system.
    for_lots: Vec<Wanted>,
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

/// A kind that a pair's source offers, and the buy orders that reach the delivery system.
struct Item<'a> {
    kind: usize,
    /// The sell orders at the source, where it has any.
    offer: Option<&'a Offer>,
    /// The least a unit costs: the cheapest sell order, or nothing where a contract of the pair may
    /// give the type, since its units are paid for with the contract.
    ask: f64,
    buys: Vec<&'a MarketOrder>,
}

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
    /// The most each contract could earn, added up, each already capped by the limits.
    lots: f64,
    /// The most a contract's profit could be per m³ carried, and per ISK of its price.
    lots_per_m3: f64,
    lots_per_cost: f64,
    /// The most one character's assets could earn, each character's capped by the limits, since a
    /// deal carries the assets of one character at most (ADR 0037).
    held: f64,
    /// The most a unit of assets could earn per m³, and per ISK it counts as costing.
    held_per_m3: f64,
    held_per_cost: f64,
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
        .map(|&pair| index.between(market, query, params, pair, None))
        .collect();
    (found, deals)
}

/// The deal between two places that `search` would find there without assets, whether or not it
/// would list it. `None` when nothing is profitable or the minimums are not met.
pub fn between(
    market: &Market,
    query: &Query,
    params: &Params,
    from: Spot,
    to: Spot,
) -> Option<Deal> {
    between_for(market, query, params, (from, to), None)
}

/// [`between`] with the assets of `character` at the source where it is given, as the deal of
/// that character that `search` would find there (ADR 0037). Its deal carries none where the
/// character holds nothing there that pays.
pub fn between_for(
    market: &Market,
    query: &Query,
    params: &Params,
    (from, to): (Spot, Spot),
    character: Option<u64>,
) -> Option<Deal> {
    let number = |spot: Spot| market.graph.number(spot.system);
    let ends = Ends {
        sources: number(from).into_iter().collect(),
        destinations: number(to).into_iter().collect(),
    };
    let index = Index::new(market, &ends, params);
    index.between(market, query, params, (from, to), character)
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
        .map(|&pair| index.between(market, query, params, pair, None))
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
                index.add(&mut sums, offer, distances, params);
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
///
/// Contracts (ADR 0030) add what each could earn to the profit: the market goods can earn no more
/// for sharing the hold, the budget, and the bids with them. A character's assets (ADR 0037) add
/// what the character's could earn, the most of any character, since a deal carries one
/// character's at most. A deal's return and profit per m³ are of sums whose parts each have one of
/// the bounds taken here, so they are no more than the largest.
fn bounded(sum: Sum, source: usize, system: usize, jumps: u16, params: &Params) -> Option<Pair> {
    let limits = &params.limits;
    let market = sum
        .profit
        .min(limits.cargo * sum.per_m3)
        .min(limits.budget * sum.per_cost)
        .min(limits.collateral * sum.per_sale);
    let profit = (market + sum.lots + sum.held) * ROUND_UP - params.extra.of(jumps);
    let roi = sum.per_cost.max(sum.lots_per_cost).max(sum.held_per_cost) * ROUND_UP;
    let per_m3 = sum.per_m3.max(sum.lots_per_m3).max(sum.held_per_m3);
    let bound = match params.sort {
        SortKey::ProfitPerJump => per_jump(profit, jumps),
        SortKey::Profit => profit,
        SortKey::Roi => roi,
        SortKey::ProfitPerM3 => per_m3 * ROUND_UP,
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
    /// The contracts at the sources that could pay at some place.
    lots: Vec<IndexLot<'a>>,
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
        // The contracts that could be bought: at a source, open, within the budget, asking for
        // nothing (ADR 0030).
        let open: Vec<(i64, usize, &OpenContract, f64)> = market
            .snapshot
            .contracts
            .iter()
            .flat_map(|(&location, here)| here.iter().map(move |open| (location, open)))
            .filter_map(|(location, open)| {
                let number = market.graph.number(open.system)?;
                let contract = &open.contract;
                let price = contract.price?;
                let usable = is_source[number]
                    && contract.is_open_item_exchange()
                    && contract.date_expired > market.now
                    && price <= params.limits.budget
                    && open.items.iter().all(|item| item.is_included);
                usable.then_some((location, number, open, price))
            })
            .collect();
        // The characters' assets at the sources, with Assets on (ADR 0037).
        let held: Vec<(i64, usize, &HeldAt)> = match params.assets {
            true => (market.snapshot.assets.iter())
                .filter_map(|(&location, at)| {
                    let number = market.graph.number(at.system)?;
                    is_source[number].then_some((location, number, at))
                })
                .collect(),
            false => Vec::new(),
        };
        // The types that contracts and assets give, which sell wherever they have a buyer.
        let mut lot_types: HashSet<i32> = open
            .iter()
            .flat_map(|(_, _, open, _)| &open.items)
            .filter(|item| !item.is_blueprint_copy)
            .map(|item| item.type_id)
            .collect();
        let held_types = held.iter().flat_map(|(_, _, at)| at.units.keys());
        lot_types.extend(held_types.map(|&(_, type_id)| type_id));
        let mut types: Vec<i32> = market.snapshot.sells.keys().copied().collect();
        types.extend(&lot_types);
        types.sort_unstable();
        types.dedup();
        let built: Vec<Built> = types
            .into_par_iter()
            .filter_map(|type_id| {
                let sells = market.snapshot.sells.get(&type_id);
                let sells = sells.map_or(&[][..], Vec::as_slice);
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
                        && params.market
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
                // The delivery systems with a bid above `lowest` after their lowest tax.
                let reached = |lowest: f64| {
                    let mut wanted: HashMap<usize, (f64, f64)> = HashMap::new();
                    for order in buys.iter().take_while(|order| order.price * most > lowest) {
                        market.reach.for_each_system(order, |number| {
                            if is_destination[number] && order.price * keeps[number] > lowest {
                                let entry = wanted.entry(number).or_insert((order.price, 0.0));
                                entry.1 += f64::from(order.volume_remain);
                            }
                        });
                    }
                    let wanted = wanted.into_iter().map(|(system, (bid, units))| Wanted {
                        system,
                        bid,
                        net: bid * keeps[system],
                        units,
                    });
                    wanted.collect::<Vec<Wanted>>()
                };
                let lowest = offers.iter().map(|o| o.2.ask).min_by(f64::total_cmp);
                let mut wanted = lowest.map_or(Vec::new(), reached);
                wanted
                    .sort_unstable_by(|a, b| b.net.total_cmp(&a.net).then(a.system.cmp(&b.system)));
                if wanted.is_empty() {
                    offers.clear();
                }
                let mut for_lots = match lot_types.contains(&type_id) {
                    true => reached(0.0),
                    false => Vec::new(),
                };
                for_lots.sort_unstable_by_key(|wanted| wanted.system);
                if wanted.is_empty() && for_lots.is_empty() {
                    return None;
                }
                let lone_buy = lone_regions(buys.iter().copied(), market.graph);
                let kind = Kind {
                    type_id,
                    volume,
                    sells,
                    buys,
                    wanted,
                    for_lots,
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
        let mut source_of = |station: i64, system: usize, sources: &mut Vec<Source>| {
            *source_at.entry(station).or_insert_with(|| {
                sources.push(Source {
                    station,
                    number: system,
                    offers: Vec::new(),
                    lots: Vec::new(),
                    held: Vec::new(),
                });
                sources.len() - 1
            })
        };
        for (number, (kind, offers)) in built.into_iter().enumerate() {
            for wanted in &kind.wanted {
                wanted_at[wanted.system].push(number as u32);
            }
            for (station, system, offer) in offers {
                let source = source_of(station, system, &mut sources);
                sources[source].offers.push(Offer {
                    kind: number,
                    ..offer
                });
            }
            kinds.push(kind);
        }
        let kind_of: HashMap<i32, usize> = kinds
            .iter()
            .enumerate()
            .map(|(number, kind)| (kind.type_id, number))
            .collect();
        let mut index = Self {
            kinds,
            sources,
            lots: Vec::new(),
            wanted_at,
            taxes,
            keeps,
        };
        for (location, system, open, price) in open {
            // ESI does not say whether a ship is assembled, so every ship may be (ADR 0030).
            let kind_at = |item: &ContractItem| market.statics.kind(item.type_id);
            // A ship that is not a T3 cruiser loses its fitted rigs when it is repackaged. ESI
            // does not say what is fitted: a rig record of one unit in such a contract is taken as
            // fitted (ADR 0030, a guess).
            let repackages = open
                .items
                .iter()
                .any(|item| kind_at(item) == ItemKind::Ship);
            let mut parts: Vec<LotPart> = Vec::new();
            for item in &open.items {
                let units = u64::try_from(item.quantity).unwrap_or(0);
                let what = kind_at(item);
                let assembled = if what.is_ship() { units } else { 0 };
                let lost = repackages && what == ItemKind::Rig && item.quantity == 1;
                let key = (item.type_id, item.is_blueprint_copy, lost);
                match parts
                    .iter_mut()
                    .find(|part| (part.type_id, part.blueprint_copy, part.lost) == key)
                {
                    Some(part) => {
                        part.units += units;
                        part.assembled += assembled;
                    }
                    None => parts.push(LotPart {
                        type_id: item.type_id,
                        kind: match item.is_blueprint_copy || lost {
                            true => None,
                            false => kind_of.get(&item.type_id).copied(),
                        },
                        units,
                        volume: market.statics.item(item.type_id).map(|item| item.volume),
                        blueprint_copy: item.is_blueprint_copy,
                        assembled,
                        lost,
                    }),
                }
            }
            let lot = IndexLot { open, price, parts };
            // One that pays nowhere is left out at once.
            if !index.lot_can_pay(&lot, params) {
                continue;
            }
            let source = source_of(location, system, &mut index.sources);
            index.sources[source].lots.push(index.lots.len());
            index.lots.push(lot);
        }
        for (location, number, at) in held {
            let mut by_character: BTreeMap<u64, Vec<HoldingPart>> = BTreeMap::new();
            // A kind's value at the place is the same for every character.
            let mut values: HashMap<usize, f64> = HashMap::new();
            for (&(character, type_id), &units) in &at.units {
                let Some(&kind) = kind_of.get(&type_id) else {
                    continue;
                };
                let value = *values
                    .entry(kind)
                    .or_insert_with(|| index.held_value(market, params, kind, location, number));
                let parts = by_character.entry(character).or_default();
                parts.push(HoldingPart { kind, units, value });
            }
            if by_character.is_empty() {
                continue;
            }
            let source = source_of(location, number, &mut index.sources);
            for (character, mut parts) in by_character {
                parts.sort_by_key(|part| part.kind);
                index.sources[source]
                    .held
                    .push(Holding { character, parts });
            }
        }
        index
    }

    /// What a unit of `kind` held at `station` counts as costing (ADR 0037): what the best bid
    /// that can be filled there pays, after the sales tax there, and 0 with none. The bids are
    /// those that can be filled at the station, without the NPCs' unless they are let in (ADR
    /// 0029), and those the flag toggle shows. The bid filters (ADR 0020) do not apply: they guard
    /// against a bid leaving while a cargo travels, and an asset would be sold now.
    fn held_value(
        &self,
        market: &Market,
        params: &Params,
        kind: usize,
        station: i64,
        number: usize,
    ) -> f64 {
        let region = market.graph.region(number);
        let usable: Vec<&MarketOrder> = (self.kinds[kind].buys.iter().copied())
            .filter(|order| market.reach.reaches(order, number) && Reach::fills_at(order, station))
            .collect();
        // Exactly the bids the flag toggle shows where the asset is (ADR 0037).
        let bids: Vec<&MarketOrder> =
            (self.shown_of(market, params, kind, station, region, &usable)).collect();
        let asks = self.kinds[kind].asks.get(&region).copied();
        let best = steady(&bids, asks, &BidFilter::default(), 0.0);
        best.first()
            .map_or(0.0, |order| order.price * (1.0 - self.taxes.at(station)))
    }

    /// Whether a contract's items could pay its price and the minimum profit somewhere, if each
    /// sold all its units at its best bid anywhere, after the lowest tax there.
    fn lot_can_pay(&self, lot: &IndexLot, params: &Params) -> bool {
        let most: f64 = lot
            .parts
            .iter()
            .filter_map(|part| {
                let kind = &self.kinds[part.kind?];
                let best = kind.for_lots.iter().map(|wanted| wanted.net);
                Some(part.units as f64 * best.fold(0.0, f64::max))
            })
            .sum();
        pays(most, lot.price, params)
    }

    /// What a contract could earn at most when its goods are delivered to `system`, and per m³
    /// carried, when that pays: all its units sold at the best bid there, after the lowest tax
    /// there, as far as the bids' units go, capped by the hold at the best value per m³ and by the
    /// collateral, less its price (ADR 0030).
    fn lot_at(&self, lot: &IndexLot, system: usize, params: &Params) -> Option<(f64, f64)> {
        let (mut sale, mut per_m3) = (0.0, 0.0f64);
        for part in &lot.parts {
            let Some(kind) = part.kind.map(|kind| &self.kinds[kind]) else {
                continue;
            };
            let Ok(at) = kind
                .for_lots
                .binary_search_by_key(&system, |wanted| wanted.system)
            else {
                continue;
            };
            let wanted = &kind.for_lots[at];
            sale += wanted.net * (part.units as f64).min(wanted.units);
            per_m3 = per_m3.max(wanted.net / kind.volume);
        }
        let limits = &params.limits;
        let capped = sale.min(limits.cargo * per_m3).min(limits.collateral);
        pays(capped, lot.price, params).then_some((capped - lot.price, per_m3))
    }

    /// The contracts of a pair's source that could pay where its goods are delivered, those that
    /// could earn the most first, at most [`MOST_LOTS`].
    fn lots_at(&self, pair: &Pair, params: &Params) -> Vec<usize> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let mut found: Vec<(f64, usize)> = source
            .lots
            .iter()
            .filter_map(|&lot| Some((self.lot_at(&self.lots[lot], system, params)?.0, lot)))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        found.truncate(MOST_LOTS);
        found.into_iter().map(|(_, lot)| lot).collect()
    }

    /// Adds what each contract of a source can earn in each delivery system that it reaches to
    /// `sums`.
    fn add_lots(
        &self,
        sums: &mut HashMap<usize, Sum>,
        source: &Source,
        distances: &[u16],
        params: &Params,
    ) {
        // A pair tries the contracts that could earn the most, so its bound adds theirs alone.
        let mut gains: HashMap<usize, Vec<f64>> = HashMap::new();
        for lot in source.lots.iter().map(|&lot| &self.lots[lot]) {
            let systems: BTreeSet<usize> = lot
                .parts
                .iter()
                .filter_map(|part| part.kind)
                .flat_map(|kind| self.kinds[kind].for_lots.iter())
                .map(|wanted| wanted.system)
                .filter(|&system| distances[system] != UNREACHABLE)
                .collect();
            for system in systems {
                let Some((gain, per_m3)) = self.lot_at(lot, system, params) else {
                    continue;
                };
                gains.entry(system).or_default().push(gain);
                let sum = sums.entry(system).or_default();
                sum.lots_per_m3 = sum.lots_per_m3.max(per_m3);
                sum.lots_per_cost = sum.lots_per_cost.max(gain / lot.price);
            }
        }
        for (system, mut gains) in gains {
            gains.sort_by(|a, b| b.total_cmp(a));
            let most: f64 = gains.iter().take(MOST_LOTS).sum();
            sums.entry(system).or_default().lots += most;
        }
    }

    /// Adds what the assets of each character at a source can earn in each delivery system that
    /// they reach to `sums`: the most of any character, since a deal carries one character's at
    /// most (ADR 0037). A character's assets earn at most each unit sold at the best bid there,
    /// after the lowest tax there, less what it counts as costing, as far as the bids' units go,
    /// capped by the hold at the best of that per m³ and by the collateral at the best of it per ISK
    /// of sale.
    fn add_held(
        &self,
        sums: &mut HashMap<usize, Sum>,
        source: &Source,
        distances: &[u16],
        params: &Params,
    ) {
        let limits = &params.limits;
        for held in &source.held {
            // By system: the sum, and the most per m³, per ISK of cost, and per ISK of sale.
            let mut gains: HashMap<usize, (f64, f64, f64, f64)> = HashMap::new();
            for part in &held.parts {
                let kind = &self.kinds[part.kind];
                for wanted in &kind.for_lots {
                    let margin = wanted.net - part.value;
                    if margin <= 0.0 || distances[wanted.system] == UNREACHABLE {
                        continue;
                    }
                    let gain = gains.entry(wanted.system).or_default();
                    gain.0 += margin * (part.units as f64).min(wanted.units);
                    gain.1 = gain.1.max(margin / kind.volume);
                    gain.2 = gain.2.max(match part.value > 0.0 {
                        true => margin / part.value,
                        false => f64::INFINITY,
                    });
                    gain.3 = gain.3.max(margin / wanted.bid);
                }
            }
            for (system, (sale, per_m3, per_cost, per_sale)) in gains {
                let capped = sale
                    .min(limits.cargo * per_m3)
                    .min(limits.collateral * per_sale);
                let sum = sums.entry(system).or_default();
                sum.held = sum.held.max(capped);
                sum.held_per_m3 = sum.held_per_m3.max(per_m3);
                sum.held_per_cost = sum.held_per_cost.max(per_cost);
            }
        }
    }

    /// Whether some of `held` could earn in `system`: a unit sold at the best bid there, after the
    /// lowest tax there, for more than it counts as costing. A character's deal there carries
    /// none of its assets otherwise, so it is not filled (ADR 0037).
    fn held_pays(&self, held: &Holding, system: usize) -> bool {
        held.parts.iter().any(|part| {
            let wanted = self.kinds[part.kind].for_lots.iter();
            wanted
                .filter(|wanted| wanted.system == system)
                .any(|wanted| wanted.net > part.value)
        })
    }

    /// The deal between two places that `search` would find there, from this index, which has
    /// both places among its ends: with the assets of `character` there where it is given, and
    /// without assets where it is not (ADR 0037).
    fn between(
        &self,
        market: &Market,
        query: &Query,
        params: &Params,
        (from, to): (Spot, Spot),
        character: Option<u64>,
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
        let lots = self.lots_at(&pair, params);
        let held = character.and_then(|character| {
            let source = &self.sources[pair.source as usize];
            source.held.iter().find(|held| held.character == character)
        });
        let items = self.items(market, params, &pair, None, &lots, held);
        self.deal(market, params, &pair, &items, &lots, held, to.location)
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
                    self.add(&mut sums, offer, &distances, params);
                }
                self.add_lots(&mut sums, source, &distances, params);
                self.add_held(&mut sums, source, &distances, params);
                sums.into_iter().filter_map(move |(system, sum)| {
                    bounded(sum, source_index, system, distances[system], params)
                })
            })
            .collect()
    }

    /// Adds what an offer can earn in each delivery system that it reaches to `sums`. A system
    /// where its cheapest unit, sold at the best bid after the lowest tax there, returns less than
    /// the least return of a unit adds nothing, since no unit of the offer can do better there
    /// (ADR 0035).
    fn add(
        &self,
        sums: &mut HashMap<usize, Sum>,
        offer: &Offer,
        distances: &[u16],
        params: &Params,
    ) {
        let limits = &params.limits;
        let kind = &self.kinds[offer.kind];
        for &Wanted {
            system,
            bid,
            net,
            units,
        } in &kind.wanted
        {
            let margin = net - offer.ask;
            if margin <= 0.0 || !returns(net, offer.ask, params.min_item_roi) {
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

    /// The offers of a pair's source that have buy orders reaching its delivery system, with them,
    /// and the kinds that the contracts `lots` and the assets `held` give, whatever their bids. With
    /// `only`, the offer of that kind alone.
    fn items(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        only: Option<usize>,
        lots: &[usize],
        held: Option<&Holding>,
    ) -> Vec<Item<'_>> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let keep = self.keeps[system];

        // The offers of kinds wanted in the delivery system. Both lists are in order of kind.
        let mut wanted = self.wanted_at[system]
            .iter()
            .map(|&kind| kind as usize)
            .peekable();
        let mut offered: BTreeMap<usize, Option<&Offer>> = BTreeMap::new();
        let offers = source.offers.iter();
        for offer in offers.filter(|offer| only.is_none_or(|kind| kind == offer.kind)) {
            while wanted.next_if(|&kind| kind < offer.kind).is_some() {}
            if wanted.peek() == Some(&offer.kind) {
                offered.insert(offer.kind, Some(offer));
            }
        }
        let given: BTreeSet<usize> = lots
            .iter()
            .flat_map(|&lot| &self.lots[lot].parts)
            .filter_map(|part| part.kind)
            .collect();
        let values: BTreeMap<usize, f64> = held
            .iter()
            .flat_map(|held| &held.parts)
            .map(|part| (part.kind, part.value))
            .collect();
        for &kind in given.iter().chain(values.keys()) {
            let at = source
                .offers
                .binary_search_by_key(&kind, |offer| offer.kind);
            offered.insert(kind, at.ok().map(|at| &source.offers[at]));
        }
        let mut items: Vec<Item> = Vec::new();
        for (number, offer) in offered {
            let ask = match given.contains(&number) {
                true => 0.0,
                false => (offer.map(|offer| offer.ask).into_iter())
                    .chain(values.get(&number).copied())
                    .fold(f64::INFINITY, f64::min),
            };
            let kind = &self.kinds[number];
            let buys: Vec<&MarketOrder> = kind
                .buys
                .iter()
                .copied()
                .take_while(|order| order.price * keep > lowest_bid(ask, params))
                .filter(|order| market.reach.reaches(order, system))
                .collect();
            if !buys.is_empty() {
                items.push(Item {
                    kind: number,
                    offer,
                    ask,
                    buys,
                });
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
        // An item alone in the hold is a market item (ADR 0015).
        let lots = match only {
            None => self.lots_at(pair, params),
            Some(_) => Vec::new(),
        };
        let mut deals = self.deals_with(market, params, pair, only, &lots, None);
        // Each character's assets are filled on their own, with the market goods and contracts,
        // and kept where some of them are carried (ADR 0037).
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let paying =
            (source.held.iter()).filter(|held| only.is_none() && self.held_pays(held, system));
        for held in paying {
            let found = self.deals_with(market, params, pair, None, &lots, Some(held));
            deals.extend(found.into_iter().filter(|deal| deal.assets.is_some()));
        }
        deals
    }

    /// The deals of one pair with the contracts `lots` and the assets `held`: one for each place of
    /// the delivery system whose buy orders or tax differ.
    fn deals_with(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        only: Option<usize>,
        lots: &[usize],
        held: Option<&Holding>,
    ) -> Vec<Deal> {
        let items = self.items(market, params, pair, only, lots, held);
        self.places(market, params, pair, &items)
            .into_iter()
            .filter_map(|place| self.deal(market, params, pair, &items, lots, held, place))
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
            .flat_map(|item| &item.buys)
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
        for item in items {
            let least = lowest_bid(item.ask, params);
            // The orders come highest first, so this is settled before one that earns nothing.
            let mut shared = false;
            for order in self.shown(market, params, pair, item) {
                let left = order.price * keep;
                let earns = left > item.ask;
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
        Item { kind, buys, .. }: &'i Item,
    ) -> impl Iterator<Item = &'i MarketOrder> {
        let from = self.sources[pair.source as usize].station;
        let to_region = market.graph.region(pair.system as usize);
        self.shown_of(market, params, *kind, from, to_region, buys)
    }

    /// Of `buys`, buy orders of `kind` in `region`, those the flag toggle leaves where goods come
    /// from `from`: none where the type has one buy order in the region or `from` is a structure,
    /// and none that is flagged.
    fn shown_of<'i>(
        &self,
        market: &Market,
        params: &Params,
        kind: usize,
        from: i64,
        region: i32,
        buys: &'i [&'i MarketOrder],
    ) -> impl Iterator<Item = &'i MarketOrder> + use<'i> {
        let kind = &self.kinds[kind];
        let hide = params.hide_flagged;
        let hidden = hide && (kind.lone_buy.contains(&region) || from >= FIRST_STRUCTURE_ID);
        let average = market.averages.get(&kind.type_id).copied();
        let now = market.now;
        let shown = if hidden { &[][..] } else { buys };
        shown
            .iter()
            .copied()
            .filter(move |order| !hide || !order_flags(order, average, now).any())
    }

    /// The deal at one place of a pair's delivery system, when it meets the minimums: the fill
    /// under the least return of each unit, and where that fails the minimum return alone, the fill
    /// under the lowest higher one found that meets them all ([`retried`], ADR 0035).
    #[allow(clippy::too_many_arguments)]
    fn deal(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        items: &[Item],
        lots: &[usize],
        held: Option<&Holding>,
        place: i64,
    ) -> Option<Deal> {
        let books = self.books(market, params, pair, items, held, place);
        let at = |least: f64| {
            let params = Params {
                min_item_roi: least,
                ..*params
            };
            self.filled(market, &params, pair, &books, lots, held, place)
        };
        retried(params, at)
    }

    /// The orders of each item at both ends of a deal to `place`.
    fn books<'b>(
        &'b self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        items: &'b [Item],
        held: Option<&Holding>,
        place: i64,
    ) -> Vec<Book<'b>> {
        let to_region = market.graph.region(pair.system as usize);
        let tax = self.taxes.at(place);
        let parts = held.map_or(&[][..], |held| &held.parts);
        items
            .iter()
            .map(|item| {
                let kind = &self.kinds[item.kind];
                let bids = self
                    .shown(market, params, pair, item)
                    .filter(|order| Reach::fills_at(order, place))
                    .collect();
                let held = parts.iter().find(|part| part.kind == item.kind).copied();
                // The cheapest unit, of the sell orders or the assets.
                let cheapest = (item.offer.map(|offer| offer.ask).into_iter())
                    .chain(held.map(|part| part.value))
                    .reduce(f64::min);
                Book {
                    number: item.kind,
                    kind,
                    sells: item
                        .offer
                        .map_or(&[][..], |offer| &kind.sells[offer.start..offer.end]),
                    bids,
                    asks: kind.asks.get(&to_region).copied(),
                    floor: cheapest.map_or(0.0, |ask| ask / (1.0 - tax)),
                    given: Vec::new(),
                    held,
                }
            })
            .collect()
    }

    /// The deal at one place of a pair's delivery system from `books`, whether or not it meets the
    /// minimums.
    ///
    /// The hold is filled with market goods alone, and then with contracts (ADR 0030): each of
    /// `lots` is tried by itself, and those that raise the profit are tried again in order of how
    /// much, each taken when the profit with it and those already taken is higher still. A
    /// contract's items are asks at no cost beside the market's, so they share the bids and the
    /// hold with market goods of their type in one fill, and are sold first. Every contract taken
    /// has to pay its price, the minimum profit, and the least return of a unit (ADR 0035) from
    /// what is carried of it, and once the deal meets the minimum profit and return, a contract
    /// that would take it below them is not taken.
    #[allow(clippy::too_many_arguments)]
    fn filled(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        books: &[Book],
        lots: &[usize],
        assets: Option<&Holding>,
        place: i64,
    ) -> Option<Deal> {
        let tax = self.taxes.at(place);
        let character = assets.map(|held| held.character);
        let build = |held: Held| self.assemble(market, params, pair, place, character, held);
        let meets = |deal: &Option<Deal>| deal.as_ref().is_some_and(|it| it.meets_minimums(params));
        let held = |chosen: &[usize]| self.hold(books.to_vec(), chosen, params, tax);
        if lots.is_empty() {
            return held(&[]).and_then(build);
        }
        let market_goods = held(&[]);
        let alone = market_goods.as_ref().map_or(0.0, |held| held.profit);
        let mut gains: Vec<(f64, usize)> = lots
            .iter()
            .filter_map(|&lot| {
                let gain = held(&[lot])?.profit - alone;
                (gain > 0.0).then_some((gain, lot))
            })
            .collect();
        gains.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let start = market_goods.and_then(build);
        // Contracts in order of gain, each taken when it raises the profit and, once the deal meets
        // the minimums or when `strict`, keeps them met.
        let greedy = |strict: bool| {
            let (mut chosen, mut profit) = (Vec::new(), alone);
            let mut best = start.clone();
            for &(_, lot) in &gains {
                let mut with = chosen.clone();
                with.push(lot);
                let Some(filled) = held(&with).filter(|filled| filled.profit > profit) else {
                    continue;
                };
                let higher = filled.profit;
                let deal = build(filled);
                if (strict || meets(&best)) && !meets(&deal) {
                    continue;
                }
                (chosen, profit, best) = (with, higher, deal);
            }
            best
        };
        // Where the contracts taken by profit end below the minimums, those that keep them met are
        // taken instead, down to the market goods alone.
        let best = greedy(false);
        match meets(&best) {
            true => best,
            false => greedy(true),
        }
    }

    /// The hold filled from `books` with the contracts `chosen` bought. `None` when nothing pays,
    /// when they cost more than the budget, or when one of them does not pay as [`pays`] has it
    /// from what is carried of it.
    fn hold<'b>(
        &self,
        mut books: Vec<Book<'b>>,
        chosen: &[usize],
        params: &Params,
        tax: f64,
    ) -> Option<Held<'b>> {
        let price: f64 = chosen.iter().map(|&lot| self.lots[lot].price).sum();
        let limits = Limits {
            budget: params.limits.budget - price,
            ..params.limits
        };
        if limits.budget < 0.0 {
            return None;
        }
        for &lot in chosen {
            for part in &self.lots[lot].parts {
                let book = books.iter_mut().find(|book| Some(book.number) == part.kind);
                if let Some(book) = book {
                    book.given.push((lot, part.units));
                    // A contract's units earn whatever they sell for.
                    book.floor = 0.0;
                }
            }
        }
        let filled = fill_books(&mut books, params, &limits, tax)?;
        let (kept, _, fill) = &filled;
        let mut sales = vec![0.0; chosen.len()];
        for (share, (index, _)) in fill.shares.iter().zip(kept) {
            let given = &books[*index].given;
            for part in share.parts.iter().filter(|part| part.ask < given.len()) {
                let lot = given[part.ask].0;
                let at = chosen.iter().position(|&one| one == lot);
                sales[at.expect("a contract given is chosen")] +=
                    part.sold.units as f64 * part.sold.price * (1.0 - tax);
            }
        }
        let paid = |(&lot, &sale): (&usize, &f64)| pays(sale, self.lots[lot].price, params);
        if !chosen.iter().zip(&sales).all(paid) {
            return None;
        }
        Some(Held {
            profit: fill.profit - price,
            books,
            filled,
            lots: chosen.to_vec(),
        })
    }

    /// The deal of a filled hold, whether or not it meets the minimums. `None` when it holds nothing.
    fn assemble(
        &self,
        market: &Market,
        params: &Params,
        pair: &Pair,
        place: i64,
        character: Option<u64>,
        held: Held,
    ) -> Option<Deal> {
        let source = &self.sources[pair.source as usize];
        let system = pair.system as usize;
        let from_region = market.graph.region(source.number);
        let to_region = market.graph.region(system);
        let tax = self.taxes.at(place);
        let structure = source.station >= FIRST_STRUCTURE_ID || place >= FIRST_STRUCTURE_ID;
        let Held {
            books,
            filled: (kept, candidates, filled),
            lots: chosen,
            ..
        } = held;
        let mut lines = Vec::new();
        let mut held_lines = Vec::new();
        // What the contracts' items sold, by the contract and the kind, with their flags.
        let mut given: HashMap<(usize, usize), (Vec<Sold>, Flags)> = HashMap::new();
        for ((share, candidate), (index, bids)) in
            filled.shares.into_iter().zip(&candidates).zip(&kept)
        {
            if share.units == 0 {
                continue;
            }
            let book = &books[*index];
            let kind = book.kind;
            let average = market.averages.get(&kind.type_id).copied();
            let flags_of = |sold: &[Sold]| {
                let mut flags = Flags {
                    price: false,
                    single: kind.lone_buy.contains(&to_region),
                    new: false,
                    structure,
                };
                for sold in sold {
                    if let Some(order) = bids.iter().find(|order| order.order_id == sold.order_id) {
                        flags = flags.merge(order_flags(order, average, market.now));
                    }
                }
                flags
            };
            let lots = book.given.len();
            for (at, &(lot, _)) in book.given.iter().enumerate() {
                let parts = share.parts.iter().filter(|part| part.ask == at);
                let sold = merged(parts.map(|part| part.sold));
                if !sold.is_empty() {
                    let flags = flags_of(&sold);
                    given.insert((lot, book.number), (sold, flags));
                }
            }
            let asset_at = book.held_at();
            if let (Some(at), Some(part)) = (asset_at, book.held) {
                let parts = share.parts.iter().filter(|it| it.ask == at);
                let parts: Vec<Part> = parts.copied().collect();
                if let Some(last) = parts.last() {
                    let units: u64 = parts.iter().map(|part| part.sold.units).sum();
                    let sale = sum(parts.iter().map(|it| it.sold.units as f64 * it.sold.price));
                    let bids = merged(parts.iter().map(|part| part.sold));
                    let cost = units as f64 * part.value;
                    held_lines.push(AssetLine {
                        type_id: kind.type_id,
                        held: part.units,
                        units,
                        value: part.value,
                        cost,
                        sale,
                        profit: sale * (1.0 - tax) - cost,
                        volume: units as f64 * candidate.volume,
                        lowest_bid: last.sold.price,
                        flags: flags_of(&bids),
                        bids,
                    });
                }
            }
            let share = match (lots, asset_at) {
                (0, None) => share,
                _ => bought(&share, candidate, |ask| {
                    ask >= lots && Some(ask) != asset_at
                }),
            };
            if share.units == 0 {
                continue;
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
                flags: flags_of(&share.bids),
                bids: share.bids,
            });
        }
        lines.sort_by(|a, b| {
            b.profit
                .total_cmp(&a.profit)
                .then(a.type_id.cmp(&b.type_id))
        });
        // The best bid that a cargo may count on, by kind. Only a contract's items left behind are
        // ranked by it, and it says whether bids were there to take them.
        let best_bid: HashMap<usize, f64> = kept
            .iter()
            .filter(|_| !chosen.is_empty())
            .filter_map(|(index, bids)| Some((books[*index].number, bids.first()?.price)))
            .collect();
        let mut lots: Vec<Lot> = chosen
            .iter()
            .map(|&lot| self.lot(lot, &given, &best_bid, 1.0 - tax, params, structure))
            .collect();
        lots.sort_by(|a, b| {
            b.profit
                .total_cmp(&a.profit)
                .then(a.contract_id.cmp(&b.contract_id))
        });
        held_lines.sort_by(|a, b| {
            b.profit
                .total_cmp(&a.profit)
                .then(a.type_id.cmp(&b.type_id))
        });
        if lines.is_empty() && lots.is_empty() && held_lines.is_empty() {
            return None;
        }
        let total = |of: fn(&Line) -> f64| lines.iter().map(of).sum::<f64>();
        let of_lots = |of: fn(&Lot) -> f64| lots.iter().map(of).sum::<f64>();
        let of_held = |of: fn(&AssetLine) -> f64| held_lines.iter().map(of).sum::<f64>();
        let mut used = vec![(to_region, Side::Buy)];
        if params.bids.needs_asks() {
            used.push((to_region, Side::Sell));
        }
        let taken = |type_id: i32, bought: bool| {
            let bought = bought.then_some((from_region, Side::Sell));
            bought
                .iter()
                .chain(&used)
                .filter_map(|&(region, side)| market.snapshot.taken(region, side, type_id))
                .min()
        };
        let lines_taken = lines.iter().filter_map(|line| taken(line.type_id, true));
        let sold = lots.iter().flat_map(|lot| &lot.items);
        let sold = sold.filter(|item| item.carried > 0);
        let lots_taken = sold.filter_map(|item| taken(item.type_id, false));
        // An asset is valued with the bids where it is, so their age counts too (ADR 0037).
        let held_taken = held_lines.iter().filter_map(|line| {
            let valued = market.snapshot.taken(from_region, Side::Buy, line.type_id);
            taken(line.type_id, false).into_iter().chain(valued).min()
        });
        let listed = match lots.is_empty() {
            true => None,
            false => market.snapshot.contracts_as_of.get(&from_region).copied(),
        };
        Some(Deal {
            from: Spot {
                system: market.graph.id(source.number),
                location: source.station,
            },
            to: Spot {
                system: market.graph.id(system),
                location: place,
            },
            jumps: pair.jumps,
            cost: total(|line| line.cost) + of_lots(|lot| lot.price) + of_held(|line| line.cost),
            sale: total(|line| line.sale) + of_lots(|lot| lot.sale) + of_held(|line| line.sale),
            // The fill chose the goods by their profit alone: the extra is the same for any cargo of
            // the pair, so it moves no choice of the fill (ADR 0034).
            profit: total(|line| line.profit)
                + of_lots(|lot| lot.profit)
                + of_held(|line| line.profit)
                - params.extra.of(pair.jumps),
            extra: params.extra,
            min_item_roi: params.min_item_roi,
            volume: total(|line| line.volume)
                + of_lots(|lot| lot.volume)
                + of_held(|line| line.volume),
            as_of: lines_taken
                .chain(lots_taken)
                .chain(held_taken)
                .chain(listed)
                .min(),
            flags: lines
                .iter()
                .map(|line| line.flags)
                .chain(lots.iter().map(|lot| lot.flags))
                .chain(held_lines.iter().map(|line| line.flags))
                .fold(Flags::default(), Flags::merge),
            lines,
            lots,
            assets: match (character, held_lines.is_empty()) {
                (Some(character), false) => Some(Assets {
                    character,
                    name: market
                        .snapshot
                        .characters
                        .get(&character)
                        .map_or_else(|| crate::sso::name_of(None).to_string(), Clone::clone),
                    lines: held_lines,
                }),
                _ => None,
            },
            own_tax: self.taxes.own(place),
            others: Vec::new(),
        })
    }

    /// A contract of a deal, from what its items sold (`given`, by the contract and the kind), as
    /// ADR 0030 shows it: every item, the volume that pays, and the total.
    fn lot(
        &self,
        number: usize,
        given: &HashMap<(usize, usize), (Vec<Sold>, Flags)>,
        best_bid: &HashMap<usize, f64>,
        keep: f64,
        params: &Params,
        structure: bool,
    ) -> Lot {
        let lot = &self.lots[number];
        let contract = &lot.open.contract;
        let mut items: Vec<((u8, f64), LotItem)> = lot
            .parts
            .iter()
            .map(|part| {
                let sold = part.kind.and_then(|kind| given.get(&(number, kind)));
                let (bids, flags) = sold.cloned().unwrap_or_default();
                let carried: u64 = bids.iter().map(|sold| sold.units).sum();
                let sale = sum(bids.iter().map(|sold| sold.units as f64 * sold.price));
                let volume = part.volume.unwrap_or(0.0);
                let bid = part.kind.and_then(|kind| best_bid.get(&kind));
                // Carried first, then those with a bid here, then those valued at 0.
                let rank = match (carried, bid) {
                    (0, Some(bid)) => (1, bid / volume),
                    (0, None) => (2, 0.0),
                    (carried, _) => (0, sale / carried as f64 / volume),
                };
                // A bid here, usable under the bid filters, means the hold was what fell short.
                let left = match (carried < part.units, part.blueprint_copy, part.lost, bid) {
                    (false, ..) => None,
                    (true, true, ..) => Some(Left::BlueprintCopy),
                    (true, false, true, _) => Some(Left::RigLost),
                    (true, false, false, Some(_)) => Some(Left::NoRoom),
                    (true, false, false, None) => Some(Left::NoBuyOrder),
                };
                let item = LotItem {
                    type_id: part.type_id,
                    units: part.units,
                    carried,
                    needed: 0,
                    sale,
                    volume: part.volume,
                    blueprint_copy: part.blueprint_copy,
                    left,
                    assembled: part.assembled,
                    bids,
                    flags,
                };
                (rank, item)
            })
            .collect();
        items.sort_by(|(a, one), (b, other)| {
            a.0.cmp(&b.0)
                .then(b.1.total_cmp(&a.1))
                .then(one.type_id.cmp(&other.type_id))
                .then(one.blueprint_copy.cmp(&other.blueprint_copy))
                .then(one.left.cmp(&other.left))
        });
        let mut items: Vec<LotItem> = items.into_iter().map(|(_, item)| item).collect();
        let viable = needed(&mut items, least_sale(lot.price, params), keep);
        let sale: f64 = items.iter().map(|item| item.sale).sum();
        let volume = |item: &LotItem, units: u64| units as f64 * item.volume.unwrap_or(0.0);
        let known = items.iter().all(|item| item.volume.is_some());
        let every: f64 = items.iter().map(|item| volume(item, item.units)).sum();
        Lot {
            contract_id: contract.contract_id,
            price: lot.price,
            title: contract.title.clone(),
            issuer_id: contract.issuer_id,
            expires: contract.date_expired,
            sale,
            profit: sale * keep - lot.price,
            volume: items.iter().map(|item| volume(item, item.carried)).sum(),
            viable,
            total_volume: match known {
                true => every,
                false => contract.volume.unwrap_or(every),
            },
            flags: items.iter().map(|item| item.flags).fold(
                Flags {
                    structure,
                    ..Flags::default()
                },
                Flags::merge,
            ),
            items,
        }
    }
}

/// The most times the range of least returns of each unit tried for a deal that fails the minimum
/// return is halved (ADR 0035).
const HALVINGS: usize = 8;

/// The deal of `at`, the fill under a least return of each unit, that meets the minimums: the one
/// under `--min-item-roi` where it does, and otherwise the one under the lowest higher least return
/// found whose deal does (ADR 0035). `None` where none is found.
///
/// Only a deal that fails the minimum return and meets the minimum profit is filled again: a higher
/// least return leaves fewer units, which raises the return and lowers the profit. So the lowest
/// least return whose deal meets the minimum return is sought, between `--min-item-roi` and
/// `--min-roi`, and its deal is kept where it meets the minimum profit too. At `--min-roi` every
/// unit returns at least that, so the deal does unless an extra cost (ADR 0034) takes it below;
/// then a higher one would only take out units that return more than the deal, which lowers its
/// return again, and the pair has no deal. The range is halved, at most [`HALVINGS`] times,
/// upwards where the deal falls short of the minimum return and downwards where it meets it or
/// carries nothing. Of the deals filled, the one under the lowest least return that meets every
/// minimum is kept. That is the lowest there is, to within the last range, where a higher least
/// return never lowers the return or raises the profit; a greedy fill (ADR 0013) under a limit
/// that the units left out made room in does not promise it.
///
/// The least returns tried are whole hundredths of a percent, `--min-roi` rounded up, so that the
/// one a deal was found with is shown exactly and gives the same deal as `--min-item-roi`.
fn retried(params: &Params, at: impl Fn(f64) -> Option<Deal>) -> Option<Deal> {
    let first = at(params.min_item_roi)?;
    if first.meets_minimums(params) {
        return Some(first);
    }
    let returns = |deal: &Deal| deal.roi() >= params.min_roi;
    if params.min_roi <= 0.0 || returns(&first) || first.profit < params.min_profit {
        return None;
    }
    // In hundredths of a percent; the lower end need not be whole. The upper one is kept from
    // rounding up past a whole one by a hair.
    let mut low = params.min_item_roi * 1e4;
    let mut high = (params.min_roi * 1e4 - 1e-6).ceil();
    if high <= low {
        return None;
    }
    let top = at(hundredths(high)).filter(returns)?;
    let mut found = top.meets_minimums(params).then_some(top);
    for _ in 0..HALVINGS {
        let middle = ((low + high) / 2.0).floor();
        if middle <= low {
            break;
        }
        match at(hundredths(middle)) {
            Some(deal) if !returns(&deal) => low = middle,
            deal => {
                high = middle;
                found = deal.filter(|deal| deal.meets_minimums(params)).or(found);
            }
        }
    }
    found
}

/// A least return of `count` hundredths of a percent, as a share, read as `--min-item-roi` reads
/// one: 547 is 5.47 / 100.
fn hundredths(count: f64) -> f64 {
    count / 100.0 / 100.0
}

/// The sum of amounts, which is 0 and not -0 for none: `Sum` for `f64` starts at -0.0, which
/// reads as `-0.00` where it is shown.
fn sum(amounts: impl Iterator<Item = f64>) -> f64 {
    amounts.fold(0.0, |total, amount| total + amount)
}

/// The volume that pays `need` after tax: the carried units are taken in order of their sale value
/// per m³, and each item's units among them are counted as `needed` (ADR 0030).
fn needed(items: &mut [LotItem], need: f64, keep: f64) -> f64 {
    let mut units: Vec<(f64, usize, Sold)> = items
        .iter()
        .enumerate()
        .flat_map(|(at, item)| {
            let volume = item.volume.unwrap_or(0.0);
            item.bids
                .iter()
                .map(move |sold| (sold.price / volume, at, *sold))
        })
        .collect();
    units.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let (mut sale, mut viable) = (0.0, 0.0);
    for (_, at, sold) in units {
        if sale >= need {
            break;
        }
        let each = sold.price * keep;
        // The fewest units that reach it, kept from rounding up by a hair.
        let count = ((need - sale) / each * (1.0 - 1e-12)).ceil().max(1.0);
        let count = (count as u64).min(sold.units);
        items[at].needed += count;
        sale += count as f64 * each;
        viable += count as f64 * items[at].volume.unwrap_or(0.0);
    }
    viable
}

/// A share of market goods, contracts' units, and assets, as the share of the market goods alone:
/// of the asks those that `market` says are the sell orders.
fn bought(share: &Share, candidate: &Candidate, market: impl Fn(usize) -> bool) -> Share {
    let parts: Vec<Part> = share
        .parts
        .iter()
        .filter(|part| market(part.ask))
        .copied()
        .collect();
    let mut bought = Share {
        bids: merged(parts.iter().map(|part| part.sold)),
        ..Share::default()
    };
    for part in &parts {
        let (units, ask) = (part.sold.units, candidate.asks[part.ask].price);
        bought.units += units;
        bought.cost += units as f64 * ask;
        bought.sale += units as f64 * part.sold.price;
        bought.highest_ask = ask;
        bought.lowest_bid = part.sold.price;
    }
    bought.parts = parts;
    bought
}

/// Sales into the same order one after another, as one.
fn merged(sales: impl IntoIterator<Item = Sold>) -> Vec<Sold> {
    let mut found: Vec<Sold> = Vec::new();
    for sold in sales {
        match found.last_mut() {
            Some(last) if last.order_id == sold.order_id => last.units += sold.units,
            _ => found.push(sold),
        }
    }
    found
}

/// A filled hold of one place, with the contracts bought for it.
struct Held<'a> {
    books: Vec<Book<'a>>,
    filled: Filled<'a>,
    lots: Vec<usize>,
    /// The fill's, less the contracts' prices.
    profit: f64,
}

/// An item's orders at both ends of a deal.
#[derive(Clone)]
struct Book<'a> {
    /// Of the kind.
    number: usize,
    kind: &'a Kind<'a>,
    sells: &'a [MarketOrder],
    /// Those that can be filled at the delivery place, highest first.
    bids: Vec<&'a MarketOrder>,
    /// What is for sale in the delivery region.
    asks: Option<Asks>,
    /// The highest bid that earns nothing on the sell orders, at the tax of the delivery place; 0
    /// once a contract gives units, which earn whatever they sell for.
    floor: f64,
    /// The units that contracts give, by contract. They are paid for with the contract, so they
    /// are asks at no cost, before the sell orders (ADR 0030).
    given: Vec<(usize, u64)>,
    /// The units a character holds at the source, of the deal's one character (ADR 0037): an ask at
    /// what they count as costing, which spends nothing, before the sell orders of that price or
    /// more.
    held: Option<HoldingPart>,
}

impl Book<'_> {
    /// The index of the asks of the character's assets among the candidate's asks.
    fn held_at(&self) -> Option<usize> {
        let part = self.held?;
        let cheaper = self.sells.iter().filter(|order| order.price < part.value);
        Some(self.given.len() + cheaper.count())
    }

    fn candidate(&self, bids: &[&MarketOrder]) -> Candidate {
        let given = self.given.iter().map(|&(_, units)| Ask::paid(0.0, units));
        let mut sells: Vec<Ask> = (self.sells.iter())
            .map(|order| Ask::paid(order.price, order.volume_remain as u64))
            .collect();
        if let (Some(at), Some(part)) = (self.held_at(), self.held) {
            let held = Ask {
                price: part.value,
                units: part.units,
                paid: false,
            };
            sells.insert(at - self.given.len(), held);
        }
        Candidate {
            type_id: self.kind.type_id,
            volume: self.kind.volume,
            asks: given.chain(sells).collect(),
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

/// A filled hold: the index of each book offered, with the bids it may count on, what was offered
/// to the fill, and what it took.
type Filled<'a> = (Vec<(usize, Vec<&'a MarketOrder>)>, Vec<Candidate>, Fill);

/// Fills the hold from the bids a cargo may count on, within `limits`.
///
/// A bid that the cargo leaves too few units for, after those above it, cannot be sold into. It must
/// neither stand behind the others nor be the one that is skipped, since the best bid that can be
/// used would then be counted on. How much is carried is known only after the fill, so such bids
/// are taken out and the hold is filled again, until there are none.
fn fill_books<'a>(
    books: &mut [Book<'a>],
    params: &Params,
    limits: &Limits,
    tax: f64,
) -> Option<Filled<'a>> {
    loop {
        let mut items = Vec::new();
        let mut candidates = Vec::new();
        for (index, book) in books.iter().enumerate() {
            if book.sells.is_empty() && book.given.is_empty() && book.held.is_none() {
                continue;
            }
            let bids = steady(&book.bids, book.asks, &params.bids, book.floor);
            if !bids.is_empty() {
                candidates.push(book.candidate(&bids));
                items.push((index, bids));
            }
        }
        let filled = fill(&candidates, limits, tax, params.min_item_roi)?;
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
            return Some((items, candidates, filled));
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

/// Whether a contract's items, selling for `sale` after tax, pay its price and the minimum profit,
/// earn something (ADR 0030), and return the least return of a unit on its price, as a whole (ADR
/// 0035).
fn pays(sale: f64, price: f64, params: &Params) -> bool {
    sale > price
        && sale >= price + params.min_profit.max(0.0)
        && returns(sale, price, params.min_item_roi)
}

/// What a contract's items have to sell for after tax to pay it, as [`pays`] has it.
fn least_sale(price: f64, params: &Params) -> f64 {
    price + params.min_profit.max(0.0).max(price * params.min_item_roi)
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
        .then(a.character().cmp(&b.character()))
}

/// What a sale is compared by. The same order has the same key, and so do two orders for one type
/// at one price, such as those that buy one thing at one price at many stations.
fn key(type_id: i32, sold: &Sold) -> (i32, u64) {
    (type_id, sold.price.to_bits())
}

/// What each contract of a deal sells, as one list of a type and the sales into each order.
fn lot_sales(deal: &Deal) -> impl Iterator<Item = (i32, &Sold)> {
    let items = deal.lots.iter().flat_map(|lot| &lot.items);
    items.flat_map(|item| item.bids.iter().map(|sold| (item.type_id, sold)))
}

/// The lines of the assets a deal carries (ADR 0037).
fn held_lines(deal: &Deal) -> impl Iterator<Item = &AssetLine> {
    deal.assets.iter().flat_map(|assets| &assets.lines)
}

/// A deal that will be listed, and what it sells: the types with the prices they sell for.
struct Row {
    deal: Deal,
    sold: HashSet<(i32, u64)>,
}

impl Row {
    fn new(deal: Deal) -> Self {
        let lines = deal.lines.iter();
        let sold = lines
            .flat_map(|line| line.bids.iter().map(|sold| key(line.type_id, sold)))
            .chain(lot_sales(&deal).map(|(type_id, sold)| key(type_id, sold)))
            .chain(
                held_lines(&deal)
                    .flat_map(|line| line.bids.iter().map(|sold| key(line.type_id, sold))),
            )
            .collect();
        Self { deal, sold }
    }

    /// The share of `deal`'s profit that comes from what this row sells too, at the same price. A
    /// line's profit is spread evenly over its units, an asset line's likewise, and a contract's
    /// over its carried units. The
    /// profit is that of the cargo, before the extra cost, which is no part of what is sold.
    fn shared(&self, deal: &Deal) -> f64 {
        let in_both = |type_id: i32, bids: &[Sold]| -> u64 {
            let in_both = bids
                .iter()
                .filter(|sold| self.sold.contains(&key(type_id, sold)));
            in_both.map(|sold| sold.units).sum()
        };
        let (shared, gross) = deal.lines.iter().fold((0.0, 0.0), |(shared, gross), line| {
            let units = in_both(line.type_id, &line.bids);
            let part = line.profit * units as f64 / line.units as f64;
            (shared + part, gross + line.profit)
        });
        let (shared, gross) = deal
            .lots
            .iter()
            .fold((shared, gross), |(shared, gross), lot| {
                let items = lot.items.iter();
                let units: u64 = items
                    .clone()
                    .map(|item| in_both(item.type_id, &item.bids))
                    .sum();
                let carried: u64 = items.map(|item| item.carried).sum();
                let part = lot.profit * units as f64 / carried as f64;
                (shared + part, gross + lot.profit)
            });
        let (shared, gross) = held_lines(deal).fold((shared, gross), |(shared, gross), line| {
            let units = in_both(line.type_id, &line.bids);
            let part = line.profit * units as f64 / line.units as f64;
            (shared + part, gross + line.profit)
        });
        shared / gross
    }

    /// A deal of one character's assets is the same haul only as another of that character's,
    /// and a deal without assets only as another without (ADR 0037): the assets are not for
    /// sale to anyone else.
    fn is_same_haul(&self, deal: &Deal) -> bool {
        self.deal.from == deal.from
            && self.deal.character() == deal.character()
            && self.shared(deal) >= SAME_HAUL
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
