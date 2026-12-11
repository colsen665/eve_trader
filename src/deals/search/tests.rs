use super::*;
use crate::deals::steady::BidFilter;
use crate::deals::tax::OwnTax;
use crate::deals::{Extra, Limits};
use crate::esi::markets::OrderRange;
use crate::graph::tests::{ANY, crowded_traded_world, crowded_world, traded_world};
use crate::market::query::{Place, parse_floor};
use crate::market::snapshot::RegionBook;
use crate::static_data::SecurityFilter;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::sync::Arc;

const NOW: i64 = 1_000_000;

/// A world and its orders, owned.
struct Setup {
    statics: StaticData,
    graph: Arc<Graph>,
    reach: Reach,
    snapshot: Snapshot,
    averages: HashMap<i32, f64>,
    taxes: Vec<StationTax>,
}

impl Setup {
    fn new(statics: StaticData, sells: Vec<MarketOrder>, buys: Vec<MarketOrder>) -> Self {
        let graph = Arc::new(Graph::new(&statics));
        let book = |side, orders: Vec<MarketOrder>| -> Vec<RegionBook> {
            let mut regions: HashMap<i32, Vec<MarketOrder>> = HashMap::new();
            for order in orders {
                let region = graph.region(graph.number(order.system_id).unwrap());
                regions.entry(region).or_default().push(order);
            }
            regions
                .into_iter()
                .map(|(region, orders)| RegionBook {
                    region,
                    side,
                    orders,
                    as_of: Some(NOW - i64::from(region)),
                    pages: 1,
                    failed: Vec::new(),
                    mixed: false,
                })
                .collect()
        };
        let mut books = book(Side::Sell, sells);
        books.extend(book(Side::Buy, buys));
        Self {
            snapshot: Snapshot::new(&books, true, &statics),
            reach: Reach::new(graph.clone()),
            averages: HashMap::new(),
            taxes: Vec::new(),
            graph,
            statics,
        }
    }

    fn market(&self) -> Market<'_> {
        Market {
            statics: &self.statics,
            graph: &self.graph,
            reach: &self.reach,
            snapshot: &self.snapshot,
            averages: &self.averages,
            taxes: &self.taxes,
            now: NOW,
        }
    }

    /// The tax of a place, where the usual one is `usual`.
    fn tax(&self, usual: f64, place: i64) -> f64 {
        let own = self
            .taxes
            .iter()
            .find(|it| it.station == place && NOW < it.end);
        own.map_or(usual, |own| usual * own.share)
    }

    fn search(&self, query: &Query, params: &Params) -> Found {
        let ends = Ends::find(query, &self.graph, &self.statics);
        search(&self.market(), query, &ends, params)
    }
}

fn order(id: i64, type_id: i32, system: i32, price: f64, units: i32) -> MarketOrder {
    MarketOrder {
        order_id: id,
        location_id: 60_000_000 + i64::from(system),
        price,
        issued: 0,
        type_id,
        system_id: system,
        volume_remain: units,
        min_volume: 1,
        duration: 90,
        range: OrderRange::Station,
        is_buy_order: false,
        partly_filled: false,
        npc: false,
    }
}

fn params() -> Params {
    Params {
        limits: Limits {
            cargo: 1000.0,
            budget: f64::INFINITY,
            collateral: f64::INFINITY,
        },
        extra: Extra::default(),
        tax: 0.0,
        min_profit: 0.0,
        min_roi: 0.0,
        min_item_roi: 0.0,
        sort: SortKey::ProfitPerJump,
        depth: 10,
        hide_flagged: false,
        bids: BidFilter::default(),
        include_npc: false,
        market: true,
        assets: false,
    }
}

/// 1 - 2 - 3 in region 1, all high security. 3 - 4 leads to region 2.
fn line() -> StaticData {
    traded_line(&[], &[])
}

/// The types of 1 to 5, which in `traded_line(&TYPES, &TYPES)` the owner of every station trades.
const TYPES: [i32; 5] = [1, 2, 3, 4, 5];

/// `line`, where the owner of every station supplies the types `supply` and demands the types
/// `demand`, so that an order of those that lasts over 90 days is an NPC's (ADR 0029).
fn traded_line(supply: &[i32], demand: &[i32]) -> StaticData {
    traded_world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.9, 1), (4, 0.9, 2)],
        &[(1, 2), (2, 3), (3, 4)],
        supply,
        demand,
    )
}

#[test]
fn a_deal_is_found_with_its_figures() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let buys = vec![order(2, 1, 4, 20.0, 3)];
    let found = Setup::new(line(), sells, buys).search(&Query::default(), &params());
    assert_eq!(found.deals.len(), 1);
    let deal = &found.deals[0];
    assert_eq!((deal.from.system, deal.to.system, deal.jumps), (1, 4, 3));
    assert_eq!(
        (deal.cost, deal.sale, deal.profit, deal.volume),
        (30.0, 60.0, 30.0, 3.0)
    );
    assert_eq!((deal.per_jump(), deal.roi()), (10.0, 1.0));
    assert_eq!(
        (deal.lines[0].bids[0].order_id, deal.lines[0].bids[0].units),
        (2, 3)
    );
    assert_eq!(deal.as_of, Some(NOW - 2), "the older of the two books");
}

#[test]
fn profit_per_jump_prefers_the_nearer() {
    let sells = vec![order(1, 1, 1, 10.0, 5), order(2, 2, 1, 10.0, 5)];
    let buys = vec![order(3, 1, 4, 20.0, 5), order(4, 2, 2, 15.0, 5)];
    let setup = Setup::new(line(), sells, buys);
    let first = |sort| {
        setup
            .search(&Query::default(), &Params { sort, ..params() })
            .deals[0]
            .to
            .system
    };
    assert_eq!(
        first(SortKey::ProfitPerJump),
        2,
        "25 over 1 jump, against 50 over 3"
    );
    assert_eq!(first(SortKey::Profit), 4);
}

#[test]
fn a_ranged_order_is_delivered_to_the_nearest_place_and_shown_once() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let ranged = MarketOrder {
        range: OrderRange::Region,
        ..order(2, 1, 3, 20.0, 5)
    };
    let found = Setup::new(line(), sells, vec![ranged]).search(&Query::default(), &params());
    assert_eq!(found.deals.len(), 1, "one haul, not one for each system");
    let deal = &found.deals[0];
    assert_eq!((deal.to.system, deal.jumps), (2, 1));
    let others: Vec<(i32, u16)> = deal.others.iter().map(|o| (o.to.system, o.jumps)).collect();
    assert_eq!(
        others,
        [(3, 2)],
        "system 1 has no other station to deliver to"
    );
}

#[test]
fn a_haul_never_ends_where_it_started() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let found = Setup::new(line(), sells, vec![order(2, 1, 1, 20.0, 5)])
        .search(&Query::default(), &params());
    assert_eq!(found.deals, []);
}

#[test]
fn several_items_share_a_hold() {
    let sells = vec![order(1, 1, 1, 10.0, 5), order(2, 2, 1, 10.0, 5)];
    let buys = vec![order(3, 1, 2, 20.0, 5), order(4, 2, 2, 30.0, 5)];
    let found = Setup::new(line(), sells, buys).search(&Query::default(), &params());
    let types: Vec<i32> = found.deals[0]
        .lines
        .iter()
        .map(|line| line.type_id)
        .collect();
    assert_eq!(types, [2, 1], "the most profitable first");
}

#[test]
fn the_minimums_apply_to_the_deal() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let buys = vec![order(2, 1, 2, 20.0, 5)];
    let setup = Setup::new(line(), sells, buys);
    let count = |params: Params| setup.search(&Query::default(), &params).deals.len();
    assert_eq!(
        count(Params {
            min_profit: 50.0,
            ..params()
        }),
        1
    );
    assert_eq!(
        count(Params {
            min_profit: 50.1,
            ..params()
        }),
        0
    );
    assert_eq!(
        count(Params {
            min_roi: 1.0,
            ..params()
        }),
        1
    );
    assert_eq!(
        count(Params {
            min_roi: 1.1,
            ..params()
        }),
        0
    );
}

#[test]
fn flags_are_set_and_hiding_leaves_the_orders_out() {
    let sells = vec![order(1, 1, 1, 10.0, 50), order(5, 1, 2, 999.0, 1)];
    let new = MarketOrder {
        issued: NOW - 60,
        ..order(2, 1, 4, 20.0, 5)
    };
    let buys = vec![new, order(3, 1, 4, 15.0, 5)];
    let mut setup = Setup::new(line(), sells, buys);
    setup.averages = HashMap::from([(1, 6.0)]);
    let flags = |setup: &Setup| {
        setup.search(&Query::default(), &params()).deals[0]
            .flags
            .letters()
    };
    assert_eq!(
        flags(&setup),
        "PN",
        "20 is above 3 x 6, and the order is new"
    );
    let hidden = Params {
        hide_flagged: true,
        ..params()
    };
    let found = setup.search(&Query::default(), &hidden);
    assert_eq!(
        found.deals[0].lines[0]
            .bids
            .iter()
            .map(|sold| (sold.order_id, sold.units))
            .collect::<Vec<_>>(),
        [(3, 5)],
        "the rest of the book is still there"
    );
    assert!(!found.deals[0].flags.any());
}

#[test]
fn a_single_buy_order_is_flagged() {
    let sells = vec![order(1, 1, 1, 10.0, 5), order(3, 1, 1, 11.0, 5)];
    let setup = Setup::new(line(), sells, vec![order(2, 1, 4, 20.0, 3)]);
    let found = setup.search(&Query::default(), &params());
    assert_eq!(found.deals[0].flags.letters(), "1");
    let hidden = Params {
        hide_flagged: true,
        ..params()
    };
    assert_eq!(setup.search(&Query::default(), &hidden).deals, []);
}

#[test]
fn the_buying_side_is_not_flagged() {
    // One sell order, at far above the average, and two ordinary bids above it.
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let buys = vec![order(2, 1, 4, 20.0, 3), order(3, 1, 4, 19.0, 3)];
    let mut setup = Setup::new(line(), sells, buys);
    setup.averages = HashMap::from([(1, 7.0)]);
    let hidden = Params {
        hide_flagged: true,
        ..params()
    };
    let found = setup.search(&Query::default(), &hidden);
    assert_eq!(found.deals[0].flags.letters(), "");
    assert_eq!(found.deals[0].lines[0].units, 5);
    setup.averages = HashMap::from([(1, 3.0)]);
    assert_eq!(
        setup.search(&Query::default(), &params()).deals[0]
            .flags
            .letters(),
        "P",
        "a bid above 3 x 3 still is"
    );
}

/// Sells 1 at system 1. Bids for it reach everywhere, and each system has a trifle of its own.
fn near_duplicates(trifle: f64) -> Setup {
    let mut sells = vec![order(1, 1, 1, 10.0, 10)];
    let mut buys = vec![MarketOrder {
        range: OrderRange::Region,
        ..order(2, 1, 3, 20.0, 10)
    }];
    for system in [2, 3] {
        let id = i64::from(system);
        sells.push(order(10 + id, system, 1, 10.0, 1));
        buys.push(order(20 + id, system, system, 10.0 + trifle, 1));
    }
    Setup::new(line(), sells, buys)
}

#[test]
fn a_cargo_that_differs_in_a_trifle_is_the_same_haul() {
    let found = near_duplicates(20.0).search(&Query::default(), &params());
    assert_eq!(found.deals.len(), 1, "100 of 120 is shared");
    assert_eq!(found.deals[0].others.len(), 1);
    assert_eq!(found.deals[0].others[0].to.system, 3);
}

#[test]
fn a_cargo_that_differs_in_more_is_another_haul() {
    let found = near_duplicates(30.0).search(&Query::default(), &params());
    assert_eq!(found.deals.len(), 2, "100 of 130 is shared");
}

#[test]
fn another_order_at_the_same_price_is_the_same_haul_and_at_another_price_is_not() {
    let count = |price| {
        let sells = vec![order(1, 1, 1, 10.0, 5)];
        let buys = vec![order(2, 1, 2, 20.0, 5), order(3, 1, 3, price, 5)];
        Setup::new(line(), sells, buys)
            .search(&Query::default(), &params())
            .deals
            .len()
    };
    assert_eq!(count(20.0), 1);
    assert_eq!(count(19.0), 2);
}

#[test]
fn the_same_orders_from_another_source_are_another_haul() {
    let sells = vec![order(1, 1, 1, 10.0, 5), order(2, 1, 2, 10.0, 5)];
    let found = Setup::new(line(), sells, vec![order(3, 1, 4, 20.0, 5)])
        .search(&Query::default(), &params());
    assert_eq!(found.deals.len(), 2);
}

fn random_world(rng: &mut StdRng) -> (StaticData, Vec<i32>) {
    random_world_of(rng, 1)
}

fn random_world_of(rng: &mut StdRng, stations: i64) -> (StaticData, Vec<i32>) {
    let count = rng.gen_range(3..=9);
    let systems: Vec<(i32, f64, i32)> = (1..=count)
        .map(|id| (id, [0.9, 0.7, 0.5, 0.3][rng.gen_range(0..4)], 1 + id % 2))
        .collect();
    let mut gates: Vec<(i32, i32)> = (2..=count).map(|id| (rng.gen_range(1..id), id)).collect();
    for _ in 0..rng.gen_range(0..4) {
        gates.push((rng.gen_range(1..=count), rng.gen_range(1..=count)));
    }
    gates.retain(|(a, b)| a != b);
    // Whatever lasts over 90 days is an NPC's.
    let types = [1, 2, 3, 4, 5];
    let statics = crowded_traded_world(&systems, &gates, stations, &types, &types);
    (statics, (1..=count).collect())
}

fn random_orders(
    rng: &mut StdRng,
    systems: &[i32],
    first_id: i64,
    prices: (i32, i32),
) -> Vec<MarketOrder> {
    (0..rng.gen_range(5..40))
        .map(|index| {
            let system = systems[rng.gen_range(0..systems.len())];
            let price = f64::from(rng.gen_range(prices.0..prices.1)) + rng.gen_range(0.0..1.0);
            let mut order = order(
                first_id + index,
                rng.gen_range(1..=5),
                system,
                price,
                rng.gen_range(1..30),
            );
            order.range = match rng.gen_range(0..5) {
                0 => OrderRange::Station,
                1 => OrderRange::SolarSystem,
                2 => OrderRange::Jumps(1),
                3 => OrderRange::Jumps(2),
                _ => OrderRange::Region,
            };
            if rng.gen_bool(0.1) {
                order.location_id = FIRST_STRUCTURE_ID + i64::from(system);
            }
            if rng.gen_bool(0.2) {
                order.min_volume = rng.gen_range(2..10);
            }
            order
        })
        .collect()
}

/// Puts each order that is at a station at one of so many in its system.
fn spread(rng: &mut StdRng, orders: &mut [MarketOrder], stations: i64) {
    for order in orders {
        if order.location_id < FIRST_STRUCTURE_ID {
            order.location_id += 1000 * rng.gen_range(0..stations);
        }
    }
}

/// Every deal there is, found the slow way: every place against every other, with nothing shared
/// with the search but the fill. Merged the slow way too, over the whole list at once.
fn every_deal(setup: &Setup, query: &Query, params: &Params) -> Vec<Deal> {
    let graph = &setup.graph;
    let mut deals: Vec<Deal> = Vec::new();
    let passes = |number: usize, security: SecurityFilter| security.matches(graph.security(number));
    let all = |orders: &crate::market::snapshot::ByType| -> Vec<MarketOrder> {
        orders.values().flatten().copied().collect()
    };
    let (sells, buys) = (all(&setup.snapshot.sells), all(&setup.snapshot.buys));
    let mut places: BTreeSet<(i32, i64)> = sells
        .iter()
        .chain(&buys)
        .map(|order| (order.system_id, order.location_id))
        .collect();
    // Every station, whether or not it has orders. None stands for another, as they do in a search.
    for system in setup.statics.systems() {
        places.extend(system.stations.iter().map(|&station| (system.id, station)));
    }
    for &(from_system, from) in &places {
        let a = graph.number(from_system).unwrap();
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        let distances = graph.distances(&[a], query.route_security, limit);
        for &(to_system, to) in &places {
            let b = graph.number(to_system).unwrap();
            let allowed = passes(a, query.from_security) && passes(b, query.to_security);
            if from == to || !allowed || distances[b] == UNREACHABLE {
                continue;
            }
            let candidates: Vec<Candidate> = (1..=9)
                .map(|type_id| {
                    let mut asks: Vec<&MarketOrder> = sells
                        .iter()
                        .filter(|o| o.type_id == type_id && o.location_id == from)
                        .collect();
                    asks.sort_by(|a, b| a.price.total_cmp(&b.price));
                    let mut bids: Vec<&MarketOrder> = buys
                        .iter()
                        .filter(|o| o.type_id == type_id && Reach::fills_at(o, to))
                        .filter(|o| params.sells_to(o))
                        .filter(|o| {
                            let mut reached = false;
                            setup
                                .reach
                                .for_each_system(o, |number| reached |= number == b);
                            reached
                        })
                        .collect();
                    bids.sort_by(|a, b| b.price.total_cmp(&a.price));
                    Candidate {
                        type_id,
                        volume: 1.0,
                        asks: asks
                            .iter()
                            .map(|o| Ask::paid(o.price, o.volume_remain as u64))
                            .collect(),
                        bids: bids
                            .iter()
                            .map(|o| Bid {
                                order_id: o.order_id,
                                price: o.price,
                                units: o.volume_remain as u64,
                                min_units: o.min_volume as u64,
                            })
                            .collect(),
                    }
                })
                .collect();
            let tax = setup.tax(params.tax, to);
            // The minimums are met as the search meets them, filled again under a higher least
            // return of each unit where the return falls short (ADR 0035).
            let at = |least: f64| {
                let filled = fill(&candidates, &params.limits, tax, least)?;
                let mut lines: Vec<Line> = filled
                    .shares
                    .iter()
                    .zip(1..)
                    .filter(|(share, _)| share.units > 0)
                    .map(|(share, type_id)| Line {
                        type_id,
                        units: share.units,
                        cost: share.cost,
                        sale: share.sale,
                        profit: share.sale * (1.0 - tax) - share.cost,
                        volume: 0.0,
                        highest_ask: 0.0,
                        lowest_bid: 0.0,
                        bids: share.bids.clone(),
                        flags: Flags::default(),
                    })
                    .collect();
                // Added up in the order of the search, so that hauls that score the same are in the same
                // order.
                lines.sort_by(|a, b| b.profit.total_cmp(&a.profit));
                let total = |of: fn(&Line) -> f64| lines.iter().map(of).sum::<f64>();
                let (cost, sale) = (total(|line| line.cost), total(|line| line.sale));
                // The extra cost of the haul's own jumps is taken from the profit and added to the cost
                // that the return is of (ADR 0034).
                let extra = params.extra.fixed + params.extra.per_jump * f64::from(distances[b]);
                let profit = total(|line| line.profit) - extra;
                Some(Deal {
                    from: Spot {
                        system: from_system,
                        location: from,
                    },
                    to: Spot {
                        system: to_system,
                        location: to,
                    },
                    jumps: distances[b],
                    cost,
                    sale,
                    profit,
                    extra: params.extra,
                    min_item_roi: least,
                    volume: filled.shares.iter().map(|share| share.units as f64).sum(),
                    lines,
                    lots: Vec::new(),
                    assets: None,
                    as_of: None,
                    own_tax: (tax != params.tax).then_some(OwnTax {
                        rate: tax,
                        usual: params.tax,
                        end: 0,
                    }),
                    flags: Flags::default(),
                    others: Vec::new(),
                })
            };
            deals.extend(retried(params, at));
        }
    }
    merged(deals, params)
}

/// The rows of a list of deals, with every other place of each.
fn merged(mut deals: Vec<Deal>, params: &Params) -> Vec<Deal> {
    deals.sort_by(|a, b| {
        let score = |deal: &Deal| deal.key(params.sort);
        score(b)
            .total_cmp(&score(a))
            .then((a.from, a.to).cmp(&(b.from, b.to)))
    });
    let mut rows: Vec<Deal> = Vec::new();
    for deal in deals {
        let same = rows.iter_mut().find(|row| {
            let mut common = 0.0;
            for line in &deal.lines {
                let same = |sold: &&Sold| {
                    row.lines.iter().any(|other| {
                        other.type_id == line.type_id
                            && other.bids.iter().any(|bid| bid.price == sold.price)
                    })
                };
                // Divided last, so that 20 of 25 units are exactly 80%.
                let units: u64 = line.bids.iter().filter(same).map(|sold| sold.units).sum();
                common += line.profit * units as f64 / line.units as f64;
            }
            // Of the cargo's profit, before the extra cost.
            let gross: f64 = deal.lines.iter().map(|line| line.profit).sum();
            row.from == deal.from && common / gross >= 0.8
        });
        match same {
            Some(row) => row.others.push(Other {
                to: deal.to,
                jumps: deal.jumps,
                profit: deal.profit,
                own_tax: deal.own_tax,
            }),
            None => rows.push(deal),
        }
    }
    rows
}

/// A book with one high bid, two steady ones, and an ordinary sell order.
fn overbid() -> Setup {
    let sells = vec![order(1, 1, 1, 10.0, 50)];
    let buys = vec![
        order(2, 1, 2, 50.0, 5),
        order(3, 1, 2, 20.0, 5),
        order(4, 1, 2, 19.0, 5),
    ];
    Setup::new(line(), sells, buys)
}

fn with_bids(bids: BidFilter) -> Params {
    Params { bids, ..params() }
}

/// The default parameters with NPC buy orders let in or left out.
fn params_npc(include_npc: bool) -> Params {
    Params {
        include_npc,
        ..params()
    }
}

fn orders_of(found: &Found) -> Vec<i64> {
    let lines = found.deals.iter().flat_map(|deal| &deal.lines);
    lines
        .flat_map(|line| line.bids.iter().map(|sold| sold.order_id))
        .collect()
}

#[test]
fn an_overbid_is_left_out_of_the_prices_and_the_item_kept() {
    let search = |bids| orders_of(&overbid().search(&Query::default(), &with_bids(bids)));
    assert_eq!(search(BidFilter::default()), [2, 3, 4]);
    assert_eq!(
        search(BidFilter {
            skip: 1,
            ..BidFilter::default()
        }),
        [3, 4]
    );
    assert_eq!(
        search(BidFilter {
            min_bids: 2,
            ..BidFilter::default()
        }),
        [3, 4]
    );
    assert_eq!(
        search(BidFilter {
            min_bids: 3,
            ..BidFilter::default()
        }),
        [0; 0]
    );
}

#[test]
fn a_bid_that_cannot_be_used_is_not_the_one_skipped() {
    // The best bid takes no fewer than 40, and the hold takes 10. Skipping it alone would leave
    // the best bid that can be used in the prices.
    let mut setup_buys = vec![
        order(2, 1, 2, 50.0, 60),
        order(3, 1, 2, 40.0, 20),
        order(4, 1, 2, 30.0, 20),
    ];
    setup_buys[0].min_volume = 40;
    let setup = Setup::new(line(), vec![order(1, 1, 1, 10.0, 50)], setup_buys);
    let mut params = with_bids(BidFilter {
        skip: 1,
        ..BidFilter::default()
    });
    params.limits.cargo = 10.0;
    assert_eq!(orders_of(&setup.search(&Query::default(), &params)), [4]);
}

#[test]
fn a_bid_left_with_too_few_units_is_not_the_one_skipped() {
    // An NPC takes 7 of the 10 units, which leaves 3 for a bid that takes no fewer than 5.
    let mut buys = vec![
        order(2, 1, 2, 60.0, 7),
        order(3, 1, 2, 50.0, 20),
        order(4, 1, 2, 40.0, 20),
        order(5, 1, 2, 30.0, 20),
    ];
    buys[0].duration = 365;
    buys[1].min_volume = 5;
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        vec![order(1, 1, 1, 10.0, 50)],
        buys,
    );
    let mut params = with_bids(BidFilter {
        skip: 1,
        ..BidFilter::default()
    });
    params.include_npc = true;
    params.limits.cargo = 10.0;
    assert_eq!(orders_of(&setup.search(&Query::default(), &params)), [2, 5]);
}

#[test]
fn a_bid_the_fill_passed_over_does_not_stand_behind_the_others() {
    // The skipped bid would take all 10 units, so the sale never gets to the others. Without it, an
    // NPC takes 7, and the 3 left are too few for the next bid. The last then has only the NPC's
    // behind it.
    let mut buys = vec![
        order(2, 1, 2, 70.0, 100),
        order(3, 1, 2, 60.0, 7),
        order(4, 1, 2, 50.0, 20),
        order(5, 1, 2, 46.0, 20),
    ];
    buys[1].duration = 365;
    buys[2].min_volume = 5;
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        vec![order(1, 1, 1, 10.0, 50)],
        buys,
    );
    let mut params = with_bids(BidFilter {
        skip: 1,
        min_bids: 3,
        ..BidFilter::default()
    });
    params.include_npc = true;
    params.limits.cargo = 10.0;
    assert_eq!(orders_of(&setup.search(&Query::default(), &params)), [3]);
}

/// An order that lasts 365 days, which in `traded_line(&TYPES, &TYPES)` is an NPC's.
fn long(order: MarketOrder) -> MarketOrder {
    MarketOrder {
        duration: 365,
        ..order
    }
}

/// What a search finds with NPC buy orders left out (the default) and let in, with `filter`.
fn without_and_with_npcs(setup: &Setup, filter: BidFilter) -> (Found, Found) {
    let found = |include_npc| {
        let params = Params {
            include_npc,
            ..with_bids(filter)
        };
        setup.search(&Query::default(), &params)
    };
    (found(false), found(true))
}

#[test]
fn an_npc_bid_is_sold_to_only_with_the_flag() {
    let sells = vec![order(1, 1, 1, 10.0, 50)];
    let buys = vec![long(order(2, 1, 2, 50.0, 5)), order(3, 1, 2, 20.0, 5)];
    let setup = Setup::new(traded_line(&TYPES, &TYPES), sells, buys);
    let (default, with) = without_and_with_npcs(&setup, BidFilter::default());
    assert_eq!(orders_of(&default), [3]);
    assert_eq!(orders_of(&with), [2, 3]);
    // A re-check and the search for one item alone read the orders as the search does.
    let (from, to) = (default.deals[0].from, default.deals[0].to);
    let between = |include_npc| {
        let params = params_npc(include_npc);
        super::between(&setup.market(), &Query::default(), &params, from, to).map(|deal| deal.sale)
    };
    assert_eq!((between(false), between(true)), (Some(100.0), Some(350.0)));
    let query = Query::default();
    let ends = Ends::find(&query, &setup.graph, &setup.statics);
    let alone = |include_npc| {
        let params = params_npc(include_npc);
        super::alone(&setup.market(), &query, &ends, &params)[&1][0].sale
    };
    assert_eq!((alone(false), alone(true)), (100.0, 350.0));
}

#[test]
fn an_item_only_an_npc_buys_has_no_deal_without_the_flag() {
    let sells = vec![order(1, 1, 1, 10.0, 50)];
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        sells,
        vec![long(order(2, 1, 2, 50.0, 5))],
    );
    let (default, with) = without_and_with_npcs(&setup, BidFilter::default());
    assert_eq!((default.deals.len(), orders_of(&with)), (0, vec![2]));
}

#[test]
fn the_index_keeps_only_the_offers_a_usable_bid_can_pay_for() {
    // Item 1 is for sale at 10 in system 1 and at 30 in system 2. An NPC bids 50 and a player 20,
    // so without the flag only the first can be paid for.
    let sells = vec![order(1, 1, 1, 10.0, 5), order(3, 1, 2, 30.0, 5)];
    let buys = vec![long(order(2, 1, 4, 50.0, 5)), order(4, 1, 4, 20.0, 5)];
    let setup = Setup::new(traded_line(&TYPES, &TYPES), sells, buys);
    let query = Query::default();
    let ends = Ends::find(&query, &setup.graph, &setup.statics);
    let stations = |include_npc| -> Vec<i64> {
        let params = params_npc(include_npc);
        let index = Index::new(&setup.market(), &ends, &params);
        let mut stations: Vec<i64> = index.sources.iter().map(|it| it.station).collect();
        stations.sort_unstable();
        stations
    };
    assert_eq!(stations(false), [60_000_001]);
    assert_eq!(stations(true), [60_000_001, 60_000_002]);
}

#[test]
fn an_npc_bid_does_not_count_towards_min_bids_without_the_flag() {
    let buys = vec![
        order(3, 1, 2, 20.0, 5),
        long(order(5, 1, 2, 19.5, 5)),
        order(4, 1, 2, 19.0, 5),
    ];
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        vec![order(1, 1, 1, 10.0, 50)],
        buys,
    );
    let filter = BidFilter {
        min_bids: 3,
        ..BidFilter::default()
    };
    let (default, with) = without_and_with_npcs(&setup, filter);
    assert_eq!(default.deals.len(), 0, "two players are not three");
    assert_eq!(orders_of(&with), [3, 5, 4]);
}

#[test]
fn an_npc_bid_does_not_count_towards_min_volume_without_the_flag() {
    let buys = vec![order(3, 1, 2, 20.0, 5), long(order(5, 1, 2, 19.0, 100))];
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        vec![order(1, 1, 1, 10.0, 50)],
        buys,
    );
    let filter = BidFilter {
        min_volume: 50,
        ..BidFilter::default()
    };
    let (default, with) = without_and_with_npcs(&setup, filter);
    assert_eq!(default.deals.len(), 0);
    assert_eq!(orders_of(&with), [3, 5]);
}

#[test]
fn an_npc_bid_does_not_count_towards_max_spread_without_the_flag() {
    // Only an NPC buys, so nothing is left to measure a spread from without the flag.
    let sells = vec![order(1, 1, 1, 10.0, 5), order(3, 1, 4, 30.0, 5)];
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        sells,
        vec![long(order(2, 1, 4, 20.0, 5))],
    );
    let filter = BidFilter {
        max_spread: Some(0.0),
        ..BidFilter::default()
    };
    let (default, with) = without_and_with_npcs(&setup, filter);
    assert_eq!((default.deals.len(), orders_of(&with)), (0, vec![2]));
}

#[test]
fn an_npc_bid_does_not_count_towards_min_imbalance_without_the_flag() {
    // 5 units are bid by a player and 10 offered in the destination's region, which is -33%. An NPC's
    // 30 units make it +56%.
    let sells = vec![order(1, 1, 1, 10.0, 50), order(3, 1, 4, 25.0, 10)];
    let buys = vec![order(2, 1, 4, 20.0, 5), long(order(4, 1, 4, 19.0, 30))];
    let setup = Setup::new(traded_line(&TYPES, &TYPES), sells, buys);
    let filter = BidFilter {
        min_imbalance: Some(0.0),
        ..BidFilter::default()
    };
    let (default, with) = without_and_with_npcs(&setup, filter);
    assert_eq!(default.deals.len(), 0);
    assert_eq!(orders_of(&with), [2, 4]);
}

#[test]
fn an_npc_bid_is_not_a_second_buy_order_for_the_single_buy_order_flag_without_the_flag() {
    let buys = vec![long(order(2, 1, 2, 50.0, 5)), order(3, 1, 2, 20.0, 5)];
    let setup = Setup::new(
        traded_line(&TYPES, &TYPES),
        vec![order(1, 1, 1, 10.0, 50)],
        buys,
    );
    let found = |include_npc| {
        let params = Params {
            hide_flagged: true,
            include_npc,
            ..params()
        };
        orders_of(&setup.search(&Query::default(), &params))
    };
    // The player's is the only buy order of the region, which hiding flagged orders leaves out.
    assert_eq!(found(false), [0; 0]);
    assert_eq!(found(true), [2, 3]);
}

#[test]
fn an_npc_sell_order_is_bought_from_either_way() {
    let sells = vec![long(order(1, 1, 1, 10.0, 50))];
    let buys = vec![order(2, 1, 2, 20.0, 5)];
    let setup = Setup::new(traded_line(&TYPES, &TYPES), sells, buys);
    assert!(setup.snapshot.sells[&1][0].npc, "it is an NPC's");
    let (default, with) = without_and_with_npcs(&setup, BidFilter::default());
    for found in [default, with] {
        assert_eq!(found.deals.len(), 1);
        assert_eq!(found.deals[0].cost, 50.0);
    }
}

#[test]
fn a_long_lived_order_outside_its_owners_trades_counts_as_a_players() {
    // `line` trades nothing, so the order of 365 days is a player's: sold to by default, and the
    // bid that --skip-bids skips.
    let buys = vec![long(order(2, 1, 2, 50.0, 5)), order(3, 1, 2, 20.0, 5)];
    let setup = Setup::new(line(), vec![order(1, 1, 1, 10.0, 50)], buys);
    assert!(!setup.snapshot.buys[&1][0].npc);
    let (default, _) = without_and_with_npcs(&setup, BidFilter::default());
    assert_eq!(orders_of(&default), [2, 3]);
    let skip = BidFilter {
        skip: 1,
        ..BidFilter::default()
    };
    let (default, with) = without_and_with_npcs(&setup, skip);
    assert_eq!((orders_of(&default), orders_of(&with)), (vec![3], vec![3]));
    // The owner lists the type as supply only, which is not what a buy order is matched to.
    let supply_only = traded_line(&[1], &[]);
    let buys = vec![long(order(2, 1, 2, 50.0, 5)), order(3, 1, 2, 20.0, 5)];
    let setup = Setup::new(supply_only, vec![order(1, 1, 1, 10.0, 50)], buys);
    let (default, _) = without_and_with_npcs(&setup, BidFilter::default());
    assert_eq!(orders_of(&default), [2, 3]);
}

#[test]
fn a_bid_just_below_the_profitable_ones_stands_behind_them() {
    let buys = vec![order(2, 1, 2, 10.5, 5), order(3, 1, 2, 9.8, 5)];
    let setup = Setup::new(line(), vec![order(1, 1, 1, 10.0, 50)], buys);
    let filter = BidFilter {
        min_bids: 2,
        ..BidFilter::default()
    };
    let found = setup.search(&Query::default(), &with_bids(filter));
    assert_eq!(orders_of(&found), [2]);
}

#[test]
fn a_bid_that_does_not_reach_the_place_does_not_stand_behind_the_best() {
    let sells = vec![order(1, 1, 1, 10.0, 50)];
    let buys = vec![order(2, 1, 2, 20.0, 5), order(3, 1, 3, 20.0, 5)];
    let filter = BidFilter {
        min_bids: 2,
        ..BidFilter::default()
    };
    let setup = |buys| Setup::new(line(), sells.clone(), buys);
    assert_eq!(
        setup(buys.clone())
            .search(&Query::default(), &with_bids(filter))
            .deals,
        []
    );
    let ranged = MarketOrder {
        range: OrderRange::Region,
        ..buys[1]
    };
    let found = setup(vec![buys[0], ranged]).search(&Query::default(), &with_bids(filter));
    assert_eq!(orders_of(&found), [2, 3]);
}

#[test]
fn the_spread_is_taken_from_the_delivery_region() {
    // Region 1 sells at 10, and region 2, where it is delivered, at 30 against a bid of 20.
    let sells = vec![order(1, 1, 1, 10.0, 5), order(3, 1, 4, 30.0, 5)];
    let setup = Setup::new(line(), sells, vec![order(2, 1, 4, 20.0, 5)]);
    let deals = |percent| {
        let filter = BidFilter {
            max_spread: Some(percent),
            ..BidFilter::default()
        };
        setup
            .search(&Query::default(), &with_bids(filter))
            .deals
            .len()
    };
    assert_eq!((deals(50.0), deals(49.9)), (1, 0));
}

#[test]
fn cheap_single_sell_orders_are_bought_whatever_the_filter() {
    let mut setup = overbid();
    setup = Setup::new(line(), vec![order(1, 1, 1, 0.01, 1)], {
        setup.snapshot.buys.remove(&1).unwrap()
    });
    let filter = BidFilter {
        skip: 1,
        min_bids: 2,
        min_volume: 10,
        ..BidFilter::default()
    };
    assert_eq!(
        setup.search(&Query::default(), &with_bids(filter)).deals[0].cost,
        0.01
    );
}

fn random_filter(rng: &mut StdRng) -> BidFilter {
    let maybe = |rng: &mut StdRng, value: f64| rng.gen_bool(0.3).then_some(value);
    BidFilter {
        skip: rng.gen_range(0..3),
        min_bids: rng.gen_range(0..4),
        min_volume: rng.gen_range(0..3) * 15,
        max_spread: maybe(rng, 60.0),
        min_imbalance: maybe(rng, -40.0),
    }
}

#[test]
fn what_a_cargo_counts_on_does_not_depend_on_its_best_bids() {
    let mut rng = StdRng::seed_from_u64(11);
    let (mut lines, mut pruned) = (0, 0);
    for round in 0..600 {
        let (statics, systems) = random_world(&mut rng);
        let sells = random_orders(&mut rng, &systems, 1, (10, 40));
        let mut buys = random_orders(&mut rng, &systems, 1000, (20, 60));
        buys.iter_mut()
            .filter(|_| rng.gen_bool(0.1))
            .for_each(|order| order.duration = 365);
        let setup = Setup::new(statics, sells, buys);
        let filter = random_filter(&mut rng);
        let mut params = with_bids(filter);
        params.include_npc = round % 2 == 0;
        params.limits.cargo = rng.gen_range(5.0..80.0);
        params.sort = SortKey::ALL[round % SortKey::ALL.len()];
        let query = Query {
            from_security: ANY,
            to_security: ANY,
            route_security: ANY,
            structures: true,
            ..Query::default()
        };
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let found = search_in_chunks(&setup.market(), &query, &ends, &params, 1);
        // A chunk of everything prunes nothing.
        let all = search_in_chunks(&setup.market(), &query, &ends, &params, usize::MAX);
        let scores = |found: &Found| -> Vec<f64> {
            found
                .deals
                .iter()
                .map(|deal| deal.key(params.sort))
                .collect()
        };
        assert_eq!(scores(&found), scores(&all), "round {round}");
        pruned += usize::from(found.filled < found.pairs);

        for (deal, line) in found
            .deals
            .iter()
            .flat_map(|d| d.lines.iter().map(move |l| (d, l)))
        {
            lines += 1;
            let place = setup.graph.number(deal.to.system).unwrap();
            // The bids the cargo can be sold into, found again from the rules.
            let mut usable: Vec<&MarketOrder> = setup.snapshot.buys[&line.type_id]
                .iter()
                .filter(|order| setup.reach.reaches(order, place))
                .filter(|order| Reach::fills_at(order, deal.to.location))
                .filter(|order| params.sells_to(order))
                .filter(|order| order.min_volume.min(order.volume_remain) as u64 <= line.units)
                .collect();
            usable.sort_by(|a, b| b.price.total_cmp(&a.price));
            // Sold best first, a bid left with fewer units than its minimum cannot be used.
            let mut left = line.units;
            usable.retain(|order| {
                let count = left.min(order.volume_remain as u64);
                let can = count == 0 || count >= order.min_volume.min(order.volume_remain) as u64;
                left -= if can { count } else { 0 };
                can
            });
            let players: Vec<&&MarketOrder> = usable.iter().filter(|order| !order.npc).collect();
            let used = |id: i64| line.bids.iter().any(|sold| sold.order_id == id);
            for best in players.iter().take(filter.skip) {
                assert!(
                    !used(best.order_id),
                    "round {round}: {line:?} counts on {best:?}"
                );
            }
            let Some(top) = players.iter().find(|order| used(order.order_id)) else {
                continue;
            };
            let behind = usable.iter().filter(|order| {
                let better_player = !order.npc && order.price > top.price;
                order.price >= top.price * 0.9 && !better_player
            });
            let (count, volume) = behind.fold((0, 0), |sum, order| {
                (sum.0 + 1, sum.1 + i64::from(order.volume_remain))
            });
            assert!(
                count >= filter.min_bids,
                "round {round}: {count} stand behind {top:?}"
            );
            assert!(
                volume >= filter.min_volume as i64,
                "round {round}: {volume} units"
            );
            let region = setup.graph.region(place);
            let offered: Vec<&MarketOrder> =
                setup
                    .snapshot
                    .sells
                    .get(&line.type_id)
                    .map_or(Vec::new(), |sells| {
                        let here = |order: &&MarketOrder| {
                            setup
                                .graph
                                .region(setup.graph.number(order.system_id).unwrap())
                                == region
                        };
                        sells.iter().filter(here).collect()
                    });
            let ask = offered
                .iter()
                .map(|order| order.price)
                .min_by(f64::total_cmp);
            if let Some(most) = filter.max_spread {
                assert!(
                    (ask.unwrap() - top.price) / top.price * 100.0 <= most,
                    "round {round}"
                );
            }
        }
    }
    println!("{lines} lines checked, {pruned} of 600 rounds pruned pairs");
    assert!(
        lines > 300 && pruned > 50,
        "the cases are too easy: {lines} {pruned}"
    );
}

#[test]
fn the_pruned_search_finds_what_evaluating_every_pair_finds() {
    let mut rng = StdRng::seed_from_u64(7);
    let mut found_any = 0;
    let mut tested = Tested::default();
    for round in 0..600 {
        let stations = rng.gen_range(1..=4);
        let (statics, systems) = random_world_of(&mut rng, stations);
        let mut sells = random_orders(&mut rng, &systems, 1, (10, 60));
        let mut buys = random_orders(&mut rng, &systems, 1000, (5, 50));
        spread(&mut rng, &mut sells, stations);
        spread(&mut rng, &mut buys, stations);
        let setup = Setup::new(statics, sells, buys);
        let security =
            |rng: &mut StdRng| SecurityFilter::at_least([-10, 4, 5, 8][rng.gen_range(0..4)]);
        let query = Query {
            from: Place::Any.into(),
            to: Place::Any.into(),
            from_security: security(&mut rng),
            to_security: security(&mut rng),
            route_security: parse_floor(["any", "0.5"][rng.gen_range(0..2)]).unwrap(),
            max_jumps: [None, Some(1), Some(3)][rng.gen_range(0..3)],
            structures: true,
            contracts: false,
            contract_scan_count: 500,
            assets: false,
        };
        let maybe = |rng: &mut StdRng, high: f64| {
            if rng.gen_bool(0.5) {
                f64::INFINITY
            } else {
                rng.gen_range(50.0..high)
            }
        };
        let params = Params {
            limits: Limits {
                cargo: rng.gen_range(1.0..80.0),
                budget: maybe(&mut rng, 1500.0),
                collateral: maybe(&mut rng, 2500.0),
            },
            extra: random_extra(round),
            tax: 0.05,
            min_profit: [0.0, 30.0][rng.gen_range(0..2)],
            min_roi: [0.0, 0.3][rng.gen_range(0..2)],
            min_item_roi: random_least(round),
            sort: SortKey::ALL[round % SortKey::ALL.len()],
            depth: rng.gen_range(1..8),
            hide_flagged: false,
            bids: BidFilter::default(),
            include_npc: false,
            market: true,
            assets: false,
        };
        let expected = every_deal(&setup, &query, &params);
        found_any += usize::from(!expected.is_empty());
        compare(&setup, &query, &params, &expected, &mut tested, round);
        if params.min_item_roi > 0.0 {
            let without = Params {
                min_item_roi: 0.0,
                ..params
            };
            tested.held_back += usize::from(every_deal(&setup, &query, &without) != expected);
        }
    }
    println!("{found_any} of 600 rounds found deals, {tested:?}");
    assert!(found_any > 300, "the cases are too easy: {found_any}");
    assert!(
        tested.with_least > 500 && tested.held_back > 50,
        "{tested:?}"
    );
    assert!(tested.stood > 100 && tested.distinct > 100, "{tested:?}");
    assert!(tested.pruned[..3].iter().all(|&rounds| rounds > 100));
}

#[test]
fn a_pair_filled_by_itself_is_the_deal_the_search_found() {
    let mut rng = StdRng::seed_from_u64(23);
    let (mut deals, mut filtered) = (0, 0);
    for round in 0..300 {
        let (statics, systems) = random_world(&mut rng);
        let sells = random_orders(&mut rng, &systems, 1, (10, 40));
        let buys = random_orders(&mut rng, &systems, 1000, (20, 60));
        let setup = Setup::new(statics, sells, buys);
        let mut params = params();
        if round % 2 == 0 {
            params.bids = random_filter(&mut rng);
        }
        params.limits.cargo = rng.gen_range(5.0..80.0);
        params.tax = 0.05;
        params.extra = random_extra(round);
        let query = Query {
            from_security: ANY,
            to_security: ANY,
            route_security: ANY,
            structures: true,
            ..Query::default()
        };
        // The same pairs asked for with the search, from its own index, give the same deals,
        // those that the list does not hold too: the other places of a row, and a pair without
        // a market.
        let found = setup.search(&query, &params);
        let mut pairs: Vec<(Spot, Spot)> = Vec::new();
        for deal in &found.deals {
            pairs.push((deal.from, deal.to));
            pairs.extend(deal.others.iter().map(|other| (deal.from, other.to)));
            pairs.push((deal.to, deal.from));
        }
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let (again, answers) = search_with(&setup.market(), &query, &ends, &params, &pairs);
        assert_eq!(again, found, "round {round}");
        // And from one index of the pairs' own ends.
        let each = between_each(&setup.market(), &query, &params, &pairs);
        assert_eq!(each.len(), pairs.len());
        for (((from, to), answer), each) in pairs.iter().zip(answers).zip(each) {
            let alone = between(&setup.market(), &query, &params, *from, *to);
            assert_eq!(answer, alone, "round {round}");
            assert_eq!(each, alone, "round {round}");
        }
        for deal in found.deals {
            let alone = between(&setup.market(), &query, &params, deal.from, deal.to);
            let expected = Deal {
                others: Vec::new(),
                ..deal
            };
            assert_eq!(alone.as_ref(), Some(&expected), "round {round}");
            deals += 1;
            filtered += usize::from(params.bids.is_active());
        }
    }
    assert!(
        deals > 500 && filtered > 100,
        "too easy: {deals} {filtered}"
    );
}

#[test]
fn a_unit_below_the_least_return_is_not_carried_and_the_items_better_units_are() {
    // Worked by hand: a bid of 54,030,000 after a tax of 3.375% leaves 52,206,487.50. On an ask of
    // 52,000,000 that is 206,487.50 a unit, 0.397%; on one of 50,000,000 it is 2,206,487.50, 4.41%.
    let sells = vec![
        order(1, 1, 1, 50_000_000.0, 1),
        order(2, 1, 1, 52_000_000.0, 2),
        order(3, 2, 1, 52_000_000.0, 1),
    ];
    let buys = vec![
        order(4, 1, 4, 54_030_000.0, 3),
        order(5, 2, 4, 54_030_000.0, 1),
    ];
    let setup = Setup::new(line(), sells, buys);
    let lines = |least: f64| {
        let params = Params {
            tax: crate::deals::sales_tax(5),
            min_item_roi: least,
            ..params()
        };
        let found = setup.search(&Query::default(), &params);
        assert_eq!(found.deals.len(), 1, "{least}");
        let deal = found.deals[0].clone();
        let lines: Vec<(i32, u64)> = deal.lines.iter().map(|l| (l.type_id, l.units)).collect();
        (lines, deal.profit, deal.cost)
    };
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    // At 1%, only the unit bought at 50M goes, and the item of thin units alone is left out.
    let (kept, profit, cost) = lines(0.01);
    assert_eq!(kept, [(1, 1)]);
    assert!(close(profit, 2_206_487.5), "{profit}");
    assert_eq!(cost, 50_000_000.0);
    // At 0.3% every unit goes.
    let (kept, profit, cost) = lines(0.003);
    assert_eq!(kept, [(1, 3), (2, 1)]);
    assert!(close(profit, 2_206_487.5 + 3.0 * 206_487.5), "{profit}");
    assert_eq!(cost, 206_000_000.0);
    assert_eq!(lines(0.0), lines(0.003), "none is the search as it was");
    // Above every unit's return, there is no deal, and the pair is not even filled: its bound
    // counts no offer whose cheapest unit returns less (4.41% here).
    let pairs = |least: f64| {
        let params = Params {
            tax: crate::deals::sales_tax(5),
            min_item_roi: least,
            ..params()
        };
        let found = setup.search(&Query::default(), &params);
        (found.deals.len(), found.pairs)
    };
    assert_eq!(pairs(0.044), (1, 1));
    assert_eq!(pairs(0.045), (0, 0));
}

#[test]
fn a_pair_beyond_the_limits_or_without_a_market_has_no_deal() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let setup = Setup::new(line(), sells, vec![order(2, 1, 4, 20.0, 3)]);
    let spot = |system: i32| Spot {
        system,
        location: 60_000_000 + i64::from(system),
    };
    let find = |max_jumps, min_profit, from, to| {
        let query = Query {
            max_jumps,
            ..Query::default()
        };
        let params = Params {
            min_profit,
            ..params()
        };
        between(&setup.market(), &query, &params, spot(from), spot(to)).is_some()
    };
    assert!(find(Some(3), 30.0, 1, 4));
    assert!(!find(Some(2), 30.0, 1, 4), "too far");
    assert!(!find(None, 30.1, 1, 4), "too little");
    assert!(!find(None, 0.0, 2, 4), "nothing is sold there");
    assert!(!find(None, 0.0, 1, 3), "nothing is wanted there");
    assert!(!find(None, 0.0, 99, 4) && !find(None, 0.0, 1, 99));
}

#[test]
fn a_deal_is_as_old_as_the_oldest_orders_it_uses() {
    let sells = vec![order(1, 1, 1, 10.0, 5), order(2, 2, 1, 10.0, 5)];
    let buys = vec![order(3, 1, 4, 20.0, 5), order(4, 2, 4, 20.0, 5)];
    let mut setup = Setup::new(line(), sells, buys);
    let age = |setup: &Setup| setup.search(&Query::default(), &params()).deals[0].as_of;
    // Region 1 is from NOW - 1 and region 2 from NOW - 2.
    assert_eq!(age(&setup), Some(NOW - 2));
    let mut recheck = |region, side, type_id, at| {
        let key = (region, side, type_id);
        setup.snapshot.rechecked.insert(key, at);
        age(&setup)
    };
    assert_eq!(
        recheck(2, Side::Buy, 1, NOW),
        Some(NOW - 2),
        "item 2 is not"
    );
    assert_eq!(
        recheck(2, Side::Buy, 2, NOW),
        Some(NOW - 1),
        "nor is buying"
    );
    assert_eq!(recheck(1, Side::Sell, 1, NOW), Some(NOW - 1));
    assert_eq!(recheck(1, Side::Sell, 2, NOW), Some(NOW));
    assert_eq!(recheck(2, Side::Sell, 2, NOW - 9), Some(NOW), "not used");
    assert_eq!(recheck(2, Side::Buy, 9, NOW - 9), Some(NOW), "not carried");
}

#[test]
fn a_deal_is_as_old_as_the_sell_orders_a_filter_compares_with() {
    let sells = vec![order(1, 1, 1, 10.0, 5), order(3, 1, 4, 21.0, 5)];
    let mut setup = Setup::new(line(), sells, vec![order(2, 1, 4, 20.0, 5)]);
    let filter = BidFilter {
        max_spread: Some(10.0),
        ..BidFilter::default()
    };
    setup.snapshot.as_of.insert((2, Side::Sell), NOW - 50);
    let age = |params| setup.search(&Query::default(), &params).deals[0].as_of;
    assert_eq!(age(with_bids(filter)), Some(NOW - 50));
    assert_eq!(age(params()), Some(NOW - 2));
}

fn own_tax(station: i64, share: f64) -> StationTax {
    StationTax {
        station,
        share,
        end: NOW + 1,
    }
}

/// Two stations in each system of `line`, at 60,000,000 and at 60,001,000 plus its ID.
fn two_stations(sells: Vec<MarketOrder>, buys: Vec<MarketOrder>, taxes: &[StationTax]) -> Setup {
    let statics = crowded_world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.9, 1), (4, 0.9, 2)],
        &[(1, 2), (2, 3), (3, 4)],
        2,
    );
    Setup {
        taxes: taxes.to_vec(),
        ..Setup::new(statics, sells, buys)
    }
}

const FIRST: i64 = 60_000_002;
const SECOND: i64 = 60_001_002;

/// Item 1 from system 1, wanted in systems 2 and 3 by an order that is placed in system 3.
fn ranged(price: f64) -> (Vec<MarketOrder>, Vec<MarketOrder>) {
    let buy = MarketOrder {
        range: OrderRange::Jumps(1),
        ..order(2, 1, 3, price, 5)
    };
    (vec![order(1, 1, 1, 10.0, 5)], vec![buy])
}

fn taxed(tax: f64) -> Params {
    Params { tax, ..params() }
}

#[test]
fn a_margin_that_only_a_lower_tax_leaves_is_found() {
    for sort in SortKey::ALL {
        for place in [FIRST, SECOND] {
            let (sells, buys) = ranged(12.0);
            let setup = two_stations(sells, buys, &[own_tax(place, 0.5)]);
            let params = Params {
                sort,
                ..taxed(0.25)
            };
            let found = setup.search(&Query::default(), &params);
            assert_eq!(found.deals.len(), 1, "12 leaves 9 at 25% and 10.5 at 12.5%");
            let deal = &found.deals[0];
            assert_eq!((deal.to.location, deal.profit), (place, 2.5));
            assert_eq!((deal.others.len(), deal.lines[0].profit), (0, 2.5));
            let expected = OwnTax {
                rate: 0.125,
                usual: 0.25,
                end: NOW + 1,
            };
            assert_eq!(deal.own_tax, Some(expected));
        }
    }
}

#[test]
fn a_tax_of_its_own_ends_at_the_time_of_the_search() {
    let (sells, buys) = ranged(12.0);
    let mut setup = two_stations(sells, buys, &[]);
    let mut count = |end| {
        setup.taxes = vec![StationTax {
            end,
            ..own_tax(SECOND, 0.5)
        }];
        setup.search(&Query::default(), &taxed(0.25)).deals.len()
    };
    assert_eq!((count(NOW + 1), count(NOW), count(NOW - 1)), (1, 0, 0));
}

#[test]
fn a_station_with_its_own_tax_neither_stands_for_another_nor_is_stood_for() {
    for (own, other) in [(FIRST, SECOND), (SECOND, FIRST)] {
        let (sells, buys) = ranged(20.0);
        let setup = two_stations(sells, buys, &[own_tax(own, 0.5)]);
        let params = Params {
            sort: SortKey::Profit,
            ..taxed(0.25)
        };
        let found = setup.search(&Query::default(), &params);
        let deal = &found.deals[0];
        assert_eq!((deal.to.location, deal.profit), (own, 37.5));
        let same = deal.others.iter().find(|it| it.to.location == other);
        let same = same.expect("the other station of its system");
        assert_eq!((same.profit, same.own_tax), (25.0, None));
        let in_system = deal.others.iter().filter(|it| it.to.system == 2).count();
        assert_eq!(in_system, 1);
    }
}

#[test]
fn a_place_with_another_tax_is_merged_with_its_own_profit() {
    let (sells, buys) = ranged(20.0);
    let setup = two_stations(sells, buys, &[own_tax(60_001_003, 0.5)]);
    let first = |sort| {
        let params = Params {
            sort,
            ..taxed(0.25)
        };
        let mut found = setup.search(&Query::default(), &params);
        assert_eq!(found.deals.len(), 1, "one haul");
        found.deals.remove(0)
    };
    // 25 over 1 jump, against 37.5 over 2.
    let near = first(SortKey::ProfitPerJump);
    assert_eq!((near.to.system, near.profit, near.own_tax), (2, 25.0, None));
    let other = near.others.iter().find(|it| it.to.location == 60_001_003);
    let rate = |tax: Option<OwnTax>| tax.map(|tax| tax.rate);
    let other = other.unwrap();
    assert_eq!((other.profit, rate(other.own_tax)), (37.5, Some(0.125)));
    let far = first(SortKey::Profit);
    assert_eq!((far.to.location, far.profit), (60_001_003, 37.5));
    assert_eq!(rate(far.own_tax), Some(0.125));
    assert!(far.others.iter().all(|it| it.own_tax.is_none()));
}

#[test]
fn the_tax_is_that_of_the_place_delivered_to() {
    // The order is placed at a station with a tax of its own, and reaches the others.
    let (sells, buys) = ranged(20.0);
    let setup = two_stations(sells, buys, &[own_tax(60_000_003, 0.5)]);
    let found = setup.search(&Query::default(), &taxed(0.25));
    let deal = &found.deals[0];
    assert_eq!((deal.to.system, deal.profit, deal.own_tax), (2, 25.0, None));
    let at = |place| deal.others.iter().find(|it| it.to.location == place);
    assert_eq!(at(60_000_003).unwrap().profit, 37.5);
    assert_eq!(at(60_001_003).unwrap().profit, 25.0);
}

#[test]
fn the_tax_where_the_goods_are_bought_does_not_matter() {
    let (sells, buys) = ranged(20.0);
    let setup = two_stations(sells, buys, &[own_tax(60_000_001, 0.0)]);
    let found = setup.search(&Query::default(), &taxed(0.25));
    assert_eq!(
        (found.deals[0].profit, found.deals[0].own_tax),
        (25.0, None)
    );
}

#[test]
fn a_higher_tax_of_its_own_hides_no_other_place() {
    let (sells, buys) = ranged(12.0);
    let setup = two_stations(sells, buys, &[own_tax(FIRST, 9.0)]);
    let found = setup.search(&Query::default(), &taxed(0.1));
    assert_eq!(found.deals[0].to.location, SECOND);
    assert!((found.deals[0].profit - 4.0).abs() < 1e-9);
}

#[test]
fn the_minimums_are_met_with_the_tax_of_the_place() {
    let (sells, buys) = ranged(20.0);
    let setup = two_stations(sells, buys, &[own_tax(SECOND, 0.5)]);
    let deals = |min_profit, min_roi| {
        let params = Params {
            min_profit,
            min_roi,
            ..taxed(0.25)
        };
        let found = setup.search(&Query::default(), &params);
        let places: Vec<i64> = found.deals.iter().map(|it| it.to.location).collect();
        (places, found.deals.iter().all(|it| it.others.is_empty()))
    };
    // 37.5 of 50 there, and 25 of 50 at the others.
    assert_eq!(deals(37.5, 0.0), (vec![SECOND], true));
    assert_eq!(deals(37.6, 0.0), (vec![], true));
    assert_eq!(deals(0.0, 0.75), (vec![SECOND], true));
    assert_eq!(deals(0.0, 0.76), (vec![], true));
}

#[test]
fn a_bid_that_only_a_lower_tax_makes_profitable_is_filtered_by_it() {
    // At 25% a bid has to be above 13.33, and at 12.5% above 11.43.
    let sells = vec![order(1, 1, 1, 10.0, 50)];
    let own = |id, price| MarketOrder {
        location_id: SECOND,
        ..order(id, 1, 2, price, 5)
    };
    let buys = vec![own(2, 13.2), own(3, 13.0), own(4, 12.9)];
    let setup = two_stations(sells, buys, &[own_tax(SECOND, 0.5)]);
    let of = |bids| {
        let params = Params {
            bids,
            ..taxed(0.25)
        };
        orders_of(&setup.search(&Query::default(), &params))
    };
    let none = BidFilter::default();
    assert_eq!(of(none), [2, 3, 4]);
    assert_eq!(of(BidFilter { skip: 1, ..none }), [3, 4]);
    let near = |min_bids| BidFilter { min_bids, ..none };
    assert_eq!(of(near(3)), [2, 3, 4]);
    assert_eq!(of(near(4)), [0; 0]);
}

#[test]
fn a_bid_below_those_a_lower_tax_makes_profitable_stands_behind_them() {
    // At 12.5% a bid has to be above 11.43, and 10.5 is within 10% of 11.5.
    let sells = vec![order(1, 1, 1, 10.0, 50)];
    let own = |id, price| MarketOrder {
        location_id: SECOND,
        ..order(id, 1, 2, price, 5)
    };
    let buys = vec![own(2, 11.5), own(3, 10.5)];
    let setup = two_stations(sells, buys, &[own_tax(SECOND, 0.5)]);
    let params = Params {
        bids: BidFilter {
            min_bids: 2,
            ..BidFilter::default()
        },
        ..taxed(0.25)
    };
    let found = setup.search(&Query::default(), &params);
    assert_eq!(orders_of(&found), [2]);
}

#[test]
fn a_source_is_not_the_station_that_stands_for_its_system() {
    // Goods move within one system, between stations that have no orders of their own.
    let sells = vec![MarketOrder {
        location_id: FIRST,
        ..order(1, 1, 2, 10.0, 5)
    }];
    let (_, buys) = ranged(20.0);
    let setup = two_stations(sells.clone(), buys.clone(), &[own_tax(FIRST, 0.5)]);
    let deal = &setup.search(&Query::default(), &taxed(0.25)).deals[0];
    assert_eq!(
        (deal.to.location, deal.profit, deal.own_tax),
        (SECOND, 25.0, None)
    );
    let setup = two_stations(sells, buys, &[own_tax(SECOND, 0.5)]);
    let deal = &setup.search(&Query::default(), &taxed(0.25)).deals[0];
    assert_eq!((deal.to.location, deal.profit), (SECOND, 37.5));
    assert!(deal.others.iter().all(|it| it.to.system != 2));
}

#[test]
fn one_station_with_the_usual_tax_stands_for_those_like_it() {
    let (sells, buys) = ranged(20.0);
    let other_system = own_tax(60_000_003, 0.9);
    for taxes in [vec![], vec![other_system]] {
        let setup = two_stations(sells.clone(), buys.clone(), &taxes);
        let deal = &setup.search(&Query::default(), &taxed(0.25)).deals[0];
        assert_eq!(deal.to.location, FIRST);
        let others = deal.others.iter().map(|it| it.to.system);
        assert_eq!(others.filter(|&system| system == 2).count(), 0);
    }
}

#[test]
fn the_other_places_are_in_order_of_profit_per_jump_at_their_own_taxes() {
    let (sells, buys) = ranged(20.0);
    let taxes = [own_tax(SECOND, 1.2), own_tax(60_001_003, 0.5)];
    let setup = two_stations(sells, buys, &taxes);
    let deal = &setup.search(&Query::default(), &taxed(0.25)).deals[0];
    assert_eq!((deal.to.location, deal.profit), (FIRST, 25.0));
    // 20 over 1 jump, 37.5 over 2, and 25 over 2.
    let places: Vec<i64> = deal.others.iter().map(|it| it.to.location).collect();
    assert_eq!(places, [SECOND, 60_001_003, 60_000_003]);
}

#[test]
fn every_station_with_its_own_tax_stands_for_itself() {
    let (sells, buys) = ranged(20.0);
    let taxes = [own_tax(FIRST, 0.5), own_tax(SECOND, 0.25)];
    let setup = two_stations(sells, buys, &taxes);
    let deal = &setup.search(&Query::default(), &taxed(0.25)).deals[0];
    assert_eq!((deal.to.location, deal.profit), (SECOND, 43.75));
    let first = deal.others.iter().find(|it| it.to.location == FIRST);
    assert_eq!(first.unwrap().profit, 37.5);
}

/// A random world with four stations in each system, some with taxes of their own. Orders are at any
/// of them.
fn random_taxes(rng: &mut StdRng) -> Setup {
    let (statics, systems) = random_world_of(rng, 4);
    let station = |system: i32, number: i64| 60_000_000 + i64::from(system) + 1000 * number;
    let mut taxes: Vec<StationTax> = Vec::new();
    for &system in &systems {
        let mut usual: Vec<i64> = (0..4).map(|number| station(system, number)).collect();
        for _ in 0..[0, 1, 1, 2][rng.gen_range(0..4)] {
            let place = usual.remove(rng.gen_range(0..usual.len()));
            let share = [0.0, 0.25, 0.5, 0.5, 0.9, 1.5][rng.gen_range(0..6)];
            let mut own = own_tax(place, share);
            if rng.gen_bool(0.1) {
                own.end = NOW;
            }
            taxes.push(own);
        }
    }
    let mut sells = random_orders(rng, &systems, 1, (10, 60));
    let mut buys = random_orders(rng, &systems, 1000, (5, 60));
    spread(rng, &mut sells, 4);
    spread(rng, &mut buys, 4);
    for order in sells.iter_mut().chain(&mut buys) {
        if rng.gen_bool(0.1) {
            order.duration = 365;
        }
        if rng.gen_bool(0.1) {
            order.issued = NOW - 60;
        }
    }
    let averages = (1..=5).map(|type_id| (type_id, f64::from(rng.gen_range(8..20))));
    let averages = averages.collect();
    Setup {
        averages,
        taxes: taxes
            .into_iter()
            .filter(|it| NOW < it.end || rng.gen_bool(0.5))
            .collect(),
        ..Setup::new(statics, sells, buys)
    }
}

/// No extra cost in half the rounds, and otherwise a fixed one, one per jump, or both, of about
/// the size of the profits of a random world, so that some deals fall below the minimums and the
/// order of the others changes. Drawn from `round` alone, apart from the rounds' own draws, so
/// that the worlds and the other settings are those the tests had before the extra costs.
fn random_extra(round: usize) -> Extra {
    let rng = &mut StdRng::seed_from_u64(round as u64);
    let some = |rng: &mut StdRng, high: f64| match rng.gen_bool(0.5) {
        true => rng.gen_range(0.0..high),
        false => 0.0,
    };
    match rng.gen_bool(0.5) {
        true => Extra::default(),
        false => Extra {
            fixed: some(rng, 60.0),
            per_jump: some(rng, 30.0),
        },
    }
}

/// A least return of each unit carried (ADR 0035) in a third of the rounds, from a generator of its own
/// so that the rest of a round is as it was without one.
fn random_least(round: usize) -> f64 {
    let rng = &mut StdRng::seed_from_u64(round as u64 ^ 0x5eed);
    [0.0, 0.0, 0.0, 0.0, 0.1, 0.5][rng.gen_range(0..6)]
}

/// With taxes that make a difference to what is profitable, an extra cost of `random_extra`, and
/// a least return of each unit of `random_least`.
fn random_params(rng: &mut StdRng, round: usize) -> Params {
    let maybe = |rng: &mut StdRng, high: f64| match rng.gen_bool(0.5) {
        true => f64::INFINITY,
        false => rng.gen_range(50.0..high),
    };
    Params {
        limits: Limits {
            cargo: rng.gen_range(1.0..80.0),
            budget: maybe(rng, 1500.0),
            collateral: maybe(rng, 2500.0),
        },
        extra: random_extra(round),
        tax: [0.05, 0.2, 0.4][rng.gen_range(0..3)],
        min_profit: [0.0, 30.0][rng.gen_range(0..2)],
        min_roi: [0.0, 0.3][rng.gen_range(0..2)],
        min_item_roi: random_least(round),
        sort: SortKey::ALL[round % SortKey::ALL.len()],
        depth: rng.gen_range(1..8),
        hide_flagged: false,
        bids: BidFilter::default(),
        // A quarter of the rounds leave NPC buy orders out, the rest let them in.
        include_npc: !(round / SortKey::ALL.len()).is_multiple_of(4),
        market: true,
        assets: false,
    }
}

fn random_query(rng: &mut StdRng) -> Query {
    Query {
        from_security: ANY,
        to_security: ANY,
        route_security: ANY,
        max_jumps: [None, Some(1), Some(3)][rng.gen_range(0..3)],
        structures: true,
        ..Query::default()
    }
}

/// What the rows of a search and those of the slow way are compared by.
fn compared(deals: &[Deal], params: &Params) -> Vec<(i64, Option<u64>, f64)> {
    let rate = |deal: &Deal| deal.own_tax.map(|tax| tax.rate.to_bits());
    let rows = deals.iter().take(params.depth);
    rows.map(|deal| (deal.from.location, rate(deal), deal.key(params.sort)))
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// The places with taxes of their own among a row's other places, with the profit at each.
fn own_others(deal: &Deal) -> Vec<(i64, f64)> {
    let own = deal.others.iter().filter(|it| it.own_tax.is_some());
    let mut found: Vec<(i64, f64)> = own.map(|it| (it.to.location, it.profit)).collect();
    found.sort_by_key(|it| it.0);
    found
}

const SIZES: [usize; 4] = [1, 2, 7, CHUNK];

/// Whether a place has a buy order that can be filled nowhere else.
fn has_order_alone(setup: &Setup, params: &Params, place: i64) -> bool {
    let mut buys = setup.snapshot.buys.values().flatten();
    buys.any(|order| {
        (params.sells_to(order)) && order.location_id == place && order.range == OrderRange::Station
    })
}

/// Whether a station stands for its system since the first one has orders of its own: it has none
/// that only it can fill, and the first with the usual tax, other than the source, has some.
fn stands_for_the_first(setup: &Setup, params: &Params, from: i64, to: Spot) -> bool {
    let taxed = |place: i64| setup.tax(1.0, place) != 1.0;
    let stations = &setup.statics.system(to.system).unwrap().stations;
    let mut usual = stations.iter().filter(|&&it| it != from && !taxed(it));
    let first = usual.next().copied().unwrap_or(to.location);
    let station = to.location < FIRST_STRUCTURE_ID && !taxed(to.location);
    station && !has_order_alone(setup, params, to.location) && has_order_alone(setup, params, first)
}

/// What each place of a row is compared by: its system, its tax, and the profit. Places that are the
/// same by it have the same orders, so one of them is enough.
fn distinct(deal: &Deal) -> Vec<(i32, Option<u64>, f64)> {
    let rate = |tax: Option<OwnTax>| tax.map(|tax| tax.rate.to_bits());
    let row = (deal.to.system, rate(deal.own_tax), deal.profit);
    let others = deal.others.iter();
    let others = others.map(|it| (it.to.system, rate(it.own_tax), it.profit));
    std::iter::once(row).chain(others).collect()
}

/// How much a test of random cases tested.
#[derive(Debug, Default)]
struct Tested {
    rows: usize,
    /// Rows and other places at a station that stands for its system since the first one has orders
    /// of its own.
    stood: usize,
    /// Rows of which every place was compared.
    distinct: usize,
    own: usize,
    /// Rows with a loss at the usual tax.
    rescued: usize,
    others: usize,
    /// Rows found with a least return of each unit.
    with_least: usize,
    /// Rounds whose rows the least return of each unit changed, found the slow way.
    held_back: usize,
    /// Rows filled again under a higher least return of each unit to meet the minimum return.
    raised: usize,
    pruned: [usize; SIZES.len()],
}

/// Compares a search, in chunks of every size, with rows that were found in another way.
fn compare(
    setup: &Setup,
    query: &Query,
    params: &Params,
    expected: &[Deal],
    tested: &mut Tested,
    round: usize,
) {
    let ends = Ends::find(query, &setup.graph, &setup.statics);
    for (size, pruned) in SIZES.into_iter().zip(&mut tested.pruned) {
        let found = search_in_chunks(&setup.market(), query, &ends, params, size);
        let rows = compared(&found.deals, params);
        let slow = compared(expected, params);
        let context = || format!("round {round}, chunks of {size}: {rows:?}\n{slow:?}\n{params:?}");
        assert_eq!(rows.len(), slow.len(), "{}", context());
        for (row, slow) in rows.iter().zip(&slow) {
            assert_eq!((row.0, row.1), (slow.0, slow.1), "{}", context());
            assert!(close(row.2, slow.2), "{}", context());
        }
        *pruned += usize::from(found.filled < found.pairs);
        // Only a search that fills every pair knows every other place.
        for (row, slow) in found.deals.iter().zip(expected) {
            if found.filled == found.pairs && row.others.len() < MOST_OTHERS {
                let (places, all) = (distinct(row), distinct(slow));
                let within = |some: &[(i32, Option<u64>, f64)], others: &[_]| {
                    some.iter().all(|a: &(i32, Option<u64>, f64)| {
                        let same = |b: &&(i32, Option<u64>, f64)| {
                            (a.0, a.1) == (b.0, b.1) && close(a.2, b.2)
                        };
                        others.iter().find(same).is_some()
                    })
                };
                assert!(within(&all, &places), "{places:?} {all:?} {}", context());
                assert!(within(&places, &all), "{places:?} {all:?} {}", context());
                tested.distinct += 1;
                let (row, slow) = (own_others(row), own_others(slow));
                assert_eq!(row.len(), slow.len(), "{row:?} {slow:?} {}", context());
                for (a, b) in row.iter().zip(&slow) {
                    assert!(a.0 == b.0 && close(a.1, b.1), "{a:?} {b:?} {}", context());
                }
                tested.others += row.len();
            }
        }
        for deal in &found.deals {
            let tax = setup.tax(params.tax, deal.to.location);
            assert_eq!(deal.own_tax.is_some(), tax != params.tax);
            let extra = params.extra.fixed + params.extra.per_jump * f64::from(deal.jumps);
            assert!(close(
                deal.profit,
                deal.sale * (1.0 - tax) - deal.cost - extra
            ));
            let best = deal.others.iter().all(|other| {
                let score = match params.sort {
                    SortKey::Profit => other.profit,
                    SortKey::ProfitPerJump => per_jump(other.profit, other.jumps),
                    SortKey::Roi | SortKey::ProfitPerM3 => return true,
                };
                score <= deal.key(params.sort)
            });
            assert!(best, "{deal:?}");
            let spots = deal.others.iter().map(|it| it.to);
            tested.stood += spots
                .chain([deal.to])
                .filter(|&to| stands_for_the_first(setup, params, deal.from.location, to))
                .count();
            // Each market line's last unit, its dearest ask sold into its lowest bid, returns the
            // least return of a unit (ADR 0035), and so does every unit before it. A deal filled
            // again to meet the minimum return was under a higher one, and only then.
            for line in &deal.lines {
                let ask = line.highest_ask;
                let earns = (line.lowest_bid * (1.0 - tax) - ask) / ask;
                assert!(earns >= params.min_item_roi, "{line:?} {}", context());
                assert!(earns >= deal.min_item_roi - 1e-12, "{line:?} {}", context());
            }
            assert!(deal.min_item_roi >= params.min_item_roi, "{}", context());
            let raised = deal.min_item_roi > params.min_item_roi;
            assert!(!raised || params.min_roi > 0.0, "{}", context());
            tested.raised += usize::from(raised);
            tested.with_least += usize::from(params.min_item_roi > 0.0);
            tested.rows += 1;
            tested.own += usize::from(deal.own_tax.is_some());
            tested.rescued += usize::from(deal.sale * (1.0 - params.tax) < deal.cost);
        }
    }
}

#[test]
fn with_taxes_by_station_the_pruned_search_finds_what_evaluating_every_pair_finds() {
    let mut rng = StdRng::seed_from_u64(31);
    let mut tested = Tested::default();
    for round in 0..600 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let params = random_params(&mut rng, round);
        let expected = every_deal(&setup, &query, &params);
        compare(&setup, &query, &params, &expected, &mut tested, round);
    }
    println!("{tested:?}");
    assert!(tested.own > 1000 && tested.rescued > 200 && tested.others > 500);
    assert!(tested.with_least > 500, "{tested:?}");
    assert!(tested.stood > 300 && tested.distinct > 1000);
    assert!(tested.pruned[..3].iter().all(|&rounds| rounds > 100));
}

/// The rows there are with bid filters and the flag toggle, found by filling every pair of places
/// alone, in a world where every station has the tax that the delivery place has.
fn every_filtered_deal(setup: &Setup, query: &Query, params: &Params) -> Vec<Deal> {
    let market = Market {
        taxes: &[],
        ..setup.market()
    };
    let spots = |orders: &crate::market::snapshot::ByType| -> BTreeSet<Spot> {
        let spot = |order: &MarketOrder| Spot {
            system: order.system_id,
            location: order.location_id,
        };
        orders.values().flatten().map(spot).collect()
    };
    let mut places = spots(&setup.snapshot.buys);
    for system in setup.statics.systems() {
        places.extend(system.stations.iter().map(|&location| Spot {
            system: system.id,
            location,
        }));
    }
    let mut deals = Vec::new();
    for from in spots(&setup.snapshot.sells) {
        for &to in places.iter().filter(|&&to| to != from) {
            let tax = setup.tax(params.tax, to.location);
            let alone = Params { tax, ..*params };
            deals.extend(between(&market, query, &alone, from, to).map(|deal| Deal {
                own_tax: (tax != params.tax).then_some(OwnTax {
                    rate: tax,
                    usual: params.tax,
                    end: 0,
                }),
                ..deal
            }));
        }
    }
    merged(deals, params)
}

#[test]
fn with_taxes_by_station_filters_and_flags_act_as_if_the_tax_were_everywhere() {
    let mut rng = StdRng::seed_from_u64(37);
    let mut tested = Tested::default();
    for round in 0..400 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let params = Params {
            hide_flagged: rng.gen_bool(0.5),
            bids: match rng.gen_bool(0.7) {
                true => random_filter(&mut rng),
                false => BidFilter::default(),
            },
            ..random_params(&mut rng, round)
        };
        let expected = every_filtered_deal(&setup, &query, &params);
        compare(&setup, &query, &params, &expected, &mut tested, round);
    }
    println!("{tested:?}");
    assert!(tested.own > 500 && tested.rescued > 50 && tested.others > 50);
    assert!(tested.stood > 100 && tested.distinct > 500);
    assert!(tested.pruned[..3].iter().all(|&rounds| rounds > 30));
}

#[test]
fn with_taxes_by_station_a_pair_filled_by_itself_is_the_deal_the_search_found() {
    let mut rng = StdRng::seed_from_u64(41);
    let (mut own, mut usual, mut places, mut stood) = (0, 0, 0, 0);
    for round in 0..300 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let params = Params {
            hide_flagged: rng.gen_bool(0.3),
            bids: match rng.gen_bool(0.5) {
                true => random_filter(&mut rng),
                false => BidFilter::default(),
            },
            ..random_params(&mut rng, round)
        };
        let alone = |from, to| between(&setup.market(), &query, &params, from, to);
        for deal in setup.search(&query, &params).deals {
            let expected = Deal {
                others: Vec::new(),
                ..deal.clone()
            };
            assert_eq!(alone(deal.from, deal.to), Some(expected), "round {round}");
            let spots = deal.others.iter().map(|it| it.to);
            stood += spots
                .chain([deal.to])
                .filter(|&to| stands_for_the_first(&setup, &params, deal.from.location, to))
                .count();
            match deal.own_tax {
                Some(_) => own += 1,
                None => usual += 1,
            }
            for other in &deal.others {
                let found = alone(deal.from, other.to).expect("the other place");
                assert_eq!(found.profit, other.profit, "round {round}");
                assert_eq!(found.own_tax, other.own_tax, "round {round}");
                places += 1;
            }
        }
    }
    println!("{own} {usual} {places} {stood}");
    assert!(own > 100 && usual > 50 && places > 200 && stood > 50);
}

#[test]
fn a_tax_of_its_own_leaves_the_bounds_of_every_other_system_as_they_are() {
    let mut rng = StdRng::seed_from_u64(43);
    let (mut same, mut raised) = (0, 0);
    for round in 0..200 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let params = random_params(&mut rng, round);
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let bounds = |market: &Market| -> HashMap<(i64, u32), u64> {
            let index = Index::new(market, &ends, &params);
            let pairs = index.pairs(market, &query, &params).into_iter();
            pairs
                .map(|pair| {
                    let station = index.sources[pair.source as usize].station;
                    ((station, pair.system), pair.bound.to_bits())
                })
                .collect()
        };
        let market = setup.market();
        let (with, without) = (
            bounds(&market),
            bounds(&Market {
                taxes: &[],
                ..market
            }),
        );
        let keys: HashSet<_> = with.keys().chain(without.keys()).collect();
        for key in keys {
            let system = setup.graph.id(key.1 as usize);
            let system = setup.statics.system(system).unwrap();
            let lower = |&station: &i64| setup.tax(params.tax, station) < params.tax;
            if system.stations.iter().any(lower) {
                raised += usize::from(with.get(key) != without.get(key));
            } else {
                assert_eq!(with.get(key), without.get(key), "round {round}: {key:?}");
                same += 1;
            }
        }
    }
    println!("{same} bounds are the same and {raised} are not");
    assert!(same > 1000 && raised > 1000);
}

const THIRD: i64 = 60_002_002;
const FOURTH: i64 = 60_003_002;
const STRUCTURE: i64 = FIRST_STRUCTURE_ID + 2;

/// So many stations in each system of `line`. System 1 sells 100 units of item 1 at 10, and an order
/// placed in system 3 takes 100 at 12 in systems 2 and 3.
fn crowd(stations: i64, buys: Vec<MarketOrder>) -> Setup {
    let statics = crowded_world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.9, 1), (4, 0.9, 2)],
        &[(1, 2), (2, 3), (3, 4)],
        stations,
    );
    let reaching = MarketOrder {
        range: OrderRange::Jumps(1),
        ..order(100, 1, 3, 12.0, 100)
    };
    let sells = vec![order(1, 1, 1, 10.0, 100)];
    Setup::new(statics, sells, [vec![reaching], buys].concat())
}

impl Setup {
    /// Without the order that reaches systems 2 and 3.
    fn without_reaching(mut self) -> Self {
        let buys = self.snapshot.buys.get_mut(&1).unwrap();
        buys.retain(|order| order.order_id != 100);
        self
    }

    /// Item 1 is sold at one place in system 2 instead.
    fn sold_at(mut self, place: i64) -> Self {
        let sell = MarketOrder {
            location_id: place,
            ..order(1, 1, 2, 10.0, 100)
        };
        self.snapshot.sells.insert(1, vec![sell]);
        self
    }

    /// Item 2 is sold too, in a system, with these buy orders, highest first.
    fn with_item_2(mut self, system: i32, buys: &[MarketOrder]) -> Self {
        let buys = buys.iter().map(|&order| MarketOrder {
            type_id: 2,
            ..order
        });
        let sells = vec![order(50, 2, system, 10.0, 100)];
        self.snapshot.sells.insert(2, sells);
        self.snapshot.buys.insert(2, buys.collect());
        self
    }
}

/// An order for item 1 at a place in system 2, which can be filled nowhere else.
fn alone(id: i64, place: i64, price: f64, units: i32) -> MarketOrder {
    MarketOrder {
        location_id: place,
        ..order(id, 1, 2, price, units)
    }
}

/// An order that can be filled at every station of its system.
fn in_system(order: MarketOrder) -> MarketOrder {
    MarketOrder {
        range: OrderRange::SolarSystem,
        ..order
    }
}

fn new(order: MarketOrder) -> MarketOrder {
    MarketOrder {
        issued: NOW - 60,
        ..order
    }
}

/// An order far too low to be filled, so that another is not the only one of its region.
fn low() -> MarketOrder {
    order(99, 1, 3, 1.0, 1)
}

fn hiding() -> Params {
    Params {
        hide_flagged: true,
        ..params()
    }
}

fn to_second() -> Query {
    Query {
        to: Place::System(2).into(),
        structures: true,
        ..Query::default()
    }
}

/// The places in system 2 that are filled for the haul from system 1.
fn places(setup: &Setup, params: &Params) -> Vec<i64> {
    let (market, query) = (setup.market(), to_second());
    let ends = Ends::find(&query, &setup.graph, &setup.statics);
    let index = Index::new(&market, &ends, params);
    let mut pairs = index.pairs(&market, &query, params);
    pairs.retain(|pair| index.sources[pair.source as usize].number == 0);
    assert_eq!(pairs.len(), 1);
    let items = index.items(&market, params, &pairs[0], None, &[], None);
    let places = index.places(&market, params, &pairs[0], &items);
    places.into_iter().collect()
}

/// The profit at every place in system 2 that a search lists, in order of place.
fn profits(setup: &Setup, params: &Params) -> Vec<(i64, f64)> {
    let mut all: Vec<(i64, f64)> = Vec::new();
    for deal in setup.search(&to_second(), params).deals {
        all.push((deal.to.location, deal.profit));
        all.extend(deal.others.iter().map(|it| (it.to.location, it.profit)));
    }
    all.sort_by_key(|it| it.0);
    all
}

#[test]
fn the_station_without_orders_of_its_own_is_found_whichever_of_two_it_is() {
    for sort in SortKey::ALL {
        for (with, without) in [(FIRST, SECOND), (SECOND, FIRST)] {
            let setup = crowd(2, vec![alone(2, with, 20.0, 90)]);
            let params = Params { sort, ..params() };
            let found = setup.search(&to_second(), &params);
            assert_eq!(found.deals.len(), 1);
            let deal = &found.deals[0];
            assert_eq!((deal.to.location, deal.profit), (with, 920.0));
            let others = deal.others.iter().map(|it| (it.to.location, it.profit));
            assert_eq!(others.collect::<Vec<_>>(), [(without, 200.0)]);
        }
    }
}

#[test]
fn a_haul_to_a_station_without_orders_of_its_own_can_be_a_row() {
    // All 100 go into the order of one station, so the haul to the other shares nothing with it.
    for (with, without) in [(FIRST, SECOND), (SECOND, FIRST)] {
        let setup = crowd(2, vec![alone(2, with, 20.0, 100)]);
        let found = setup.search(&to_second(), &params());
        let rows = found.deals.iter();
        let rows: Vec<_> = rows.map(|it| (it.to.location, it.profit)).collect();
        assert_eq!(rows, [(with, 1000.0), (without, 200.0)]);
    }
}

#[test]
fn every_set_of_orders_among_many_stations_has_a_place() {
    // The station without orders of its own is each of the four in turn.
    let stations = [FIRST, SECOND, THIRD, FOURTH];
    for without in stations {
        let own = stations.into_iter().filter(|&place| place != without);
        let own: Vec<(i64, f64)> = own.zip([20.0, 18.0, 16.0]).collect();
        let buys = own.iter().zip(2..);
        let buys = buys.map(|(&(place, price), id)| alone(id, place, price, 90));
        let mut expected: Vec<(i64, f64)> = own
            .iter()
            .map(|&(place, price)| (place, 90.0 * (price - 10.0) + 20.0))
            .chain([(without, 200.0)])
            .collect();
        expected.sort_by_key(|it| it.0);
        assert_eq!(profits(&crowd(4, buys.collect()), &params()), expected);
    }
}

#[test]
fn the_first_of_the_stations_without_orders_of_their_own_stands_for_them() {
    let of = |buys| profits(&crowd(4, buys), &params());
    let (first, second) = (alone(2, FIRST, 20.0, 90), alone(3, SECOND, 18.0, 90));
    assert_eq!(of(vec![]), [(FIRST, 200.0)]);
    assert_eq!(of(vec![first]), [(FIRST, 920.0), (SECOND, 200.0)]);
    let three = [(FIRST, 920.0), (SECOND, 740.0), (THIRD, 200.0)];
    assert_eq!(of(vec![first, second]), three);
    assert_eq!(of(vec![second]), [(FIRST, 200.0), (SECOND, 740.0)]);
}

#[test]
fn no_station_stands_where_each_has_orders_of_its_own() {
    let buys = vec![alone(2, FIRST, 20.0, 90), alone(3, SECOND, 18.0, 90)];
    assert_eq!(places(&crowd(2, buys), &params()), [FIRST, SECOND]);
    let one = crowd(1, vec![alone(2, FIRST, 20.0, 90)]);
    assert_eq!(places(&one, &params()), [FIRST]);
}

#[test]
fn no_station_stands_where_there_is_nothing_to_stand_for() {
    let first = alone(2, FIRST, 20.0, 90);
    let of = |buys| places(&crowd(2, buys).without_reaching(), &params());
    assert_eq!(of(vec![first]), [FIRST]);
    let too_low = in_system(alone(3, FIRST, 10.0, 5));
    assert_eq!(of(vec![first, too_low]), [FIRST]);
    let reaching = in_system(alone(3, FIRST, 11.0, 5));
    assert_eq!(of(vec![first, reaching]), [FIRST, SECOND]);
}

#[test]
fn the_source_neither_stands_nor_keeps_another_station_from_it() {
    for (source, with, without) in [
        (FIRST, SECOND, THIRD),
        (SECOND, FIRST, THIRD),
        (THIRD, FIRST, SECOND),
    ] {
        let own = alone(2, with, 20.0, 90);
        let of = |setup: Setup| profits(&setup.sold_at(source), &params());
        let expected = [(with, 920.0), (without, 200.0)];
        assert_eq!(of(crowd(3, vec![own])), expected);
        // An order at the source that reaches the others is one to stand for.
        let here = alone(3, source, 11.0, 100);
        let setup = crowd(3, vec![own, in_system(here)]).without_reaching();
        assert_eq!(of(setup), [(with, 910.0), (without, 100.0)]);
        // One that does not is of no use to any of them.
        let setup = crowd(3, vec![own, here]).without_reaching();
        assert_eq!(of(setup), [(with, 900.0)]);
        assert_eq!(of(crowd(3, vec![own, here])), expected);
    }
    let two = crowd(2, vec![alone(2, SECOND, 20.0, 90)]).sold_at(FIRST);
    assert_eq!(profits(&two, &params()), [(SECOND, 920.0)]);
}

#[test]
fn a_station_with_its_own_tax_does_not_stand_for_one_with_the_usual_tax() {
    // It has an order of its own, one that reaches the others, or none.
    let first = alone(2, FIRST, 20.0, 90);
    let second = alone(3, SECOND, 11.5, 1);
    for buys in [
        vec![first, second],
        vec![first, in_system(second)],
        vec![first],
    ] {
        let mut setup = crowd(3, buys);
        setup.taxes = vec![own_tax(SECOND, 0.5)];
        let found = profits(&setup, &taxed(0.125));
        assert_eq!(found.len(), 3);
        assert_eq!(found[2], (THIRD, 1200.0 * 0.875 - 1000.0));
    }
    // It is the first of its system, or the last.
    for (own, with, without) in [(FIRST, SECOND, THIRD), (THIRD, FIRST, SECOND)] {
        let mut setup = crowd(3, vec![alone(2, with, 20.0, 90)]);
        setup.taxes = vec![own_tax(own, 0.5)];
        let found = profits(&setup, &taxed(0.125));
        assert_eq!(found.len(), 3);
        assert!(found.contains(&(without, 1200.0 * 0.875 - 1000.0)));
        assert!(found.contains(&(own, 1200.0 * 0.9375 - 1000.0)));
    }
    let mut setup = crowd(2, vec![first]);
    setup.taxes = vec![own_tax(SECOND, 0.5)];
    assert_eq!(places(&setup, &taxed(0.125)), [FIRST, SECOND]);
}

#[test]
fn what_only_a_lower_tax_makes_use_of_is_no_order_of_a_station_with_the_usual_tax() {
    // At 12.5% a bid has to be above 11.43, and at 6.25% above 10.67.
    let at = |tax, price, reaching, bids| {
        let mut setup = crowd(3, vec![alone(2, FIRST, price, 90)]);
        setup.taxes = vec![own_tax(THIRD, 0.5)];
        let buys = setup.snapshot.buys.get_mut(&1).unwrap();
        let order = buys.iter_mut().find(|it| it.order_id == 100);
        order.unwrap().price = reaching;
        buys.sort_by(|a, b| b.price.total_cmp(&a.price));
        let params = Params { bids, ..taxed(tax) };
        places(&setup, &params)
    };
    let of = |price, reaching, bids| at(0.125, price, reaching, bids);
    let none = BidFilter::default();
    assert_eq!(of(11.0, 12.0, none), [FIRST, THIRD], "the first stands");
    assert_eq!(of(11.6, 12.0, none), [FIRST, SECOND, THIRD]);
    // Within 10% of the lowest price that is of use, one can stand behind another bid.
    let filter = BidFilter {
        min_bids: 1,
        ..none
    };
    assert_eq!(of(11.0, 12.0, filter), [FIRST, SECOND, THIRD]);
    assert_eq!(of(10.2, 12.0, filter), [FIRST, THIRD], "below 10.29");
    // Nor is it an order to stand for.
    assert_eq!(of(20.0, 11.0, none), [FIRST, THIRD]);
    // At 50% one of 20 leaves what the goods cost, and no more.
    assert_eq!(at(0.5, 20.0, 24.0, none), [FIRST, THIRD]);
    assert_eq!(at(0.5, 20.1, 24.0, none), [FIRST, SECOND, THIRD]);
    assert_eq!(at(0.5, 24.0, 20.0, none), [FIRST, THIRD]);
}

#[test]
fn a_hidden_order_is_not_a_stations_own() {
    // The first station has no other, so it stands for the rest, and no place is added.
    let own = alone(2, FIRST, 20.0, 90);
    let both = [(FIRST, 920.0), (SECOND, 200.0)];
    let setup = crowd(2, vec![new(own), low()]);
    assert_eq!(profits(&setup, &params()), both);
    assert_eq!(profits(&setup, &hiding()), [(FIRST, 200.0)]);
    // The same for a price far above the average.
    let mut setup = crowd(2, vec![own, low()]);
    setup.averages = HashMap::from([(1, 5.0)]);
    assert_eq!(profits(&setup, &params()), both);
    assert_eq!(profits(&setup, &hiding()), [(FIRST, 200.0)]);
    setup.averages = HashMap::from([(1, 7.0)]);
    assert_eq!(profits(&setup, &hiding()), both, "20 is not above 3 x 7");
    // One that is left is its own.
    let setup = crowd(2, vec![new(own), alone(3, FIRST, 15.0, 90), low()]);
    let left = [(FIRST, 470.0), (SECOND, 200.0)];
    assert_eq!(profits(&setup, &hiding()), left);
}

#[test]
fn an_item_that_is_hidden_whole_gives_no_station_orders_of_its_own() {
    // Item 2 has a single buy order in the region, at the first station.
    let single = alone(2, FIRST, 20.0, 50);
    let setup = crowd(2, vec![low()]).with_item_2(1, &[single]);
    assert_eq!(
        profits(&setup, &params()),
        [(FIRST, 700.0), (SECOND, 200.0)]
    );
    assert_eq!(profits(&setup, &hiding()), [(FIRST, 200.0)]);
}

#[test]
fn a_hidden_order_is_not_one_to_stand_for() {
    let mut setup = crowd(2, vec![alone(2, FIRST, 20.0, 90), low()]);
    let buys = setup.snapshot.buys.get_mut(&1).unwrap();
    buys.iter_mut()
        .filter(|order| order.order_id == 100)
        .for_each(|order| order.issued = NOW - 60);
    assert_eq!(places(&setup, &params()), [FIRST, SECOND]);
    assert_eq!(places(&setup, &hiding()), [FIRST]);
}

#[test]
fn a_place_whose_own_orders_are_hidden_stands_if_the_first_does_not() {
    let hidden = new(alone(3, THIRD, 18.0, 90));
    let setup = crowd(3, vec![alone(2, FIRST, 20.0, 90), hidden]);
    let all = [(FIRST, 920.0), (SECOND, 200.0), (THIRD, 740.0)];
    assert_eq!(profits(&setup, &params()), all);
    let two = [(FIRST, 920.0), (THIRD, 200.0)];
    assert_eq!(profits(&setup, &hiding()), two);
}

#[test]
fn a_skipped_order_is_a_stations_own() {
    // Without the best bid, the first station has 12 and 11, and the others have 11.
    let params = with_bids(BidFilter {
        skip: 1,
        ..BidFilter::default()
    });
    let setup = |place| {
        let reaching = in_system(alone(2, place, 11.0, 100));
        crowd(3, vec![alone(3, FIRST, 20.0, 1), reaching])
    };
    let (first, second, third) = ((FIRST, 200.0), (SECOND, 100.0), (THIRD, 100.0));
    assert_eq!(profits(&setup(FIRST), &params), [first, second]);
    assert_eq!(profits(&setup(THIRD), &params), [first, third]);
}

#[test]
fn an_order_the_filter_leaves_out_is_a_stations_own_and_can_make_it_worse() {
    // Nothing is near the bid of 20 at the first station, so the prices are without it there. It
    // would still be sold into first, which leaves too few units for the bid of 12, which takes no
    // fewer than 10. The second station has no such bid, and sells all 10 at 12.
    let whole = MarketOrder {
        min_volume: 10,
        ..in_system(alone(3, FIRST, 12.0, 10))
    };
    let buys = vec![
        alone(2, FIRST, 20.0, 1),
        whole,
        in_system(alone(4, FIRST, 11.5, 10)),
        in_system(alone(5, FIRST, 11.0, 10)),
    ];
    let setup = crowd(2, buys).without_reaching();
    let mut params = with_bids(BidFilter {
        min_bids: 2,
        ..BidFilter::default()
    });
    params.limits.cargo = 10.0;
    assert_eq!(profits(&setup, &params), [(FIRST, 15.0), (SECOND, 20.0)]);
    let row = &setup.search(&to_second(), &params).deals[0];
    assert_eq!(row.to.location, SECOND, "the better of the two");
}

#[test]
fn an_order_below_the_profitable_ones_is_a_stations_own_if_there_is_a_filter() {
    // The bid of 11 for item 1 has only the first station's own 10 near it.
    let buys = vec![
        in_system(alone(2, FIRST, 11.0, 100)),
        alone(3, FIRST, 10.0, 90),
    ];
    let pair = [(12.0, 4), (11.9, 5)];
    let pair = pair.map(|(price, id)| in_system(alone(id, FIRST, price, 50)));
    let setup = crowd(2, buys).without_reaching().with_item_2(1, &pair);
    let filter = with_bids(BidFilter {
        min_bids: 2,
        ..BidFilter::default()
    });
    let item_2 = 50.0 * 2.0 + 50.0 * (11.9 - 10.0);
    let found = profits(&setup, &filter);
    assert_eq!(found.len(), 2);
    assert!(found[0].0 == FIRST && close(found[0].1, 100.0 + item_2));
    assert!(found[1].0 == SECOND && close(found[1].1, item_2));
    assert_eq!(places(&setup, &params()), [FIRST], "and not without one");
    // Item 1 alone has nothing that earns at the first station, so the order has no part in a fill.
    let low = vec![
        in_system(alone(2, FIRST, 10.0, 100)),
        alone(3, FIRST, 9.9, 90),
    ];
    let setup = crowd(2, low).without_reaching().with_item_2(1, &pair);
    assert_eq!(places(&setup, &filter), [FIRST]);
    // At 10 an order earns nothing, so it is not one to stand for.
    let low = vec![
        in_system(alone(2, FIRST, 10.0, 100)),
        alone(3, FIRST, 20.0, 90),
    ];
    let setup = crowd(2, low).without_reaching();
    assert_eq!(places(&setup, &filter), [FIRST]);
}

#[test]
fn an_order_for_any_item_of_the_pair_is_a_stations_own() {
    // The first station has one for item 1, the second for item 2, and the third for neither.
    let first = alone(2, FIRST, 20.0, 90);
    let item_2 = [
        alone(3, SECOND, 20.0, 90),
        in_system(alone(4, SECOND, 11.0, 100)),
    ];
    let setup = crowd(3, vec![first]).with_item_2(1, &item_2);
    let expected = [(FIRST, 1020.0), (SECOND, 1110.0), (THIRD, 300.0)];
    assert_eq!(profits(&setup, &params()), expected);
    // Two stations with one each leave none to stand. With both at one, the other does.
    for (a, b) in [(FIRST, SECOND), (SECOND, FIRST), (FIRST, FIRST)] {
        let item_2 = [alone(3, b, 20.0, 90)];
        let setup = crowd(2, vec![alone(2, a, 20.0, 90)]).with_item_2(1, &item_2);
        assert_eq!(places(&setup, &params()), [FIRST, SECOND]);
    }
}

#[test]
fn an_order_for_what_is_not_carried_is_not_a_stations_own() {
    // Item 2 is sold in system 4, so the order for it has no part in the hauls from system 1.
    let other = [alone(2, FIRST, 20.0, 50)];
    let setup = crowd(3, vec![]).with_item_2(4, &other);
    assert_eq!(places(&setup, &params()), [FIRST]);
    let setup = crowd(3, vec![]).with_item_2(1, &other);
    assert_eq!(places(&setup, &params()), [FIRST, SECOND]);
    // Nor has one that pays no more than the goods cost.
    let setup = crowd(3, vec![alone(2, FIRST, 10.0, 50)]);
    assert_eq!(places(&setup, &params()), [FIRST]);
    let setup = crowd(3, vec![alone(2, FIRST, 10.1, 50)]);
    assert_eq!(places(&setup, &params()), [FIRST, SECOND]);
}

#[test]
fn an_order_with_any_other_range_is_not_a_stations_own() {
    for range in [
        OrderRange::SolarSystem,
        OrderRange::Jumps(0),
        OrderRange::Jumps(5),
        OrderRange::Region,
    ] {
        let ranged = |id, place| MarketOrder {
            range,
            ..alone(id, place, 14.0, 10)
        };
        let setup = crowd(3, vec![ranged(2, FIRST)]);
        assert_eq!(profits(&setup, &params()), [(FIRST, 220.0)]);
        // The place of such an order is filled, and stands for those without any.
        let setup = crowd(3, vec![alone(2, FIRST, 20.0, 90), ranged(3, THIRD)]);
        let expected = [(FIRST, 940.0), (THIRD, 220.0)];
        assert_eq!(profits(&setup, &params()), expected);
    }
}

#[test]
fn a_structure_does_not_stand_for_a_station() {
    let of = |setup: Setup| profits(&setup, &params());
    let own = alone(2, STRUCTURE, 20.0, 90);
    let there = (STRUCTURE, 900.0);
    // It is the only place with orders.
    let only = |order| of(crowd(2, vec![order]).without_reaching());
    assert_eq!(only(own), [there]);
    assert_eq!(only(in_system(own)), [(FIRST, 900.0), there]);
    assert_eq!(of(crowd(2, vec![own])), [(FIRST, 200.0), there]);
    // It is beside a first station with orders of its own.
    let first = alone(3, FIRST, 30.0, 90);
    let expected = [(FIRST, 1820.0), (SECOND, 200.0), there];
    assert_eq!(of(crowd(3, vec![own, first])), expected);
    let expected = [(FIRST, 1900.0), (SECOND, 920.0), there];
    assert_eq!(of(crowd(3, vec![in_system(own), first])), expected);
    let without = crowd(3, vec![in_system(own), first]).without_reaching();
    assert_eq!(of(without), [(FIRST, 1900.0), (SECOND, 900.0), there]);
    let without = crowd(3, vec![own, first]).without_reaching();
    assert_eq!(of(without), [(FIRST, 1800.0), there]);
}

#[test]
fn a_re_check_finds_the_haul_to_a_station_that_stood_for_others() {
    let first = alone(2, FIRST, 20.0, 100);
    let mut setup = crowd(3, vec![first]);
    let row = setup.search(&to_second(), &params()).deals.remove(1);
    assert_eq!((row.to.location, row.profit), (SECOND, 200.0));
    let reaching = setup.snapshot.buys[&1][1];
    assert_eq!(reaching.order_id, 100);
    let mut again = |buys: Vec<MarketOrder>, params: &Params| {
        setup.snapshot.buys.insert(1, buys);
        let found = between(&setup.market(), &to_second(), params, row.from, row.to);
        found.map(|deal| {
            assert_eq!((deal.from, deal.to), (row.from, row.to));
            deal.profit
        })
    };
    let all = params();
    assert_eq!(again(vec![first, reaching], &all), Some(200.0));
    // The first station has no orders any more, so a search would name that one.
    assert_eq!(again(vec![reaching], &all), Some(200.0));
    // The station has got one of its own.
    let own = alone(3, SECOND, 15.0, 40);
    assert_eq!(again(vec![first, own, reaching], &all), Some(320.0));
    // The third is filled for an order that reaches the others, so it would stand for this one.
    let there = in_system(alone(4, THIRD, 13.0, 50));
    assert_eq!(again(vec![first, there, reaching], &all), Some(250.0));
    // What it was sold into is gone.
    assert_eq!(again(vec![first], &all), None);
    // The first station's order is hidden, so a search would name that one.
    let hidden = vec![new(first), reaching, low()];
    assert_eq!(again(hidden, &hiding()), Some(200.0));
}

/// The orders that decide what is carried from a station to a place, and the tax there. Found again
/// from the rules: those that can be filled there, less what is hidden and what is too low, for the
/// items that something there pays enough for.
fn book_of(setup: &Setup, params: &Params, from: i64, to: Spot) -> (Vec<i64>, u64) {
    let tax = setup.tax(params.tax, to.location);
    let number = |system: i32| setup.graph.number(system).unwrap();
    let region = |system: i32| setup.graph.region(number(system));
    let mut book = Vec::new();
    for (type_id, buys) in &setup.snapshot.buys {
        let sells = setup.snapshot.sells.get(type_id).into_iter().flatten();
        let asks = sells.filter(|order| order.location_id == from);
        let Some(ask) = asks.map(|order| order.price).min_by(f64::total_cmp) else {
            continue;
        };
        let least = match params.bids == BidFilter::default() {
            true => ask / (1.0 - tax),
            false => ask / (1.0 - tax) * 0.9,
        };
        // NPC buy orders are not there for the search unless asked for.
        let buys = || buys.iter().filter(|it| params.sells_to(it));
        let in_region = buys().filter(|it| region(it.system_id) == region(to.system));
        let lone = in_region.count() == 1;
        let average = setup.averages.get(type_id).copied();
        let mut orders: Vec<&MarketOrder> = Vec::new();
        for order in buys().filter(|order| order.price > least) {
            let far = average.is_some_and(|average| order.price > 3.0 * average);
            let structure = from.max(order.location_id) >= FIRST_STRUCTURE_ID;
            let flagged = lone || far || structure || NOW - order.issued < 3600;
            let filled = match (order.location_id == to.location, order.range) {
                (true, _) => true,
                (_, OrderRange::Station) => false,
                _ => to.location < FIRST_STRUCTURE_ID,
            };
            let reached = setup.reach.reaches(order, number(to.system));
            if filled && reached && !(params.hide_flagged && flagged) {
                orders.push(order);
            }
        }
        let pays = |order: &&MarketOrder| order.price > ask / (1.0 - tax);
        if orders.iter().any(pays) {
            book.extend(orders.iter().map(|order| order.order_id));
        }
    }
    book.sort_unstable();
    (book, tax.to_bits())
}

#[test]
fn every_distinct_set_of_orders_has_a_place_and_no_other_place_is_added() {
    let mut rng = StdRng::seed_from_u64(47);
    let (mut pairs, mut filled, mut added) = (0, 0, 0);
    for round in 0..1000 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let params = Params {
            hide_flagged: rng.gen_bool(0.4),
            bids: match rng.gen_bool(0.4) {
                true => random_filter(&mut rng),
                false => BidFilter::default(),
            },
            ..random_params(&mut rng, round)
        };
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let market = setup.market();
        let index = Index::new(&market, &ends, &params);
        for pair in index.pairs(&market, &query, &params) {
            let items = index.items(&market, &params, &pair, None, &[], None);
            let found = index.places(&market, &params, &pair, &items);
            let from = index.sources[pair.source as usize].station;
            let system = setup.graph.id(pair.system as usize);
            let book = |&location: &i64| book_of(&setup, &params, from, Spot { system, location });
            let stations = &setup.statics.system(system).unwrap().stations;
            let all: BTreeSet<i64> = stations
                .iter()
                .copied()
                .chain([FIRST_STRUCTURE_ID + i64::from(system)])
                .filter(|&place| place != from)
                .collect();
            let context = || format!("round {round}, from {from}: {found:?} of {all:?}");
            assert!(found.is_subset(&all), "{}", context());
            let books: HashSet<_> = found.iter().map(book).collect();
            for place in &all {
                let book = book(place);
                let empty = book.0.is_empty();
                assert!(empty || books.contains(&book), "{place}, {}", context());
            }
            // The first station with the usual tax, and each place with an order or a tax of its own,
            // are filled whether or not another has the same orders.
            let taxed = |place: &&i64| setup.tax(1.0, **place) != 1.0;
            let stations = stations.iter().filter(|&&it| it != from);
            let usual = stations.clone().find(|place| !taxed(place)).copied();
            let mut always: BTreeSet<i64> = items
                .iter()
                .flat_map(|item| &item.buys)
                .filter(|order| order.system_id == system && order.location_id != from)
                .map(|order| order.location_id)
                .collect();
            always.extend(stations.filter(taxed).copied().chain(usual));
            assert!(always.is_subset(&found), "{}", context());
            let stations = always.iter().filter(|&&place| place < FIRST_STRUCTURE_ID);
            let books: HashSet<_> = stations.map(book).collect();
            let more: Vec<_> = found.difference(&always).map(book).collect();
            assert!(more.len() <= 1, "{}", context());
            for book in &more {
                assert!(!book.0.is_empty(), "{}", context());
                assert!(!books.contains(book), "{}", context());
            }
            pairs += 1;
            filled += found.len();
            added += more.len();
        }
    }
    println!("{pairs} pairs, {filled} places, {added} of them added");
    assert!(pairs > 10_000 && added > 100);
}

/// The orders of one type alone.
fn only(snapshot: &Snapshot, type_id: i32) -> Snapshot {
    let mut single = snapshot.clone();
    single.sells.retain(|&id, _| id == type_id);
    single.buys.retain(|&id, _| id == type_id);
    single
}

#[test]
fn each_item_alone_has_the_deals_a_search_of_it_alone_finds() {
    let mut rng = StdRng::seed_from_u64(53);
    let (mut types, mut count, mut several, mut none, mut merged) = (0, 0, 0, 0, 0);
    for round in 0..300 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let params = Params {
            hide_flagged: rng.gen_bool(0.3),
            bids: match rng.gen_bool(0.4) {
                true => random_filter(&mut rng),
                false => BidFilter::default(),
            },
            ..random_params(&mut rng, round)
        };
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let found = super::alone(&setup.market(), &query, &ends, &params);
        let kinds: BTreeSet<i32> = setup.snapshot.sells.keys().copied().collect();
        for type_id in kinds {
            let single = only(&setup.snapshot, type_id);
            let market = Market {
                snapshot: &single,
                ..setup.market()
            };
            // Pair by pair, as each item is filled alone. Other places depend on how many pairs
            // are filled, so in chunks they are compared apart.
            let expected = search_in_chunks(&market, &query, &ends, &params, 1).deals;
            let context = || format!("round {round}, type {type_id}");
            let deals = found.get(&type_id).cloned().unwrap_or_default();
            assert_eq!(deals, expected, "{}", context());
            let rows = |deals: Vec<Deal>| -> Vec<Deal> {
                let without = |deal| Deal {
                    others: Vec::new(),
                    ..deal
                };
                deals.into_iter().map(without).collect()
            };
            let chunked = search(&market, &query, &ends, &params).deals;
            assert_eq!(rows(deals), rows(chunked), "{}", context());
            types += 1;
            count += expected.len();
            several += usize::from(expected.len() > 1);
            none += usize::from(expected.is_empty());
            merged += expected
                .iter()
                .filter(|deal| !deal.others.is_empty())
                .count();
            for deal in &expected {
                assert!(deal.lines.iter().all(|line| line.type_id == type_id));
            }
        }
        assert!(found.values().all(|deals| !deals.is_empty()));
    }
    println!(
        "{types} types, {count} deals, {several} with several, {none} with none, {merged} merged"
    );
    assert!(types > 1000 && count > 1000 && several > 200 && none > 100 && merged > 100);
}

// Extra costs (ADR 0034).

fn with_extra(fixed: f64, per_jump: f64) -> Params {
    Params {
        extra: Extra { fixed, per_jump },
        ..params()
    }
}

#[test]
fn an_extra_cost_comes_off_the_profit_and_onto_the_cost_its_return_is_of() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let buys = vec![order(2, 1, 4, 20.0, 3)];
    let setup = Setup::new(line(), sells, buys);
    let without = setup.search(&Query::default(), &params()).deals;
    let found = setup.search(&Query::default(), &with_extra(3.0, 2.0)).deals;
    let deal = &found[0];
    // 3 jumps at 2, and 3 for the haul.
    assert_eq!(deal.jumps, 3);
    assert_eq!(
        (deal.extra.for_jumps(deal.jumps), deal.extra.of(deal.jumps)),
        (6.0, 9.0)
    );
    assert_eq!((deal.cost, deal.sale, deal.volume), (30.0, 60.0, 3.0));
    assert_eq!((deal.profit, deal.total_cost()), (21.0, 39.0));
    assert_eq!((deal.per_jump(), deal.roi()), (7.0, 21.0 / 39.0));
    assert_eq!(deal.lines, without[0].lines, "the same goods");
    assert_eq!(
        deal.extra,
        Extra {
            fixed: 3.0,
            per_jump: 2.0
        }
    );
}

#[test]
fn a_haul_within_one_system_pays_nothing_per_jump() {
    let statics = crowded_world(&[(1, 0.9, 1), (2, 0.9, 1)], &[(1, 2)], 2);
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let other_station = MarketOrder {
        location_id: 60_001_001,
        ..order(2, 1, 1, 20.0, 3)
    };
    let setup = Setup::new(statics, sells, vec![other_station]);
    let found = setup.search(&Query::default(), &with_extra(0.0, 5.0)).deals;
    let deal = &found[0];
    assert_eq!((deal.to.location, deal.jumps), (60_001_001, 0));
    assert_eq!((deal.profit, deal.total_cost()), (30.0, 30.0));
    let found = setup.search(&Query::default(), &with_extra(4.0, 5.0)).deals;
    assert_eq!((found[0].profit, found[0].total_cost()), (26.0, 34.0));
}

#[test]
fn each_other_place_pays_for_its_own_jumps() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let ranged = MarketOrder {
        range: OrderRange::Region,
        ..order(2, 1, 3, 20.0, 5)
    };
    let setup = Setup::new(line(), sells, vec![ranged]);
    let found = setup.search(&Query::default(), &with_extra(1.0, 4.0)).deals;
    assert_eq!(found.len(), 1, "still one haul");
    let deal = &found[0];
    // 50 earned at either place: 1 jump to system 2, and 2 to system 3.
    assert_eq!((deal.to.system, deal.jumps, deal.profit), (2, 1, 45.0));
    let others: Vec<(i32, u16, f64)> = deal
        .others
        .iter()
        .map(|other| (other.to.system, other.jumps, other.profit))
        .collect();
    assert_eq!(others, [(3, 2, 41.0)]);
}

#[test]
fn the_budget_limits_the_goods_alone() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let buys = vec![order(2, 1, 4, 20.0, 5)];
    let setup = Setup::new(line(), sells, buys);
    let mut params = with_extra(10.0, 0.0);
    params.limits.budget = 30.0;
    let deal = &setup.search(&Query::default(), &params).deals[0];
    assert_eq!(deal.lines[0].units, 3, "the extra is paid apart");
    assert_eq!(
        (deal.cost, deal.total_cost(), deal.profit),
        (30.0, 40.0, 20.0)
    );
}

#[test]
fn the_minimums_see_the_profit_and_the_return_net_of_the_extra() {
    let sells = vec![order(1, 1, 1, 10.0, 5)];
    let buys = vec![order(2, 1, 2, 20.0, 5)];
    let setup = Setup::new(line(), sells, buys);
    // 50 earned on goods of 50, less 10: a return of 40 on 60.
    let count = |min_profit: f64, min_roi: f64| {
        let params = Params {
            min_profit,
            min_roi,
            ..with_extra(10.0, 0.0)
        };
        setup.search(&Query::default(), &params).deals.len()
    };
    assert_eq!((count(40.0, 0.0), count(40.1, 0.0)), (1, 0));
    assert_eq!((count(0.0, 0.66), count(0.0, 0.67)), (1, 0));
    // So a deal whose extra is more than it earns is not one.
    let params = with_extra(50.1, 0.0);
    assert_eq!(setup.search(&Query::default(), &params).deals, []);
}

#[test]
fn every_sort_sees_the_figures_net_of_the_extra() {
    // 50 on goods of 50 over 3 jumps to system 4, and 25 on goods of 50 over 1 jump to system 2.
    let sells = vec![order(1, 1, 1, 10.0, 5), order(2, 2, 1, 10.0, 5)];
    let buys = vec![order(3, 1, 4, 20.0, 5), order(4, 2, 2, 15.0, 5)];
    let setup = Setup::new(line(), sells, buys);
    let first = |sort, extra: Params| {
        let params = Params { sort, ..extra };
        setup.search(&Query::default(), &params).deals[0].to.system
    };
    for sort in [SortKey::Profit, SortKey::Roi, SortKey::ProfitPerM3] {
        assert_eq!(first(sort, params()), 4, "{sort:?}");
        // 50 - 45 against 25 - 15.
        assert_eq!(first(sort, with_extra(0.0, 15.0)), 2, "{sort:?}");
    }
    assert_eq!(first(SortKey::ProfitPerJump, params()), 2);
    // 30 over 3 against 5 over 1.
    assert_eq!(first(SortKey::ProfitPerJump, with_extra(20.0, 0.0)), 4);
}

#[test]
fn the_bound_of_a_pair_is_net_of_its_extra() {
    let sum = Sum {
        profit: 100.0,
        per_m3: 1e9,
        per_cost: 1e9,
        per_sale: 1e9,
        ..Sum::default()
    };
    let bound = |sort, min_profit, extra: Extra| {
        let params = Params {
            sort,
            min_profit,
            extra,
            ..params()
        };
        bounded(sum, 0, 0, 2, &params).map(|pair| pair.bound)
    };
    let extra = Extra {
        fixed: 10.0,
        per_jump: 5.0,
    };
    let gross = 100.0 * ROUND_UP;
    assert_eq!(bound(SortKey::Profit, 0.0, extra), Some(gross - 20.0));
    assert_eq!(
        bound(SortKey::ProfitPerJump, 0.0, extra),
        Some((gross - 20.0) / 2.0)
    );
    // The return and the profit per m³ keep the looser bounds of the profit before the extra.
    let none = Extra::default();
    for sort in [SortKey::Roi, SortKey::ProfitPerM3] {
        assert_eq!(bound(sort, 0.0, extra), bound(sort, 0.0, none), "{sort:?}");
    }
    // A pair that cannot earn the minimum once the extra is paid is not filled.
    assert!(bound(SortKey::Profit, 85.0, none).is_some());
    assert_eq!(bound(SortKey::Profit, 85.0, extra), None);
}

#[test]
fn an_extra_cost_changes_no_goods_only_the_figures() {
    let mut rng = StdRng::seed_from_u64(59);
    let (mut same, mut dropped) = (0, 0);
    for round in 0..200 {
        let setup = random_taxes(&mut rng);
        let query = random_query(&mut rng);
        let mut params = Params {
            hide_flagged: rng.gen_bool(0.3),
            bids: match rng.gen_bool(0.4) {
                true => random_filter(&mut rng),
                false => BidFilter::default(),
            },
            ..random_params(&mut rng, round)
        };
        (params.extra, params.min_profit, params.min_roi) = (Extra::default(), 0.0, 0.0);
        let extra = Extra {
            fixed: rng.gen_range(0.0..60.0),
            per_jump: rng.gen_range(0.0..30.0),
        };
        let with = Params { extra, ..params };
        for deal in setup.search(&query, &params).deals {
            let found = between(&setup.market(), &query, &with, deal.from, deal.to);
            let net = deal.profit - extra.of(deal.jumps);
            match found {
                Some(found) => {
                    assert_eq!(found.lines, deal.lines, "round {round}");
                    assert_eq!((found.cost, found.sale), (deal.cost, deal.sale));
                    assert_eq!(found.profit, net, "round {round}");
                    assert_eq!(found.total_cost(), deal.cost + extra.of(deal.jumps));
                    same += 1;
                }
                None => {
                    assert!(net < 0.0, "round {round}: {net}");
                    dropped += 1;
                }
            }
        }
    }
    println!("{same} deals kept their goods and {dropped} fell below a profit of 0");
    assert!(same > 300 && dropped > 50, "{same} {dropped}");
}

mod assets;
mod contracts;
mod retry;
