use super::*;
use crate::deals::Limits;
use crate::deals::steady::BidFilter;
use crate::esi::markets::OrderRange;
use crate::graph::tests::{ANY, world};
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
            now: NOW,
        }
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
    }
}

fn params() -> Params {
    Params {
        limits: Limits {
            cargo: 1000.0,
            budget: f64::INFINITY,
            collateral: f64::INFINITY,
        },
        tax: 0.0,
        min_profit: 0.0,
        min_roi: 0.0,
        sort: SortKey::ProfitPerJump,
        depth: 10,
        hide_flagged: false,
        bids: BidFilter::default(),
    }
}

/// 1 - 2 - 3 in region 1, all high security. 3 - 4 leads to region 2.
fn line() -> StaticData {
    world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.9, 1), (4, 0.9, 2)],
        &[(1, 2), (2, 3), (3, 4)],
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
    let others: Vec<(i32, u16)> = deal.others.iter().map(|o| (o.0.system, o.1)).collect();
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
    assert_eq!(found.deals[0].others[0].0.system, 3);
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
    let count = rng.gen_range(3..=9);
    let systems: Vec<(i32, f64, i32)> = (1..=count)
        .map(|id| (id, [0.9, 0.7, 0.5, 0.3][rng.gen_range(0..4)], 1 + id % 2))
        .collect();
    let mut gates: Vec<(i32, i32)> = (2..=count).map(|id| (rng.gen_range(1..id), id)).collect();
    for _ in 0..rng.gen_range(0..4) {
        gates.push((rng.gen_range(1..=count), rng.gen_range(1..=count)));
    }
    gates.retain(|(a, b)| a != b);
    (world(&systems, &gates), (1..=count).collect())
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
    places.extend(setup.statics.systems().map(|s| (s.id, s.stations[0])));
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
                            .map(|o| Ask {
                                price: o.price,
                                units: o.volume_remain as u64,
                            })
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
            let Some(filled) = fill(&candidates, &params.limits, params.tax) else {
                continue;
            };
            let total =
                |of: fn(&crate::deals::fill::Share) -> f64| filled.shares.iter().map(of).sum();
            let (cost, sale): (f64, f64) = (total(|s| s.cost), total(|s| s.sale));
            let profit = sale * (1.0 - params.tax) - cost;
            if profit < params.min_profit || profit / cost < params.min_roi {
                continue;
            }
            let lines = filled
                .shares
                .iter()
                .zip(1..)
                .filter(|(share, _)| share.units > 0)
                .map(|(share, type_id)| Line {
                    type_id,
                    units: share.units,
                    cost: share.cost,
                    sale: share.sale,
                    profit: share.sale * (1.0 - params.tax) - share.cost,
                    volume: 0.0,
                    highest_ask: 0.0,
                    lowest_bid: 0.0,
                    bids: share.bids.clone(),
                    flags: Flags::default(),
                })
                .collect();
            let deal = Deal {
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
                volume: filled.shares.iter().map(|share| share.units as f64).sum(),
                lines,
                as_of: None,
                flags: Flags::default(),
                others: Vec::new(),
            };
            deals.push(deal);
        }
    }
    deals.sort_by(|a, b| {
        let score = |deal: &Deal| deal.key(params.sort);
        score(b)
            .total_cmp(&score(a))
            .then((a.from, a.to).cmp(&(b.from, b.to)))
    });
    let mut rows: Vec<Deal> = Vec::new();
    for deal in deals {
        let same = rows.iter().any(|row| {
            let mut common = 0.0;
            for line in &deal.lines {
                for sold in &line.bids {
                    let same = row.lines.iter().any(|other| {
                        other.type_id == line.type_id
                            && other.bids.iter().any(|bid| bid.price == sold.price)
                    });
                    if same {
                        common += line.profit / line.units as f64 * sold.units as f64;
                    }
                }
            }
            row.from == deal.from && common / deal.profit >= 0.8
        });
        if !same {
            rows.push(deal);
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
    let setup = Setup::new(line(), vec![order(1, 1, 1, 10.0, 50)], buys);
    let mut params = with_bids(BidFilter {
        skip: 1,
        ..BidFilter::default()
    });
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
    let setup = Setup::new(line(), vec![order(1, 1, 1, 10.0, 50)], buys);
    let mut params = with_bids(BidFilter {
        skip: 1,
        min_bids: 3,
        ..BidFilter::default()
    });
    params.limits.cargo = 10.0;
    assert_eq!(orders_of(&setup.search(&Query::default(), &params)), [3]);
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
            let players: Vec<&&MarketOrder> =
                usable.iter().filter(|order| order.duration <= 90).collect();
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
                let better_player = order.duration <= 90 && order.price > top.price;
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
    let (mut found_any, mut pruned) = (0, 0);
    for round in 0..600 {
        let (statics, systems) = random_world(&mut rng);
        let sells = random_orders(&mut rng, &systems, 1, (10, 60));
        let buys = random_orders(&mut rng, &systems, 1000, (5, 50));
        let setup = Setup::new(statics, sells, buys);
        let security =
            |rng: &mut StdRng| SecurityFilter::at_least([-10, 4, 5, 8][rng.gen_range(0..4)]);
        let query = Query {
            from: Place::Any,
            to: Place::Any,
            from_security: security(&mut rng),
            to_security: security(&mut rng),
            route_security: parse_floor(["any", "0.5"][rng.gen_range(0..2)]).unwrap(),
            max_jumps: [None, Some(1), Some(3)][rng.gen_range(0..3)],
            structures: true,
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
            tax: 0.05,
            min_profit: [0.0, 30.0][rng.gen_range(0..2)],
            min_roi: [0.0, 0.3][rng.gen_range(0..2)],
            sort: SortKey::ALL[round % SortKey::ALL.len()],
            depth: rng.gen_range(1..8),
            hide_flagged: false,
            bids: BidFilter::default(),
        };
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        // One pair at a time, since a chunk as large as the case would leave nothing to prune.
        let found = search_in_chunks(&setup.market(), &query, &ends, &params, 1);
        let expected = every_deal(&setup, &query, &params);
        let score = |deal: &Deal| deal.key(params.sort);
        let expected: Vec<f64> = expected.iter().take(params.depth).map(score).collect();
        let scores: Vec<f64> = found.deals.iter().map(score).collect();
        assert_eq!(scores.len(), expected.len(), "round {round}");
        for (score, expected) in scores.iter().zip(&expected) {
            let tolerance = 1e-9 * expected.abs().max(1.0);
            assert!(
                (score - expected).abs() <= tolerance,
                "round {round}: {scores:?} {expected:?}"
            );
        }
        found_any += usize::from(!scores.is_empty());
        pruned += usize::from(found.filled < found.pairs);
    }
    println!("{found_any} of 600 rounds found deals, {pruned} pruned pairs");
    assert!(found_any > 300, "the cases are too easy: {found_any}");
    assert!(pruned > 100, "pruning is hardly tested: {pruned}");
}
