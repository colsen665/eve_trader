//! A deal that fails the minimum return, filled again under a higher least return of each unit
//! (ADR 0035).

use super::*;

/// Built after the user's deal of 2026-12-09, at no tax: item 1 from system 1, 100 units that
/// return 10%, item 2, 100 that return 6%, and item 3, 400 that return 4.5%, each of 1 m³, bought
/// by orders at `place` of `range`.
fn three_returns(place: i32, range: OrderRange) -> Setup {
    let sells = vec![
        order(1, 1, 1, 100.0, 100),
        order(2, 2, 1, 100.0, 100),
        order(3, 3, 1, 100.0, 400),
    ];
    let buy = |id, type_id, price, units| MarketOrder {
        range,
        ..order(id, type_id, place, price, units)
    };
    let buys = vec![
        buy(11, 1, 110.0, 100),
        buy(12, 2, 106.0, 100),
        buy(13, 3, 104.5, 400),
    ];
    Setup::new(line(), sells, buys)
}

/// The user's settings, scaled: min item ROI 4%, min ROI 7%, a minimum profit of 1,500.
fn users() -> Params {
    Params {
        min_profit: 1500.0,
        min_roi: 0.07,
        min_item_roi: 0.04,
        ..params()
    }
}

/// The fill under a least return of each unit, with no minimums, so that nothing is filled again.
fn at(setup: &Setup, params: &Params, least: f64, from: Spot, to: Spot) -> Option<Deal> {
    let lifted = Params {
        min_item_roi: least,
        min_profit: f64::NEG_INFINITY,
        min_roi: f64::NEG_INFINITY,
        ..*params
    };
    between(&setup.market(), &Query::default(), &lifted, from, to)
}

fn spot(system: i32) -> Spot {
    Spot {
        system,
        location: 60_000_000 + i64::from(system),
    }
}

/// A deal's market lines, as a type and its units.
fn units(deal: &Deal) -> Vec<(i32, u64)> {
    deal.lines.iter().map(|l| (l.type_id, l.units)).collect()
}

#[test]
fn a_deal_that_fails_the_minimum_return_is_listed_under_the_lowest_least_return_that_meets_both() {
    let setup = three_returns(4, OrderRange::Station);
    let (from, to) = (spot(1), spot(4));
    // Worked by hand. At 4% every unit goes: 1,000 + 600 + 1,800 = 3,400 on 60,000, 5.67%, above
    // the minimum profit and below the minimum return.
    let low = at(&setup, &users(), 0.04, from, to).unwrap();
    assert_eq!((low.profit, low.cost), (3400.0, 60_000.0));
    assert!(low.profit >= 1500.0 && low.roi() < 0.07);
    // At 7%, the minimum return, item 1 alone: 1,000, below the minimum profit.
    let high = at(&setup, &users(), 0.07, from, to).unwrap();
    assert_eq!((units(&high), high.profit), (vec![(1, 100)], 1000.0));
    // Between 4.5% and 6%, items 1 and 2: 1,600 on 20,000, 8%, which meets both.
    let middle = at(&setup, &users(), 0.05, from, to).unwrap();
    assert_eq!((middle.profit, middle.cost), (1600.0, 20_000.0));

    let found = setup.search(&Query::default(), &users());
    assert_eq!(found.deals.len(), 1);
    let deal = &found.deals[0];
    assert_eq!(units(deal), [(1, 100), (2, 100)]);
    assert_eq!(
        (deal.profit, deal.cost, deal.roi()),
        (1600.0, 20_000.0, 0.08)
    );
    // The halvings, in hundredths of a percent between 400 and 700: 550 meets the return, 475
    // does, 437 does not, 456 does, 446 does not, 451 does, 448 and 449 do not. Item 3's 4.5% is
    // left out from 4.51%, the lowest hundredth that meets both.
    assert_eq!(deal.min_item_roi, 4.51 / 100.0);
    assert_eq!(Some(deal), at(&setup, &users(), 0.0451, from, to).as_ref());
    // The same with no least return of each unit asked for: the search starts from none.
    let none = Params {
        min_item_roi: 0.0,
        ..users()
    };
    let found = setup.search(&Query::default(), &none);
    assert_eq!(units(&found.deals[0]), [(1, 100), (2, 100)]);
    assert!(found.deals[0].min_item_roi > 0.045 && found.deals[0].min_item_roi <= 0.06);
    // A minimum profit above what the deal that meets the return makes leaves the pair without
    // one, though a lower least return makes more and a higher one returns more.
    let more = Params {
        min_profit: 1700.0,
        ..users()
    };
    assert_eq!(setup.search(&Query::default(), &more).deals, []);
}

#[test]
fn a_deal_that_meets_the_minimums_at_once_or_has_no_minimum_return_is_not_filled_again() {
    let setup = three_returns(4, OrderRange::Station);
    // The most profitable line first.
    let all = [(3, 400), (1, 100), (2, 100)];
    for (min_roi, least) in [(0.05, 0.04), (0.0, 0.04), (0.0, 0.0), (0.05, 0.0)] {
        let params = Params {
            min_roi,
            min_item_roi: least,
            ..users()
        };
        let found = setup.search(&Query::default(), &params);
        let deal = &found.deals[0];
        assert_eq!(units(deal), all, "{min_roi} {least}");
        assert_eq!((deal.profit, deal.min_item_roi), (3400.0, least));
    }
    // Without a minimum return, one that the deal falls short of in profit is not filled again.
    let params = Params {
        min_roi: 0.0,
        min_profit: 3500.0,
        ..users()
    };
    assert_eq!(setup.search(&Query::default(), &params).deals, []);
}

#[test]
fn a_deal_whose_return_no_least_return_raises_enough_is_left_out() {
    let setup = three_returns(4, OrderRange::Station);
    // Item 1 alone returns 10%; nothing returns 11%.
    let params = Params {
        min_roi: 0.11,
        min_profit: 0.0,
        ..users()
    };
    assert_eq!(setup.search(&Query::default(), &params).deals, []);
    // At 10% exactly, item 1 alone is listed.
    let params = Params {
        min_roi: 0.1,
        min_profit: 0.0,
        ..users()
    };
    let found = setup.search(&Query::default(), &params);
    assert_eq!(units(&found.deals[0]), [(1, 100)]);
    // An extra cost of 200 takes items 1 and 2 to (1,600 - 200) / (20,000 + 200), 6.93%, and item
    // 1 alone to 800, below the minimum profit: the pair has no deal. One of 100 leaves 1,500 on
    // 20,100, 7.46%.
    let params = Params {
        extra: Extra {
            fixed: 200.0,
            per_jump: 0.0,
        },
        ..users()
    };
    assert_eq!(setup.search(&Query::default(), &params).deals, []);
    let params = Params {
        extra: Extra {
            fixed: 100.0,
            per_jump: 0.0,
        },
        ..users()
    };
    let found = setup.search(&Query::default(), &params);
    assert_eq!(found.deals[0].profit, 1500.0);
}

#[test]
fn each_other_place_of_a_row_is_filled_again() {
    // Orders in system 3 for the whole region reach systems 2 and 3 alike, a jump apart.
    let setup = three_returns(3, OrderRange::Region);
    let found = setup.search(&Query::default(), &users());
    assert_eq!(found.deals.len(), 1);
    let deal = &found.deals[0];
    assert_eq!((deal.to.system, deal.profit), (2, 1600.0));
    let others: Vec<(i32, f64)> = deal
        .others
        .iter()
        .map(|other| (other.to.system, other.profit))
        .collect();
    assert_eq!(others, [(3, 1600.0)]);
    let other = between(
        &setup.market(),
        &Query::default(),
        &users(),
        spot(1),
        spot(3),
    );
    let other = other.expect("the other place, filled again");
    assert_eq!(units(&other), [(1, 100), (2, 100)]);
    assert_eq!(other.min_item_roi, deal.min_item_roi);
}

/// A random world whose units return between about -11% and 18%, near the minimums of
/// [`near_params`], so that many deals fail the minimum return.
fn near_returns(rng: &mut StdRng) -> Setup {
    let stations = rng.gen_range(1..=3);
    let (statics, systems) = random_world_of(rng, stations);
    let mut sells = random_orders(rng, &systems, 1, (100, 110));
    let mut buys = random_orders(rng, &systems, 1000, (98, 118));
    spread(rng, &mut sells, stations);
    spread(rng, &mut buys, stations);
    Setup::new(statics, sells, buys)
}

/// Minimums near the returns of [`near_returns`], limits that bind in some rounds, a small extra
/// cost in some, and bid filters in some.
fn near_params(rng: &mut StdRng, round: usize) -> Params {
    let maybe = |rng: &mut StdRng| match rng.gen_bool(0.5) {
        true => f64::INFINITY,
        false => rng.gen_range(1000.0..8000.0),
    };
    let extra = match rng.gen_bool(0.3) {
        true => Extra {
            fixed: rng.gen_range(0.0..20.0),
            per_jump: rng.gen_range(0.0..5.0),
        },
        false => Extra::default(),
    };
    Params {
        limits: Limits {
            cargo: rng.gen_range(5.0..120.0),
            budget: maybe(rng),
            collateral: maybe(rng),
        },
        extra,
        tax: [0.0, 0.02, 0.04][rng.gen_range(0..3)],
        min_profit: [0.0, 20.0, 60.0, 150.0][rng.gen_range(0..4)],
        min_roi: [0.03, 0.05, 0.08, 0.12][rng.gen_range(0..4)],
        min_item_roi: [0.0, 0.0, 0.01, 0.02][rng.gen_range(0..4)],
        sort: SortKey::ALL[round % SortKey::ALL.len()],
        depth: rng.gen_range(1..8),
        hide_flagged: false,
        bids: match rng.gen_bool(0.3) {
            true => random_filter(rng),
            false => BidFilter::default(),
        },
        include_npc: true,
        market: true,
        assets: false,
    }
}

#[test]
fn with_returns_near_the_minimums_the_pruned_search_finds_what_evaluating_every_pair_finds() {
    let mut rng = StdRng::seed_from_u64(61);
    let mut tested = Tested::default();
    for round in 0..300 {
        let setup = near_returns(&mut rng);
        let query = random_query(&mut rng);
        // The slow way knows no bid filter.
        let params = Params {
            bids: BidFilter::default(),
            ..near_params(&mut rng, round)
        };
        let expected = every_deal(&setup, &query, &params);
        compare(&setup, &query, &params, &expected, &mut tested, round);
    }
    println!("{tested:?}");
    assert!(tested.raised > 150 && tested.rows > 600, "{tested:?}");
    assert!(
        tested.pruned[..3].iter().all(|&rounds| rounds > 50),
        "{tested:?}"
    );
}

#[test]
fn every_deal_is_the_fill_under_the_least_return_it_was_found_with() {
    let mut rng = StdRng::seed_from_u64(53);
    let (mut rows, mut raised) = (0, 0);
    for round in 0..300 {
        let (setup, params) = match round % 3 {
            0 => {
                let setup = random_taxes(&mut rng);
                let params = Params {
                    min_roi: [0.0, 0.05, 0.1, 0.3][rng.gen_range(0..4)],
                    ..random_params(&mut rng, round)
                };
                (setup, params)
            }
            _ => (near_returns(&mut rng), near_params(&mut rng, round)),
        };
        let query = random_query(&mut rng);
        for deal in setup.search(&query, &params).deals {
            assert!(deal.meets_minimums(&params), "round {round}");
            assert!(deal.min_item_roi >= params.min_item_roi, "round {round}");
            if params.min_roi <= 0.0 {
                assert_eq!(deal.min_item_roi, params.min_item_roi, "round {round}");
            }
            let lifted = Params {
                min_item_roi: deal.min_item_roi,
                min_profit: f64::NEG_INFINITY,
                min_roi: f64::NEG_INFINITY,
                ..params
            };
            let again = between(&setup.market(), &query, &lifted, deal.from, deal.to);
            let expected = Deal {
                others: Vec::new(),
                ..deal.clone()
            };
            assert_eq!(again, Some(expected), "round {round}");
            rows += 1;
            if deal.min_item_roi > params.min_item_roi {
                raised += 1;
                // Under the option's own, the deal falls short of the minimum return alone.
                let first = Params {
                    min_item_roi: params.min_item_roi,
                    ..lifted
                };
                let first = between(&setup.market(), &query, &first, deal.from, deal.to);
                let first = first.expect("a deal that more units fill");
                assert!(first.roi() < params.min_roi, "round {round}");
                assert!(first.profit >= params.min_profit, "round {round}");
            }
        }
    }
    println!("{raised} of {rows} rows filled again");
    assert!(raised > 30, "{raised} of {rows}");
}

/// What the retry was measured against, over the pairs it applies to.
#[derive(Debug, Default)]
struct Measured {
    /// Pairs whose first fill fails the minimum return alone.
    pairs: usize,
    /// Of them, those the grid finds a deal for, and the search.
    by_grid: usize,
    by_search: usize,
    /// Those the grid finds one for and the search does not.
    missed: usize,
    /// Those the search lists with another cargo than the grid's lowest least return, those of
    /// them with less profit, and the share of the grid's profit it falls short of, added up, and
    /// the most.
    other_cargo: usize,
    less: usize,
    shortfall: f64,
    most: f64,
    /// Those whose lowest least return on the grid is above the minimum return.
    above: usize,
    /// Fills of the search.
    fills: usize,
    /// Pairs whose grid was filled at every hundredth, as well as where the units given change.
    every_hundredth: usize,
}

/// The least returns, in hundredths of a percent from `start` to `end`, at which the units a fill
/// of `pair` may be given can change: just above the return of each sell order at the source sold
/// into each buy order of its type at the tax of the place, and `start`. Between two of them the
/// same units are given, so the fill is the same.
fn changes(setup: &Setup, params: &Params, pair: (Spot, Spot), start: i64, end: i64) -> Vec<i64> {
    let keep = 1.0 - setup.tax(params.tax, pair.1.location);
    let sells = setup.snapshot.sells.values().flatten();
    let mut found = BTreeSet::from([start]);
    for sell in sells.filter(|order| order.location_id == pair.0.location) {
        let buys = setup.snapshot.buys.values().flatten();
        for buy in buys.filter(|order| order.type_id == sell.type_id) {
            let count = ((buy.price * keep - sell.price) / sell.price * 1e4).floor() as i64;
            // Either side of it, so that rounding moves no change past one.
            found.extend((count - 1..=count + 2).filter(|&it| start <= it && it <= end));
        }
    }
    found.into_iter().collect()
}

#[test]
fn the_retry_is_compared_with_every_hundredth_of_a_percent() {
    let mut rng = StdRng::seed_from_u64(59);
    let mut measured = Measured::default();
    for round in 0..300 {
        let setup = near_returns(&mut rng);
        let query = random_query(&mut rng);
        let params = near_params(&mut rng, round);
        let market = setup.market();
        let spot = |order: &MarketOrder| Spot {
            system: order.system_id,
            location: order.location_id,
        };
        let mut places: BTreeSet<Spot> = setup.snapshot.buys.values().flatten().map(spot).collect();
        for system in setup.statics.systems() {
            places.extend(system.stations.iter().map(|&location| Spot {
                system: system.id,
                location,
            }));
        }
        let sources: BTreeSet<Spot> = setup.snapshot.sells.values().flatten().map(spot).collect();
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let index = Index::new(&market, &ends, &params);
        let fill = |least: f64, (from, to): (Spot, Spot)| {
            let lifted = Params {
                min_item_roi: least,
                min_profit: f64::NEG_INFINITY,
                min_roi: f64::NEG_INFINITY,
                ..params
            };
            index.between(&market, &query, &lifted, (from, to), None)
        };
        let meets = |deal: &Deal| deal.meets_minimums(&params);
        for from in sources {
            for &to in places.iter().filter(|&&to| to != from) {
                let pair = (from, to);
                let found = index.between(&market, &query, &params, (from, to), None);
                let Some(first) = fill(params.min_item_roi, pair) else {
                    assert_eq!(found, None, "round {round}");
                    continue;
                };
                let alone = first.roi() < params.min_roi && first.profit >= params.min_profit;
                if meets(&first) || !alone {
                    assert_eq!(found, Some(first).filter(meets), "round {round}");
                    continue;
                }
                measured.pairs += 1;
                // The lowest hundredth of a percent above the option whose deal meets the
                // minimums, up to 10 points above the minimum return: in the first rounds at each,
                // and in all where the units given change.
                let start = (params.min_item_roi * 1e4).floor() as i64 + 1;
                let end = (params.min_roi * 1e4).round() as i64 + 1000;
                let lowest = |counts: &mut dyn Iterator<Item = i64>| {
                    let mut deals = counts.map(|count| fill(count as f64 / 100.0 / 100.0, pair));
                    deals.find(|deal| deal.as_ref().is_none_or(meets)).flatten()
                };
                let grid = lowest(&mut changes(&setup, &params, pair, start, end).into_iter());
                if round < 30 {
                    measured.every_hundredth += 1;
                    assert_eq!(lowest(&mut (start..=end)), grid, "round {round}");
                }
                let counted = std::cell::Cell::new(0);
                let again = retried(&params, |least| {
                    counted.set(counted.get() + 1);
                    fill(least, pair)
                });
                measured.fills += counted.get();
                assert_eq!(again, found, "round {round}");
                match (&grid, &found) {
                    (None, None) => {}
                    (None, Some(found)) => panic!("round {round}: the grid has none, {found:?}"),
                    (Some(_), None) => measured.missed += 1,
                    (Some(grid), Some(found)) => {
                        assert!(found.min_item_roi >= grid.min_item_roi, "round {round}");
                        let same = Deal {
                            min_item_roi: grid.min_item_roi,
                            ..found.clone()
                        };
                        if &same != grid {
                            measured.other_cargo += 1;
                            let short = (grid.profit - found.profit) / grid.profit;
                            measured.less += usize::from(short > 0.0);
                            measured.shortfall += short.max(0.0);
                            measured.most = measured.most.max(short);
                        }
                    }
                }
                measured.by_grid += usize::from(grid.is_some());
                measured.by_search += usize::from(found.is_some());
                let above = grid.is_some_and(|grid| grid.min_item_roi > params.min_roi + 1e-4);
                measured.above += usize::from(above);
            }
        }
    }
    println!("{measured:?}");
    assert!(
        measured.pairs > 1000 && measured.by_search > 300,
        "{measured:?}"
    );
}

/// A larger market for timing: 40 systems in 2 regions, 3 stations each, 400 types of 5 volumes,
/// and 24,000 orders whose units return between about -8% and 12% before tax, so that many pairs
/// fail a minimum return of 5%.
fn timing_market(seed: u64) -> Setup {
    let rng = &mut StdRng::seed_from_u64(seed);
    let systems: Vec<_> = (1..=40)
        .map(|id| serde_json::json!([id, format!("S{id}"), 0.9, 1 + id / 21]))
        .collect();
    let mut gates: Vec<(i32, i32)> = (2..=40).map(|id| (rng.gen_range(1..id), id)).collect();
    gates.extend((0..20).map(|_| (rng.gen_range(1..=40), rng.gen_range(1..=40))));
    gates.retain(|(a, b)| a != b);
    let gates: Vec<(i32, i32)> = gates.iter().flat_map(|&(a, b)| [(a, b), (b, a)]).collect();
    let station = |system: i32, number: i64| 60_000_000 + i64::from(system) + 1000 * number;
    let stations: Vec<_> = (1..=40)
        .flat_map(|system| (0..3).map(move |number| (station(system, number), system, 1_000_000)))
        .collect();
    let types: Vec<_> = (1..=400)
        .map(|id| {
            let volume = [0.01, 0.1, 1.0, 5.0, 50.0][id as usize % 5];
            serde_json::json!({"id": id, "name": format!("T{id}"), "volume": volume, "kind": "other"})
        })
        .collect();
    let statics = StaticData::from_json(&serde_json::json!({
        "version": 2, "regions": [[1, "R1"], [2, "R2"]], "systems": systems, "gates": gates,
        "stations": stations, "types": types, "trades": [[1_000_000, [], []]],
    }));
    let (mut sells, mut buys) = (Vec::new(), Vec::new());
    let mut id = 0;
    for type_id in 1..=400 {
        let base = 10f64.powf(rng.gen_range(1.0..7.0));
        for (buying, low, high) in [(false, 1.0, 1.05), (true, 0.97, 1.12)] {
            for _ in 0..30 {
                id += 1;
                let system = rng.gen_range(1..=40);
                let price = base * rng.gen_range(low..high);
                let mut order = order(id, type_id, system, price, rng.gen_range(1..1000));
                order.location_id = station(system, rng.gen_range(0..3));
                order.range = match rng.gen_range(0..4) {
                    0 => OrderRange::Station,
                    1 => OrderRange::SolarSystem,
                    2 => OrderRange::Jumps(2),
                    _ => OrderRange::Region,
                };
                match buying {
                    false => sells.push(order),
                    true => buys.push(order),
                }
            }
        }
    }
    Setup::new(statics, sells, buys)
}

/// How long a search takes where many pairs fail the minimum return, against one without a
/// minimum return; run on the code before P11-14 too, for the comparison. A measurement, run by
/// hand in release:
/// `cargo test --release --lib timing_of_the_retry -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand"]
fn timing_of_the_retry() {
    let setup = timing_market(67);
    let query = Query {
        max_jumps: Some(10),
        ..Query::default()
    };
    // The minimum return, the least return of each unit, the minimum profit, and the rows asked
    // for: the last two fill every pair.
    let settings = [
        (0.0, 0.0, 1e6, 50),
        (0.05, 0.0, 1e6, 50),
        (0.0, 0.02, 1e6, 50),
        (0.05, 0.02, 1e6, 50),
        (0.0, 0.0, 1e9, 50),
        (0.05, 0.0, 1e9, 50),
        (0.0, 0.0, 1e6, 10_000),
        (0.05, 0.0, 1e6, 10_000),
    ];
    for (min_roi, least, min_profit, depth) in settings {
        let params = Params {
            limits: Limits {
                cargo: 100_000.0,
                budget: f64::INFINITY,
                collateral: f64::INFINITY,
            },
            tax: 0.036,
            min_profit,
            min_roi,
            min_item_roi: least,
            depth,
            ..params()
        };
        let mut times = Vec::new();
        let mut found = Found::default();
        for _ in 0..7 {
            let started = std::time::Instant::now();
            found = setup.search(&query, &params);
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let raised = found.deals.iter().filter(|deal| deal.min_item_roi > least);
        println!(
            "min ROI {min_roi}, min item ROI {least}, min profit {min_profit:e}, {depth} rows asked: median {:.1} ms (fastest {:.1}, slowest \
             {:.1}), {} pairs, {} filled, {} rows, {} filled again",
            times[3],
            times[0],
            times[6],
            found.pairs,
            found.filled,
            found.deals.len(),
            raised.count()
        );
    }
}
