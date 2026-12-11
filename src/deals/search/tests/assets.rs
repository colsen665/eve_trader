//! The characters' assets in the search and the fill (ADR 0037).

use super::*;
use crate::market::snapshot::HeldAt;

/// The station of system `system`.
fn station(system: i32) -> i64 {
    60_000_000 + i64::from(system)
}

/// `line`, with two stations in each system: the station of the system, and one 1000 above it.
fn two_stations() -> StaticData {
    crowded_traded_world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.9, 1), (4, 0.9, 2)],
        &[(1, 2), (2, 3), (3, 4)],
        2,
        &[],
        &[],
    )
}

/// `two_stations` with `sells` and `buys`, and each of `held`, a character, a system, a type and
/// units, at the station of its system.
fn holding(
    sells: Vec<MarketOrder>,
    buys: Vec<MarketOrder>,
    held: &[(u64, i32, i32, u64)],
) -> Setup {
    let mut setup = Setup::new(two_stations(), sells, buys);
    for &(character, system, type_id, units) in held {
        let at = setup
            .snapshot
            .assets
            .entry(station(system))
            .or_insert_with(|| HeldAt {
                system,
                units: BTreeMap::new(),
            });
        *at.units.entry((character, type_id)).or_default() += units;
        let name = format!("Pilot {character}");
        setup.snapshot.characters.insert(character, name);
    }
    setup
}

fn bid(id: i64, type_id: i32, system: i32, price: f64, units: i32) -> MarketOrder {
    MarketOrder {
        is_buy_order: true,
        ..order(id, type_id, system, price, units)
    }
}

/// From system 1 to system 4.
fn one_way() -> Query {
    Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        ..Query::default()
    }
}

fn with_assets() -> Params {
    Params {
        assets: true,
        tax: 0.1,
        ..params()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * b.abs().max(1.0)
}

/// The deals of `character`, and those without assets.
fn of(deals: &[Deal], character: Option<u64>) -> Vec<&Deal> {
    let deals = deals.iter();
    deals.filter(|deal| deal.character() == character).collect()
}

#[test]
fn an_asset_costs_the_best_usable_bid_at_its_station_after_the_tax_there_and_0_with_none() {
    // Pilot 7 holds 10 of type 1 in system 1, where a bid pays 12; system 4 buys them at 20. A
    // dearer bid at another station of the system, for that station alone, is not usable there.
    let buys = vec![
        bid(1, 1, 1, 12.0, 100),
        MarketOrder {
            location_id: station(1) + 1000,
            ..bid(3, 1, 1, 19.0, 100)
        },
        bid(2, 1, 4, 20.0, 100),
    ];
    let setup = holding(Vec::new(), buys, &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &with_assets()).deals;
    let deal = of(&found, Some(7))[0];
    let assets = deal.assets.as_ref().unwrap();
    assert_eq!(assets.name, "Pilot 7");
    let line = &assets.lines[0];
    assert!(close(line.value, 12.0 * 0.9), "{line:?}");
    assert_eq!((line.units, line.held), (10, 10));
    assert!(close(line.cost, 108.0));
    assert!(close(deal.cost, 108.0), "the deal's cost counts it");
    assert!(close(deal.profit, 200.0 * 0.9 - 108.0), "{deal:?}");
    assert!(deal.lines.is_empty() && deal.lots.is_empty());
    assert!(of(&found, None).is_empty(), "nothing without assets");
    // With no bid at its station, it costs 0, and the return has no end.
    let setup = holding(Vec::new(), vec![bid(2, 1, 4, 20.0, 100)], &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &with_assets()).deals;
    let line = &found[0].assets.as_ref().unwrap().lines[0];
    assert_eq!((line.value, line.cost), (0.0, 0.0));
    assert_eq!(found[0].roi(), f64::INFINITY);
    // Without Assets, nothing is held.
    let off = Params {
        assets: false,
        ..with_assets()
    };
    assert!(setup.search(&one_way(), &off).deals.is_empty());
}

#[test]
fn the_bid_filters_do_not_apply_to_the_value_of_an_asset() {
    // Three bids at the source, 30, 29 and 28; system 4 has two bids so the deal is found. The
    // best bid values the asset whatever the filters ask: 30 * 0.9 = 27.
    let buys = vec![
        bid(1, 1, 1, 30.0, 1),
        bid(4, 1, 1, 29.0, 100),
        bid(5, 1, 1, 28.0, 100),
    ];
    let buys = [buys, (10..16).map(|id| bid(id, 1, 4, 40.0, 100)).collect()].concat();
    // Region 2 offers at 41, so a spread at the destination can be worked out; region 1 offers
    // nothing, so one at the source cannot and would fail.
    let sells = vec![order(30, 1, 4, 41.0, 100)];
    let setup = holding(sells, buys, &[(7, 1, 1, 10)]);
    let value = |params: &Params| {
        let found = setup.search(&one_way(), params).deals;
        of(&found, Some(7))[0].assets.as_ref().unwrap().lines[0].value
    };
    let filtered = |bids: BidFilter| Params {
        bids,
        ..with_assets()
    };
    let default = BidFilter::default();
    assert!(close(value(&with_assets()), 27.0));
    assert!(close(
        value(&filtered(BidFilter { skip: 2, ..default })),
        27.0
    ));
    assert!(close(
        value(&filtered(BidFilter {
            min_bids: 5,
            ..default
        })),
        27.0
    ));
    let failing = BidFilter {
        max_spread: Some(5.0),
        min_imbalance: Some(-100.0),
        ..default
    };
    assert!(close(value(&filtered(failing)), 27.0));
}

#[test]
fn a_lone_bid_and_a_flagged_bid_still_give_an_asset_no_value_under_bid_filters() {
    let skipping = Params {
        bids: BidFilter {
            skip: 2,
            ..BidFilter::default()
        },
        hide_flagged: true,
        ..with_assets()
    };
    let lone = vec![
        bid(1, 1, 1, 12.0, 100),
        bid(2, 1, 4, 40.0, 100),
        bid(3, 1, 4, 40.0, 100),
        bid(8, 1, 4, 40.0, 100),
    ];
    let setup = holding(Vec::new(), lone, &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &skipping).deals;
    assert_eq!(found[0].assets.as_ref().unwrap().lines[0].value, 0.0);
    // A flagged (new) best bid is hidden: the next one values the asset.
    let flagged = vec![
        MarketOrder {
            issued: NOW,
            ..bid(1, 1, 1, 30.0, 100)
        },
        bid(4, 1, 1, 12.0, 100),
        bid(2, 1, 4, 40.0, 100),
        bid(3, 1, 4, 40.0, 100),
        bid(8, 1, 4, 40.0, 100),
    ];
    let setup = holding(Vec::new(), flagged, &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &skipping).deals;
    assert!(close(
        found[0].assets.as_ref().unwrap().lines[0].value,
        10.8
    ));
}

#[test]
fn the_deals_cost_and_return_use_the_value_under_skip_bids() {
    // 10 units valued 12 * 0.9 = 10.8: cost 108. System 4 buys at 20 and 40 (units 100 each),
    // with skip 1 the 40 bid is left out and the 20 one pays: 10 * 20 * 0.9 = 180, profit 72.
    let buys = vec![
        bid(1, 1, 1, 12.0, 100),
        bid(2, 1, 4, 20.0, 100),
        bid(3, 1, 4, 20.0, 100),
    ];
    let setup = holding(Vec::new(), buys, &[(7, 1, 1, 10)]);
    let params = Params {
        bids: BidFilter {
            skip: 1,
            ..BidFilter::default()
        },
        ..with_assets()
    };
    let found = setup.search(&one_way(), &params).deals;
    let deal = of(&found, Some(7))[0];
    assert!(close(deal.cost, 108.0), "{deal:?}");
    assert!(close(deal.profit, 180.0 - 108.0), "{deal:?}");
    assert!(close(deal.roi(), 72.0 / 108.0), "{}", deal.roi());
}

#[test]
fn the_flag_toggle_values_an_asset_with_exactly_the_bids_it_shows() {
    // Region 1 has one buy order of type 1, at 12 in system 1: with flagged bids hidden, its type
    // is flagged as a lone buy order there and the asset costs 0. Region 2 has two.
    let buys = vec![
        bid(1, 1, 1, 12.0, 100),
        bid(2, 1, 4, 40.0, 100),
        bid(3, 1, 4, 40.0, 100),
    ];
    let setup = holding(Vec::new(), buys, &[(7, 1, 1, 10)]);
    let value = |params: &Params| {
        let found = setup.search(&one_way(), params).deals;
        found[0].assets.as_ref().unwrap().lines[0].value
    };
    assert!(close(value(&with_assets()), 10.8));
    let hiding = Params {
        hide_flagged: true,
        ..with_assets()
    };
    assert_eq!(value(&hiding), 0.0);
    // A new bid is flagged too, and hidden: the asset is valued at the next.
    let buys = vec![
        MarketOrder {
            issued: NOW,
            ..bid(1, 1, 1, 30.0, 100)
        },
        bid(4, 1, 1, 12.0, 100),
        bid(2, 1, 4, 40.0, 100),
        bid(3, 1, 4, 40.0, 100),
    ];
    let setup = holding(Vec::new(), buys, &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &hiding).deals;
    assert!(close(
        found[0].assets.as_ref().unwrap().lines[0].value,
        10.8
    ));
}

#[test]
fn an_assets_units_are_asks_at_its_cost_ranked_with_the_sell_orders_and_limited_to_what_is_held() {
    // Type 1 sells at 5 and 15 in system 1; the asset counts 10.8; system 4 buys 25 at 20.
    let sells = vec![order(1, 1, 1, 5.0, 10), order(2, 1, 1, 15.0, 10)];
    let buys = vec![bid(3, 1, 1, 12.0, 100), bid(4, 1, 4, 20.0, 25)];
    let setup = holding(sells, buys, &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &with_assets()).deals;
    let deal = of(&found, Some(7))[0];
    let line = &deal.assets.as_ref().unwrap().lines[0];
    assert_eq!(
        (line.units, line.held),
        (10, 10),
        "all it holds, and no more"
    );
    assert_eq!(deal.lines[0].units, 15, "10 at 5, then 5 at 15");
    assert_eq!(deal.lines[0].highest_ask, 15.0);
    // In a hold of 12, the units at 5 come first, then the asset's, before those at 15.
    let small = Params {
        limits: Limits {
            cargo: 12.0,
            ..with_assets().limits
        },
        ..with_assets()
    };
    let found = setup.search(&one_way(), &small).deals;
    let deal = of(&found, Some(7))[0];
    assert_eq!(deal.lines[0].units, 10);
    assert_eq!(deal.lines[0].highest_ask, 5.0);
    let line = &deal.assets.as_ref().unwrap().lines[0];
    assert_eq!((line.units, line.held), (2, 10));
    // The deal without assets carries the market's alone: 10 at 5, then 2 at 15.
    let plain = of(&found, None)[0];
    assert!(plain.assets.is_none());
    assert_eq!(plain.lines[0].units, 12);
}

#[test]
fn assets_spend_nothing_of_the_budget_and_count_in_the_cost_the_return_the_least_return_and_the_collateral()
 {
    let sells = vec![order(1, 1, 1, 5.0, 10), order(2, 1, 1, 15.0, 10)];
    let buys = vec![bid(3, 1, 1, 12.0, 100), bid(4, 1, 4, 20.0, 100)];
    let setup = holding(sells, buys, &[(7, 1, 1, 10)]);
    let deal_of = |params: &Params| {
        let found = setup.search(&one_way(), params).deals;
        of(&found, Some(7)).first().map(|deal| (*deal).clone())
    };
    // A budget of 50 buys the 10 at 5; the asset's 10 are carried all the same.
    let budget = Params {
        limits: Limits {
            budget: 50.0,
            ..with_assets().limits
        },
        ..with_assets()
    };
    let deal = deal_of(&budget).unwrap();
    assert_eq!(deal.lines[0].units, 10);
    let line = &deal.assets.as_ref().unwrap().lines[0];
    assert_eq!(line.units, 10);
    assert!(close(deal.cost, 50.0 + 108.0), "{}", deal.cost);
    assert!(close(deal.assets.as_ref().unwrap().cost(), 108.0));
    let profit = 20.0 * 20.0 * 0.9 - 158.0;
    assert!(close(deal.profit, profit));
    assert!(close(deal.roi(), profit / 158.0), "the return is of both");
    // A unit of the asset returns (18 - 10.8) / 10.8, 66.7%: a least return of 70% leaves it, and
    // one of 60% keeps it.
    let least = |share: f64| Params {
        min_item_roi: share,
        ..with_assets()
    };
    assert!(
        deal_of(&least(0.7)).is_none(),
        "nothing of the asset carried"
    );
    let kept = deal_of(&least(0.6)).unwrap();
    assert_eq!(kept.assets.as_ref().unwrap().lines[0].units, 10);
    // The collateral caps the sale, the asset's included: 300 is 15 units at 20.
    let collateral = Params {
        limits: Limits {
            collateral: 300.0,
            ..with_assets().limits
        },
        ..with_assets()
    };
    let deal = deal_of(&collateral).unwrap();
    assert!(deal.sale <= 300.0 + 1e-9, "{}", deal.sale);
    let units: u64 = deal.lines.iter().map(|line| line.units).sum::<u64>()
        + deal.assets.as_ref().unwrap().lines[0].units;
    assert_eq!(units, 15);
}

#[test]
fn each_character_with_assets_at_the_source_has_a_deal_of_its_own_beside_the_deal_without() {
    // Type 3 is on the market in system 1. Pilot 7 holds type 1 there, pilot 8 type 2, and pilot 9
    // holds type 2 in system 2, not at the source.
    let sells = vec![order(1, 3, 1, 10.0, 10)];
    let buys = vec![
        bid(2, 1, 4, 20.0, 100),
        bid(3, 2, 4, 25.0, 100),
        bid(4, 3, 4, 30.0, 100),
    ];
    let held = [(7, 1, 1, 10), (8, 1, 2, 5), (9, 2, 2, 50)];
    let setup = holding(sells, buys, &held);
    let found = setup.search(&one_way(), &with_assets()).deals;
    assert_eq!(found.len(), 3, "{found:#?}");
    let plain = of(&found, None);
    assert_eq!(plain.len(), 1);
    assert!(plain[0].assets.is_none());
    for (character, type_id, units) in [(7, 1, 10), (8, 2, 5)] {
        let deals = of(&found, Some(character));
        assert_eq!(deals.len(), 1, "{character}");
        let assets = deals[0].assets.as_ref().unwrap();
        assert_eq!(assets.name, format!("Pilot {character}"));
        let carried: Vec<(i32, u64)> = (assets.lines.iter())
            .map(|line| (line.type_id, line.units))
            .collect();
        assert_eq!(carried, [(type_id, units)], "only its own");
        assert_eq!(deals[0].lines.len(), 1, "with the market's goods");
        assert_eq!(deals[0].from.location, station(1));
    }
    // Pilot 9's are not at a source of the query; from system 2 they are.
    assert!(of(&found, Some(9)).is_empty());
    let from_2 = Query {
        from: Place::System(2).into(),
        ..one_way()
    };
    let found = setup.search(&from_2, &with_assets()).deals;
    assert_eq!(of(&found, Some(9)).len(), 1);
}

#[test]
fn a_characters_deal_is_listed_only_where_it_carries_some_of_its_assets() {
    // Pilot 7's type 1 sells nowhere in reach for more than it counts as costing.
    let sells = vec![order(1, 3, 1, 10.0, 10)];
    let buys = vec![
        bid(2, 1, 1, 50.0, 100),
        bid(3, 1, 4, 20.0, 100),
        bid(4, 3, 4, 30.0, 10),
    ];
    let setup = holding(sells, buys, &[(7, 1, 1, 10)]);
    let found = setup.search(&one_way(), &with_assets()).deals;
    assert_eq!(found.len(), 1);
    assert!(found[0].assets.is_none());
}

#[test]
fn a_characters_deal_merges_with_its_own_and_not_with_the_deal_without_assets() {
    // Two stations in system 4 buy the same at the same price: each source's deals there are one
    // row with another place. The market's type 3 makes most of pilot 7's profit, so by its share
    // alone its deal would join the row without assets.
    let sells = vec![order(1, 3, 1, 10.0, 100)];
    let at = |id: i64, type_id: i32, price: f64, units: i32, place: i64| MarketOrder {
        location_id: place,
        ..bid(id, type_id, 4, price, units)
    };
    let buys = vec![
        at(2, 3, 30.0, 100, station(4)),
        at(3, 3, 30.0, 100, station(4) + 1000),
        at(4, 1, 20.0, 1, station(4)),
        at(5, 1, 20.0, 1, station(4) + 1000),
    ];
    let setup = holding(sells, buys, &[(7, 1, 1, 1)]);
    let found = setup.search(&one_way(), &with_assets()).deals;
    assert_eq!(found.len(), 2, "{found:#?}");
    for deal in &found {
        assert_eq!(deal.others.len(), 1, "{deal:?}");
    }
    assert_eq!(of(&found, Some(7)).len(), 1);
    assert_eq!(of(&found, None).len(), 1);
}

#[test]
fn a_source_without_bids_gives_a_return_without_end_and_the_search_still_stops_early() {
    // Pilot 7 holds one of type 1 in system 1, where none is bid for, wanted in systems 3 and 4: a
    // return without end. Type 2 is bought in system 2 and sold in 3 and 4.
    let sells = vec![order(1, 2, 2, 10.0, 10)];
    let buys = vec![
        bid(2, 1, 3, 20.0, 1),
        bid(3, 1, 4, 20.0, 1),
        bid(4, 2, 3, 15.0, 10),
        bid(5, 2, 4, 15.0, 10),
    ];
    let setup = holding(sells, buys, &[(7, 1, 1, 1)]);
    let params = Params {
        sort: SortKey::Roi,
        depth: 1,
        ..with_assets()
    };
    let query = Query::default();
    let ends = Ends::find(&query, &setup.graph, &setup.statics);
    let found = search_in_chunks(&setup.market(), &query, &ends, &params, 1);
    assert_eq!(found.deals.len(), 1);
    assert_eq!(found.deals[0].roi(), f64::INFINITY);
    assert_eq!(found.deals[0].character(), Some(7));
    assert!(
        found.filled < found.pairs,
        "{} of {}",
        found.filled,
        found.pairs
    );
}

#[test]
fn a_deal_with_assets_is_found_again_between_its_places_for_its_character() {
    let sells = vec![order(1, 3, 1, 10.0, 10)];
    let buys = vec![bid(2, 1, 4, 20.0, 100), bid(4, 3, 4, 30.0, 100)];
    let setup = holding(sells, buys, &[(7, 1, 1, 10)]);
    let params = with_assets();
    let found = setup.search(&one_way(), &params).deals;
    let market = setup.market();
    for deal in &found {
        let pair = (deal.from, deal.to);
        let again = between_for(&market, &one_way(), &params, pair, deal.character());
        assert_eq!(again.as_ref(), Some(deal));
    }
    // Without a character, it is the deal without assets.
    let plain = between(
        &market,
        &one_way(),
        &params,
        station_spot(1),
        station_spot(4),
    );
    assert!(plain.unwrap().assets.is_none());
}

fn station_spot(system: i32) -> Spot {
    Spot {
        system,
        location: station(system),
    }
}
