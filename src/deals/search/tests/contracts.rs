//! Contracts in the search and the fill (ADR 0030).

use super::*;
use crate::deals::Left;
use crate::esi::contracts::{Contract, ContractItem, ContractType};
use crate::market::snapshot::OpenContract;

/// Systems 1 - 2 - 3 in region 1 and 3 - 4 to region 2, all high security, a station each, and
/// types 1 to 9 of 1 m³ but those in `volumes`. Type 7 is a ship, 8 a rig, and 9 a T3 cruiser.
fn world(volumes: &[(i32, f64)]) -> StaticData {
    let volume = |id: i32| {
        let found = volumes.iter().find(|(of, _)| *of == id);
        found.map_or(1.0, |(_, volume)| *volume)
    };
    let types: Vec<_> = (1..=9)
        .map(|id| {
            let kind = match id {
                7 => "ship",
                8 => "rig",
                9 => "strategic_cruiser",
                _ => "other",
            };
            let name = format!("T{id}");
            serde_json::json!({"id": id, "name": name, "volume": volume(id), "kind": kind})
        })
        .collect();
    StaticData::from_json(&serde_json::json!({
        "version": 2, "regions": [[1, "R1"], [2, "R2"]],
        "systems": [[1, "S1", 0.9, 1], [2, "S2", 0.9, 1], [3, "S3", 0.9, 1], [4, "S4", 0.9, 2]],
        "gates": [[1, 2], [2, 1], [2, 3], [3, 2], [3, 4], [4, 3]],
        "stations": [[60_000_001, 1, 1_000_000], [60_000_002, 2, 1_000_000],
            [60_000_003, 3, 1_000_000], [60_000_004, 4, 1_000_000]],
        "types": types, "trades": [[1_000_000, [], []]],
    }))
}

fn given(type_id: i32, quantity: i64) -> ContractItem {
    ContractItem {
        type_id,
        quantity,
        is_included: true,
        is_singleton: false,
        is_blueprint_copy: false,
    }
}

fn copy(type_id: i32) -> ContractItem {
    ContractItem {
        is_blueprint_copy: true,
        ..given(type_id, 1)
    }
}

/// An item exchange at the station of `system`, open to anyone, for `price`.
fn contract(id: i64, system: i32, price: f64, items: Vec<ContractItem>) -> OpenContract {
    OpenContract {
        contract: Contract {
            contract_id: id,
            kind: ContractType::ItemExchange,
            price: Some(price),
            volume: Some(1.0),
            start_location_id: Some(60_000_000 + i64::from(system)),
            date_issued: Some(NOW - 100),
            date_expired: NOW + 86_400,
            for_corporation: false,
            issuer_id: Some(5),
            title: Some("Lot".to_string()),
        },
        system,
        items,
    }
}

/// A market of `sells` and `buys`, with `contracts` put in as they are, whatever they are.
fn with(
    statics: StaticData,
    sells: Vec<MarketOrder>,
    buys: Vec<MarketOrder>,
    contracts: Vec<OpenContract>,
) -> Setup {
    let mut setup = Setup::new(statics, sells, buys);
    for open in contracts {
        let at = open.contract.start_location_id.unwrap();
        setup.snapshot.contracts.entry(at).or_default().push(open);
    }
    setup
}

fn search(setup: &Setup, params: &Params) -> Vec<Deal> {
    setup.search(&Query::default(), params).deals
}

fn cargo(cargo: f64) -> Params {
    Params {
        limits: Limits {
            cargo,
            ..params().limits
        },
        ..params()
    }
}

/// Each item of a lot: its type, the units carried, and the units needed for the viable volume.
fn carried(lot: &Lot) -> Vec<(i32, u64, u64)> {
    let items = lot.items.iter();
    items
        .map(|item| (item.type_id, item.carried, item.needed))
        .collect()
}

fn sold(bids: &[Sold]) -> Vec<(i64, u64)> {
    bids.iter()
        .map(|sold| (sold.order_id, sold.units))
        .collect()
}

#[test]
fn a_contract_is_held_to_the_least_return_as_a_whole_and_the_market_units_each() {
    // The contract's 10 units sell for 200 and it costs 100: it returns 100% as a whole. The market
    // units cost 15 and sell for 20: each returns 33%.
    let buys = vec![order(1, 1, 4, 20.0, 20)];
    let sells = vec![order(2, 1, 1, 15.0, 10)];
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let setup = with(world(&[]), sells, buys, lots);
    let found = |least: f64| {
        let params = Params {
            min_item_roi: least,
            ..params()
        };
        search(&setup, &params)
    };
    // Each row's market lines, as a type and its units, and the contracts it buys.
    type Shown = (Vec<(i32, u64)>, Vec<i64>);
    let shown = |deals: &[Deal]| -> Vec<Shown> {
        let row = |deal: &Deal| {
            let lines = deal.lines.iter().map(|l| (l.type_id, l.units)).collect();
            (lines, deal.lots.iter().map(|lot| lot.contract_id).collect())
        };
        deals.iter().map(row).collect()
    };
    assert_eq!(shown(&found(0.0)), [(vec![(1, 10)], vec![7])]);
    // At 50% the contract goes and the market units do not.
    let half = found(0.5);
    assert_eq!(shown(&half), [(vec![], vec![7])]);
    // It pays 150 with 8 units: its price and the least return on it.
    assert_eq!(carried(&half[0].lots[0]), [(1, 10, 8)]);
    assert_eq!(half[0].lots[0].viable, 8.0);
    // At exactly 100% it still goes, and above it nothing does.
    assert_eq!(shown(&found(1.0)), [(vec![], vec![7])]);
    assert!(found(1.01).is_empty());
    // Without a least return, 5 units pay its price.
    assert_eq!(carried(&found(0.0)[0].lots[0]), [(1, 10, 5)]);
}

#[test]
fn a_contract_whose_items_sell_above_its_price_is_found_whole() {
    let buys = vec![order(1, 1, 4, 20.0, 10)];
    let found = |price| {
        let lots = vec![contract(7, 1, price, vec![given(1, 10)])];
        search(&with(world(&[]), Vec::new(), buys.clone(), lots), &params())
    };
    let deals = found(100.0);
    assert_eq!(deals.len(), 1);
    let deal = &deals[0];
    assert_eq!((deal.from.location, deal.to.system), (60_000_001, 4));
    assert!(deal.lines.is_empty());
    let lot = &deal.lots[0];
    assert_eq!(
        (lot.contract_id, lot.price, lot.sale, lot.profit),
        (7, 100.0, 200.0, 100.0)
    );
    assert_eq!(
        (lot.title.as_deref(), lot.issuer_id),
        (Some("Lot"), Some(5))
    );
    assert_eq!(lot.expires, NOW + 86_400);
    assert_eq!(sold(&lot.items[0].bids), [(1, 10)]);
    // Bought whole: the price is the cost.
    assert_eq!(
        (deal.cost, deal.sale, deal.profit, deal.volume),
        (100.0, 200.0, 100.0, 10.0)
    );
    assert_eq!(deal.as_of, Some(NOW - 2), "the bids' book");
    assert!(found(200.0).is_empty(), "paying its price is no profit");
    assert!(found(250.0).is_empty());
}

#[test]
fn an_item_no_bid_takes_and_a_blueprint_copy_count_at_0_and_are_left_behind() {
    // Type 3 has a bid, which its copy cannot sell to.
    let buys = vec![order(1, 1, 4, 20.0, 10), order(2, 3, 4, 1000.0, 5)];
    let items = vec![copy(3), given(2, 3), given(1, 10)];
    let lots = vec![contract(7, 1, 150.0, items)];
    let deals = search(&with(world(&[]), Vec::new(), buys.clone(), lots), &params());
    let lot = &deals[0].lots[0];
    assert_eq!(carried(lot), [(1, 10, 8), (2, 0, 0), (3, 0, 0)]);
    assert_eq!((lot.sale, lot.profit), (200.0, 50.0));
    assert!(lot.items[2].blueprint_copy && !lot.items[1].blueprint_copy);
    assert_eq!((lot.items[1].sale, lot.items[2].sale), (0.0, 0.0));
    assert_eq!((lot.volume, lot.total_volume), (10.0, 14.0));
    // Alone they pay nothing.
    let lots = vec![contract(8, 1, 1.0, vec![copy(3), given(2, 3)])];
    assert!(search(&with(world(&[]), Vec::new(), buys, lots), &params()).is_empty());
}

#[test]
fn only_the_items_that_pay_are_carried_in_order_of_sale_value_per_m3_until_the_hold_is_full() {
    // 10, 5, and 2 ISK per m³.
    let statics = || world(&[(2, 10.0)]);
    let buys = vec![
        order(1, 1, 4, 10.0, 100),
        order(2, 2, 4, 50.0, 100),
        order(3, 3, 4, 2.0, 100),
    ];
    let items = vec![given(3, 5), given(2, 2), given(1, 10)];
    let setup = with(
        statics(),
        Vec::new(),
        buys,
        vec![contract(7, 1, 100.0, items)],
    );
    let deal = &search(&setup, &cargo(20.0))[0];
    let lot = &deal.lots[0];
    assert_eq!(carried(lot), [(1, 10, 10), (2, 1, 0), (3, 0, 0)]);
    assert_eq!((lot.sale, lot.volume, deal.volume), (150.0, 20.0, 20.0));
    assert_eq!(lot.total_volume, 35.0);
    let deal = &search(&setup, &cargo(1000.0))[0];
    assert_eq!(carried(&deal.lots[0]), [(1, 10, 10), (2, 2, 0), (3, 5, 0)]);
    assert_eq!(deal.sale, 210.0);
}

#[test]
fn a_contract_is_found_when_its_viable_volume_fits_the_hold_and_not_when_only_its_total_does() {
    let buys = vec![order(1, 1, 4, 10.0, 100), order(2, 2, 4, 1.0, 100)];
    let items = vec![given(1, 10), given(2, 10)];
    let setup = with(
        world(&[]),
        Vec::new(),
        buys,
        vec![contract(7, 1, 80.0, items)],
    );
    // 9 units of 10 pay the price and the profit asked; the total is 20 m³.
    let asking = |hold| Params {
        min_profit: 10.0,
        ..cargo(hold)
    };
    let deals = search(&setup, &asking(9.0));
    let lot = &deals[0].lots[0];
    assert_eq!((lot.viable, lot.volume, lot.total_volume), (9.0, 9.0, 20.0));
    assert_eq!(deals[0].profit, 10.0);
    assert!(search(&setup, &asking(8.0)).is_empty());
    // Without a profit asked, 8 units pay the price.
    let lot = &search(&setup, &cargo(1000.0))[0].lots[0];
    assert_eq!((lot.viable, lot.volume), (8.0, 20.0));
}

#[test]
fn the_viable_volume_is_the_smallest_taking_items_in_order_of_sale_value_per_m3() {
    // Type 2 earns 20 per m³ and type 1 10: one unit of type 2, 2 m³, pays 40, where four of
    // type 1 would take 4 m³.
    let buys = vec![order(1, 1, 4, 10.0, 100), order(2, 2, 4, 40.0, 100)];
    let items = vec![given(1, 5), given(2, 5)];
    let lots = vec![contract(7, 1, 40.0, items)];
    let setup = with(world(&[(2, 2.0)]), Vec::new(), buys, lots);
    let viable = |params: &Params| {
        let lot = &search(&setup, params)[0].lots[0];
        (lot.viable, carried(lot))
    };
    assert_eq!(viable(&params()), (2.0, vec![(2, 5, 1), (1, 5, 0)]));
    let asking = Params {
        min_profit: 30.0,
        ..params()
    };
    assert_eq!(viable(&asking), (4.0, vec![(2, 5, 2), (1, 5, 0)]));
    // At a tax of a half, a unit of type 2 leaves 20.
    let taxed = Params {
        tax: 0.5,
        ..params()
    };
    assert_eq!(viable(&taxed), (4.0, vec![(2, 5, 2), (1, 5, 0)]));
}

#[test]
fn a_contract_over_the_budget_is_left_out() {
    let buys = vec![order(1, 1, 4, 20.0, 10)];
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let setup = with(world(&[]), Vec::new(), buys, lots);
    let within = |budget| Params {
        limits: Limits {
            budget,
            ..params().limits
        },
        ..params()
    };
    assert!(search(&setup, &within(99.0)).is_empty());
    assert_eq!(search(&setup, &within(100.0))[0].cost, 100.0);
}

#[test]
fn auctions_couriers_contracts_for_a_corporation_and_contracts_asking_for_items_are_left_out() {
    let buys = vec![order(1, 1, 4, 20.0, 10)];
    let found = |change: fn(&mut OpenContract)| {
        let mut open = contract(7, 1, 100.0, vec![given(1, 10)]);
        change(&mut open);
        let setup = with(world(&[]), Vec::new(), buys.clone(), vec![open]);
        !search(&setup, &params()).is_empty()
    };
    assert!(found(|_| {}));
    assert!(!found(|open| open.contract.kind = ContractType::Auction));
    assert!(!found(|open| open.contract.kind = ContractType::Courier));
    assert!(!found(|open| open.contract.kind = ContractType::Unknown));
    assert!(!found(|open| open.contract.for_corporation = true));
    assert!(!found(|open| open.items.push(ContractItem {
        is_included: false,
        ..given(2, 1)
    })));
    assert!(!found(|open| open.contract.date_expired = NOW));
    assert!(!found(|open| open.contract.price = None));
}

#[test]
fn a_contract_and_market_goods_of_the_same_type_share_the_bids_without_selling_a_unit_twice() {
    let sells = vec![order(1, 1, 1, 5.0, 10)];
    let buys = vec![order(2, 1, 4, 20.0, 15), order(3, 1, 4, 8.0, 20)];
    let lots = vec![contract(7, 1, 50.0, vec![given(1, 10)])];
    let deals = search(&with(world(&[]), sells, buys, lots), &params());
    let deal = &deals[0];
    // The contract's units go to the best bid first, and the market's take what is left of it.
    let lot = &deal.lots[0];
    assert_eq!(sold(&lot.items[0].bids), [(2, 10)]);
    assert_eq!((lot.sale, lot.profit), (200.0, 150.0));
    let line = &deal.lines[0];
    assert_eq!(sold(&line.bids), [(2, 5), (3, 5)]);
    assert_eq!(
        (line.units, line.cost, line.sale, line.profit),
        (10, 50.0, 140.0, 90.0)
    );
    assert_eq!((line.highest_ask, line.lowest_bid), (5.0, 8.0));
    assert_eq!((deal.cost, deal.sale, deal.profit), (100.0, 340.0, 240.0));
    assert_eq!(deal.volume, 20.0);
}

#[test]
fn a_contract_that_lowers_the_profit_of_the_market_goods_is_not_bought() {
    // Its unit would take the bid of a market unit that earns more.
    let sells = vec![order(1, 1, 1, 5.0, 10)];
    let buys = vec![order(2, 1, 4, 20.0, 10)];
    let lots = vec![contract(7, 1, 10.0, vec![given(1, 1)])];
    let deal = &search(&with(world(&[]), sells, buys, lots), &params())[0];
    assert!(deal.lots.is_empty());
    assert_eq!(deal.profit, 150.0);
}

#[test]
fn contracts_that_pay_together_are_both_bought_and_one_that_leaves_another_short_is_not() {
    // Two contracts for the same 10 units of bids: the second is left out, since with it the first
    // would sell too little to pay.
    let buys = vec![order(1, 1, 4, 20.0, 15)];
    let lots = vec![
        contract(7, 1, 100.0, vec![given(1, 10)]),
        contract(8, 1, 60.0, vec![given(1, 10)]),
    ];
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &params())[0];
    let ids: Vec<i64> = deal.lots.iter().map(|lot| lot.contract_id).collect();
    assert_eq!(ids, [8], "the one that earns more alone");
    assert_eq!(deal.profit, 140.0);
    // With bids enough for both, both are bought.
    let buys = vec![order(1, 1, 4, 20.0, 20)];
    let lots = vec![
        contract(7, 1, 100.0, vec![given(1, 10)]),
        contract(8, 1, 60.0, vec![given(1, 10)]),
    ];
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &params())[0];
    let ids: Vec<i64> = deal.lots.iter().map(|lot| lot.contract_id).collect();
    assert_eq!(ids, [8, 7]);
    assert_eq!((deal.cost, deal.profit), (160.0, 240.0));
}

#[test]
fn the_flags_apply_to_a_contracts_items() {
    let mut new = order(1, 1, 4, 20.0, 10);
    new.issued = NOW;
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let setup = with(world(&[]), Vec::new(), vec![new], lots);
    let deal = &search(&setup, &params())[0];
    assert!(deal.lots[0].items[0].flags.new && deal.lots[0].flags.new && deal.flags.new);
    let hidden = Params {
        hide_flagged: true,
        ..params()
    };
    assert!(search(&setup, &hidden).is_empty());
}

#[test]
fn a_contract_alone_is_the_letter_c_and_no_flag_and_hide_flagged_keeps_the_deal() {
    let buys = vec![order(1, 1, 4, 20.0, 5), order(2, 1, 4, 19.0, 5)];
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let setup = with(world(&[]), Vec::new(), buys, lots);
    let hidden = Params {
        hide_flagged: true,
        ..params()
    };
    for params in [params(), hidden] {
        let deals = search(&setup, &params);
        assert_eq!(deals.len(), 1);
        assert_eq!(deals[0].letters(), "C");
        assert!(!deals[0].flags.any());
    }
    // Flags come first.
    let mut new = order(1, 1, 4, 20.0, 10);
    new.issued = NOW;
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let setup = with(world(&[]), Vec::new(), vec![new], lots);
    assert_eq!(search(&setup, &params())[0].letters(), "1NC");
}

#[test]
fn a_contract_and_another_place_with_the_same_bids_are_the_same_haul() {
    let one = Sold {
        order_id: 1,
        units: 10,
        price: 20.0,
    };
    let deal = |to: i64, profit: f64, bids: Vec<Sold>| Deal {
        from: Spot {
            system: 1,
            location: 60_000_001,
        },
        to: Spot {
            system: 4,
            location: to,
        },
        jumps: 3,
        cost: 100.0,
        sale: 200.0,
        profit,
        extra: Extra::default(),
        min_item_roi: 0.0,
        volume: 10.0,
        lines: Vec::new(),
        lots: vec![Lot {
            contract_id: 7,
            price: 100.0,
            title: None,
            issuer_id: None,
            expires: NOW,
            items: vec![LotItem {
                type_id: 1,
                units: 10,
                carried: 10,
                needed: 5,
                sale: 200.0,
                volume: Some(1.0),
                blueprint_copy: false,
                left: None,
                assembled: 0,
                bids,
                flags: Flags::default(),
            }],
            sale: 200.0,
            profit,
            volume: 10.0,
            viable: 5.0,
            total_volume: 10.0,
            flags: Flags::default(),
        }],
        assets: None,
        as_of: None,
        flags: Flags::default(),
        own_tax: None,
        others: Vec::new(),
    };
    let row = Row::new(deal(60_000_004, 100.0, vec![one]));
    assert_eq!(row.shared(&deal(60_004_004, 90.0, vec![one])), 1.0);
    assert!(row.is_same_haul(&deal(60_004_004, 90.0, vec![one])));
    // Half its units sell to another order: half its profit is shared.
    let other = Sold {
        order_id: 2,
        price: 15.0,
        units: 5,
    };
    let half = deal(60_004_004, 90.0, vec![Sold { units: 5, ..one }, other]);
    assert_eq!(row.shared(&half), 0.5);
    assert!(!row.is_same_haul(&half));
}

#[test]
fn units_of_one_type_in_several_records_of_a_contract_count_together() {
    let buys = vec![order(1, 1, 4, 20.0, 100)];
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 4), given(1, 6)])];
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &params())[0];
    assert_eq!(carried(&deal.lots[0]), [(1, 10, 5)]);
    assert_eq!(deal.profit, 100.0);
}

#[test]
fn at_most_most_lots_contracts_of_a_pair_are_tried_those_that_could_earn_the_most_first() {
    // Prices 1 to 21: the dearest earns the least.
    let buys = vec![order(1, 1, 4, 30.0, 100)];
    let lots = (1..=MOST_LOTS as i64 + 1)
        .map(|id| contract(id, 1, id as f64, vec![given(1, 1)]))
        .collect();
    let setup = with(world(&[]), Vec::new(), buys, lots);
    let deal = &search(&setup, &params())[0];
    let mut ids: Vec<i64> = deal.lots.iter().map(|lot| lot.contract_id).collect();
    ids.sort_unstable();
    assert_eq!(ids, (1..=MOST_LOTS as i64).collect::<Vec<_>>());
    // The bound adds the gains of those that could earn the most, not of any MOST_LOTS.
    let market = setup.market();
    let query = Query::default();
    let ends = Ends::find(&query, &setup.graph, &setup.statics);
    let index = Index::new(&market, &ends, &params());
    let pairs = index.pairs(&market, &query, &params());
    let bound = pairs.iter().map(|pair| pair.bound).fold(0.0, f64::max);
    assert!(deal.key(params().sort) <= bound, "{bound} below {deal:?}");
}

#[test]
fn a_contract_that_adds_nothing_to_the_profit_is_not_bought() {
    // A hold of 2 m³. Contract 7 earns 10 with a unit of type 1 beside the market unit of type 2
    // that earns 5. Contract 8 earns 5 with its own unit, but with 7 it takes the market unit's
    // place: the profit stays 15.
    let sells = vec![order(1, 2, 1, 10.0, 10)];
    let buys = vec![order(2, 2, 4, 15.0, 1), order(3, 1, 4, 20.0, 10)];
    let lots = vec![
        contract(7, 1, 10.0, vec![given(1, 1)]),
        contract(8, 1, 15.0, vec![given(1, 1)]),
    ];
    let deal = &search(&with(world(&[]), sells, buys, lots), &cargo(2.0))[0];
    let ids: Vec<i64> = deal.lots.iter().map(|lot| lot.contract_id).collect();
    assert_eq!(ids, [7]);
    assert_eq!(deal.lines.len(), 1);
    assert_eq!(deal.profit, 15.0);
}

#[test]
fn the_budget_left_for_market_goods_is_less_the_contracts_prices() {
    let sells = vec![order(1, 2, 1, 10.0, 20)];
    let buys = vec![order(2, 1, 4, 20.0, 10), order(3, 2, 4, 20.0, 20)];
    let lots = vec![contract(7, 1, 50.0, vec![given(1, 10)])];
    let within = Params {
        limits: Limits {
            budget: 150.0,
            ..params().limits
        },
        ..params()
    };
    let deal = &search(&with(world(&[]), sells, buys, lots), &within)[0];
    assert_eq!(deal.lots.len(), 1);
    assert_eq!(deal.lines[0].units, 10);
    assert_eq!((deal.cost, deal.profit), (150.0, 250.0));
}

#[test]
fn a_contract_that_does_not_pay_the_minimum_profit_itself_is_not_carried_by_market_goods() {
    // Its bound counts 10 units at the best bid, 15 after tax, which pays 100 and 30; it sells
    // 5 at 15 and 5 at 8 after tax, 115, which earns something but not 30.
    let sells = vec![order(1, 2, 1, 10.0, 10)];
    let buys = vec![
        order(2, 1, 4, 30.0, 5),
        order(3, 1, 4, 16.0, 5),
        order(4, 2, 4, 40.0, 10),
    ];
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let taxed = Params {
        tax: 0.5,
        min_profit: 30.0,
        ..params()
    };
    let deal = &search(&with(world(&[]), sells, buys, lots), &taxed)[0];
    assert!(deal.lots.is_empty(), "{:?}", deal.lots);
    assert_eq!(deal.profit, 100.0);
}

#[test]
fn items_left_behind_come_after_those_carried_those_with_a_bid_first_by_value_per_m3() {
    // A hold of 10 m³ takes type 1; types 6 and 5 have bids and no room, type 4 has no bid.
    let buys = vec![
        order(1, 1, 4, 10.0, 100),
        order(2, 5, 4, 2.0, 100),
        order(3, 6, 4, 3.0, 100),
        order(4, 7, 4, 4.0, 100),
        order(5, 7, 4, 1.0, 100),
    ];
    let items = vec![
        given(4, 1),
        given(5, 1),
        given(6, 1),
        given(7, 1),
        given(1, 10),
    ];
    let lots = vec![contract(7, 1, 50.0, items)];
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &cargo(10.0))[0];
    let types: Vec<i32> = deal.lots[0].items.iter().map(|item| item.type_id).collect();
    assert_eq!(types, [1, 7, 6, 5, 4]);
}

#[test]
fn an_item_left_behind_says_why_and_its_sale_is_0_with_no_sign() {
    use crate::deals::steady::BidFilter;
    // A hold of 10 m3 takes type 1 whole and 4 of 8 units of type 5, which has bids and no more
    // room. Type 6 has one bid, which the filter leaves out, type 4 has none, and 3 is a copy.
    let buys = vec![
        order(1, 1, 4, 10.0, 100),
        order(2, 1, 4, 10.0, 100),
        order(3, 5, 4, 2.0, 100),
        order(4, 5, 4, 2.0, 100),
        order(5, 6, 4, 3.0, 100),
        order(6, 3, 4, 1000.0, 5),
    ];
    let items = vec![copy(3), given(4, 1), given(5, 8), given(6, 1), given(1, 5)];
    let lots = vec![contract(7, 1, 30.0, items)];
    let params = Params {
        bids: BidFilter {
            min_bids: 2,
            ..BidFilter::default()
        },
        ..cargo(7.0)
    };
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &params)[0];
    let lot = &deal.lots[0];
    let found: Vec<(i32, u64, Option<Left>)> = lot
        .items
        .iter()
        .map(|item| (item.type_id, item.carried, item.left))
        .collect();
    let left = [
        Left::NoRoom,
        Left::NoBuyOrder,
        Left::NoBuyOrder,
        Left::BlueprintCopy,
    ];
    assert_eq!(
        found,
        [
            (1, 5, None),
            (5, 2, Some(left[0])),
            (3, 0, Some(left[3])),
            (4, 0, Some(left[2])),
            (6, 0, Some(left[1])),
        ]
    );
    for item in &lot.items {
        assert!(item.sale >= 0.0 && item.sale.is_sign_positive(), "{item:?}");
    }
    assert_eq!(
        lot.items
            .iter()
            .map(|item| item.usage_text())
            .collect::<Vec<_>>(),
        [
            "needed",
            "carried",
            "blueprint copy",
            "no buy order",
            "no buy order"
        ]
    );
    // None carried and all of it left: no room, where the bids are there.
    let buys = vec![order(1, 1, 4, 10.0, 100), order(2, 5, 4, 2.0, 100)];
    let lots = vec![contract(8, 1, 30.0, vec![given(5, 3), given(1, 5)])];
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &cargo(5.0))[0];
    let item = &deal.lots[0].items[1];
    assert_eq!(
        (item.type_id, item.carried, item.left),
        (5, 0, Some(Left::NoRoom))
    );
    assert_eq!(item.usage_text(), "no room");
}

const REPACKAGE: &str = "may be assembled: repackage at the source";

#[test]
fn a_ship_is_marked_and_counted_at_its_packaged_volume() {
    // Type 7 is a ship and 9 a T3 cruiser, of 50 m³ packaged, and type 1 is neither. The items
    // have only the fields ESI gives.
    let buys = vec![
        order(1, 7, 4, 500.0, 5),
        order(2, 9, 4, 500.0, 5),
        order(3, 1, 4, 10.0, 50),
    ];
    let found = |items: Vec<ContractItem>| {
        let lots = vec![contract(7, 1, 100.0, items)];
        let setup = with(
            world(&[(7, 50.0), (9, 50.0)]),
            Vec::new(),
            buys.clone(),
            lots,
        );
        search(&setup, &params())
    };
    for ship in [7, 9] {
        let deals = found(vec![given(ship, 1)]);
        let lot = &deals[0].lots[0];
        let item = &lot.items[0];
        assert_eq!((item.assembled, item.units, item.carried), (1, 1, 1));
        assert_eq!((item.volume, lot.volume), (Some(50.0), 50.0));
        assert_eq!(item.assembled_text(), Some(REPACKAGE));
    }
    // Other items are not marked, whatever their quantity.
    let deals = found(vec![given(1, 20)]);
    assert_eq!(deals[0].lots[0].items[0].assembled, 0);
    assert_eq!(deals[0].lots[0].items[0].assembled_text(), None);
    // Two records of a ship are one entry, all of it marked.
    let deals = found(vec![given(7, 1), given(7, 2)]);
    let item = &deals[0].lots[0].items[0];
    assert_eq!((item.units, item.assembled), (3, 3));
}

#[test]
fn a_rig_of_one_unit_beside_a_ship_is_taken_as_fitted_and_left_behind() {
    // 200 for type 1, 50 for the ship (7), 1000 for the rig (8), 50 for the T3 cruiser (9).
    let buys = vec![
        order(1, 1, 4, 20.0, 10),
        order(2, 7, 4, 50.0, 1),
        order(3, 8, 4, 1000.0, 2),
        order(4, 9, 4, 50.0, 1),
    ];
    let found = |price: f64, items: Vec<ContractItem>| {
        let lots = vec![contract(7, 1, price, items)];
        search(&with(world(&[]), Vec::new(), buys.clone(), lots), &params())
    };
    let base = || given(1, 10);
    // Fitted: worth 0, left behind with its reason, and the contract pays without it or not at all.
    let deals = found(200.0, vec![base(), given(7, 1), given(8, 1)]);
    let lot = &deals[0].lots[0];
    let rig = lot.items.iter().find(|item| item.type_id == 8).unwrap();
    assert_eq!(
        (rig.carried, rig.sale, rig.left, rig.assembled),
        (0, 0.0, Some(Left::RigLost), 0)
    );
    assert_eq!(
        rig.usage_text(),
        "rig, taken as fitted: lost when repackaged"
    );
    assert_eq!((lot.sale, lot.profit), (250.0, 50.0));
    assert!(rig.bids.is_empty() && lot.items.iter().any(|item| item.assembled == 1));
    assert!(found(400.0, vec![base(), given(7, 1), given(8, 1)]).is_empty());
    // Also with a T3 cruiser beside the ship.
    assert!(found(400.0, vec![base(), given(7, 1), given(9, 1), given(8, 1)]).is_empty());
    // Kept, and paid for by it: with only a T3 cruiser, a record of 2, and with no ship.
    let kept = [
        (vec![base(), given(9, 1), given(8, 1)], 1250.0),
        (vec![base(), given(7, 1), given(8, 2)], 2250.0),
        (vec![base(), given(8, 1)], 1200.0),
    ];
    for (items, sale) in kept {
        let deals = found(400.0, items.clone());
        let lot = &deals[0].lots[0];
        let rig = lot.items.iter().find(|item| item.type_id == 8).unwrap();
        assert_eq!((rig.carried, rig.left), (rig.units, None), "{items:?}");
        assert_eq!(lot.sale, sale, "{items:?}");
    }
    // A rig taken as fitted and one that is not, of the same type, are two entries.
    let items = vec![base(), given(7, 1), given(8, 1), given(8, 2)];
    let lot = &found(400.0, items)[0].lots[0];
    let mut rigs: Vec<_> = lot.items.iter().filter(|item| item.type_id == 8).collect();
    rigs.sort_by_key(|item| item.carried);
    let rigs: Vec<_> = rigs
        .iter()
        .map(|it| (it.units, it.carried, it.left))
        .collect();
    assert_eq!(rigs, [(1, 0, Some(Left::RigLost)), (2, 2, None)]);
    assert_eq!(lot.sale, 2250.0);
    // With no bid for the rig, the two entries are in one order, whichever the contract lists first.
    let no_bid: Vec<_> = buys.iter().filter(|it| it.type_id != 8).cloned().collect();
    for items in [
        vec![base(), given(7, 1), given(8, 1), given(8, 2)],
        vec![base(), given(7, 1), given(8, 2), given(8, 1)],
    ] {
        let lots = vec![contract(7, 1, 200.0, items)];
        let deals = search(
            &with(world(&[]), Vec::new(), no_bid.clone(), lots),
            &params(),
        );
        let rigs = deals[0].lots[0]
            .items
            .iter()
            .filter(|item| item.type_id == 8);
        let left: Vec<_> = rigs.map(|item| item.left).collect();
        assert_eq!(left, [Some(Left::NoBuyOrder), Some(Left::RigLost)]);
    }
}

#[test]
fn contract_238945311_as_esi_gave_it_marks_the_hulk_and_leaves_both_rigs_behind() {
    // The items of public contract 238945311, as ESI listed them on 2026-12-09, each with only
    // is_included, item_id, quantity, record_id and type_id: a Hulk (type 7, a ship), two records
    // of one Medium Core Defense Field Extender II (type 8, a rig), 3 Mining Laser Upgrade II
    // (1), 2 ORE Strip Miner (2), Acolyte II in records of 1 and 5 (3), and two shield modules
    // (4, 5). The types are the fixture's.
    let esi = |type_id, quantity| given(type_id, quantity);
    let items = vec![
        esi(7, 1),
        esi(8, 1),
        esi(8, 1),
        esi(1, 3),
        esi(2, 2),
        esi(3, 1),
        esi(3, 5),
        esi(4, 1),
        esi(5, 1),
    ];
    let buys: Vec<_> = (1..=8)
        .map(|type_id| order(i64::from(type_id), type_id, 4, 100.0, 10))
        .collect();
    let lots = vec![contract(238_945_311, 1, 500.0, items)];
    let deals = search(&with(world(&[]), Vec::new(), buys, lots), &params());
    let lot = &deals[0].lots[0];
    let entry = |type_id| lot.items.iter().find(|item| item.type_id == type_id);
    let hulk = entry(7).unwrap();
    assert_eq!(hulk.assembled_text(), Some(REPACKAGE));
    let rigs = entry(8).unwrap();
    assert_eq!((rigs.units, rigs.carried), (2, 0));
    assert_eq!(rigs.left, Some(Left::RigLost));
    assert_eq!(
        rigs.usage_text(),
        "rig, taken as fitted: lost when repackaged"
    );
    // The rest is carried and sold: 1 + 3 + 2 + 6 + 2 units at 100, and no rig.
    assert_eq!(lot.sale, 1400.0);
    assert!(
        lot.items
            .iter()
            .filter(|item| item.type_id != 8)
            .all(|item| item.left.is_none() && item.carried == item.units)
    );
    for other in [1, 2, 3, 4, 5] {
        assert_eq!(entry(other).unwrap().assembled_text(), None);
    }
}

#[test]
fn the_viable_volume_is_not_rounded_up_by_a_hair() {
    // 0.07 / 0.01 is 7.000000000000001 in floating point; 7 units of 0.01 pay 0.07.
    let buys = vec![order(1, 1, 4, 0.01, 100)];
    let lots = vec![contract(7, 1, 0.07, vec![given(1, 20)])];
    let deal = &search(&with(world(&[]), Vec::new(), buys, lots), &params())[0];
    assert_eq!(deal.lots[0].viable, 7.0);
}

#[test]
fn a_contract_sells_to_bids_below_the_market_ask_of_its_type() {
    // One unit for sale at 30 makes the type an offer; the contract's units cost nothing, so a bid
    // of 20 still earns.
    let sells = vec![order(1, 1, 1, 30.0, 1)];
    let buys = vec![order(2, 1, 4, 40.0, 1), order(3, 1, 4, 20.0, 10)];
    let lots = vec![contract(7, 1, 100.0, vec![given(1, 10)])];
    let deal = &search(&with(world(&[]), sells, buys, lots), &params())[0];
    let lot = &deal.lots[0];
    assert_eq!(sold(&lot.items[0].bids), [(2, 1), (3, 9)]);
    assert_eq!(lot.sale, 220.0);
}

#[test]
fn a_contract_is_kept_only_while_the_deal_meets_every_minimum() {
    // The market goods earn 100 on 100. Contract 7 earns 10 more on 1000, which leaves a return of
    // 0.1; contract 8 earns 30 on 10.
    let sells = vec![order(1, 1, 1, 10.0, 10)];
    let buys = vec![
        order(2, 1, 4, 20.0, 10),
        order(3, 2, 4, 1010.0, 1),
        order(4, 3, 4, 40.0, 1),
        order(5, 4, 4, 200.0, 1),
    ];
    let dear = contract(7, 1, 1000.0, vec![given(2, 1)]);
    let cheap = contract(8, 1, 10.0, vec![given(3, 1)]);
    let found = |lots: Vec<OpenContract>, params: &Params| {
        let setup = with(world(&[]), sells.clone(), buys.clone(), lots);
        let deals = search(&setup, params);
        let deal = deals.first()?;
        let ids = deal
            .lots
            .iter()
            .map(|lot| lot.contract_id)
            .collect::<Vec<_>>();
        Some((ids, deal.profit, deal.roi()))
    };
    let half = Params {
        min_roi: 0.5,
        ..params()
    };
    assert_eq!(found(vec![], &half), Some((vec![], 100.0, 1.0)));
    assert_eq!(
        found(vec![dear.clone()], &params()),
        Some((vec![7], 110.0, 0.1))
    );
    assert_eq!(found(vec![dear.clone()], &half), Some((vec![], 100.0, 1.0)));
    // The cheap one is kept, and the dear one, which would break the minimum, is not.
    let both = vec![dear.clone(), cheap.clone()];
    assert_eq!(found(both, &half).unwrap().0, [8]);
    // Market goods alone that do not meet the minimum profit can with a contract that pays it
    // itself: contract 9 earns 190 on 10.
    let more = Params {
        min_profit: 120.0,
        ..params()
    };
    let rich = contract(9, 1, 10.0, vec![given(4, 1)]);
    assert_eq!(found(vec![], &more), None);
    assert_eq!(found(vec![cheap, rich], &more).unwrap().0, [9]);
}

#[test]
fn where_the_contracts_taken_by_profit_miss_a_minimum_those_that_meet_it_are_taken() {
    // No market goods. Contract 7 earns 300 on 1000, a return of 0.3; contract 8 earns 240 on 100.
    // Both earn 540 on 1100, a return just below 0.5.
    let buys = vec![order(1, 5, 4, 1300.0, 1), order(2, 6, 4, 340.0, 1)];
    let lots = vec![
        contract(7, 1, 1000.0, vec![given(5, 1)]),
        contract(8, 1, 100.0, vec![given(6, 1)]),
    ];
    let setup = with(world(&[]), Vec::new(), buys, lots);
    let ids = |params: &Params| {
        let deals = search(&setup, params);
        let lots = deals.first().map(|deal| &deal.lots[..]).unwrap_or_default();
        lots.iter().map(|lot| lot.contract_id).collect::<Vec<_>>()
    };
    assert_eq!(ids(&params()), [7, 8]);
    let half = Params {
        min_roi: 0.5,
        ..params()
    };
    assert_eq!(ids(&half), [8]);
}

#[test]
fn a_contract_at_no_price_does_not_keep_the_search_from_stopping_early() {
    // Contract 7 gives one unit of type 1 for nothing, wanted in systems 3 and 4: a return without
    // end. Type 2 is bought in system 2 and sold in 3 and 4.
    let sells = vec![order(1, 2, 2, 10.0, 10)];
    let buys = vec![
        order(2, 1, 3, 20.0, 1),
        order(3, 1, 4, 20.0, 1),
        order(4, 2, 3, 15.0, 10),
        order(5, 2, 4, 15.0, 10),
    ];
    let lots = vec![contract(7, 1, 0.0, vec![given(1, 1)])];
    let setup = with(world(&[]), sells, buys, lots);
    let params = Params {
        sort: SortKey::Roi,
        depth: 1,
        ..params()
    };
    let query = Query::default();
    let ends = Ends::find(&query, &setup.graph, &setup.statics);
    let found = search_in_chunks(&setup.market(), &query, &ends, &params, 1);
    assert_eq!(found.deals.len(), 1);
    assert_eq!(found.deals[0].roi(), f64::INFINITY);
    // The two pairs without end come first; the next bound is finite, so their deals settle and
    // fill the one row.
    assert_eq!((found.filled, found.pairs), (2, 4));
}

/// Up to 7 contracts at random stations of `systems`, each of 1 to 3 items, some of them blueprint
/// copies, with prices from 5 to 300.
fn random_contracts(rng: &mut StdRng, systems: &[i32], stations: i64) -> Vec<OpenContract> {
    (0..rng.gen_range(0..8))
        .map(|id| {
            let system = systems[rng.gen_range(0..systems.len())];
            let items = (0..rng.gen_range(1..=3))
                .map(|_| ContractItem {
                    is_blueprint_copy: rng.gen_bool(0.1),
                    ..given(rng.gen_range(1..=5), rng.gen_range(1..=10))
                })
                .collect();
            let mut open = contract(id, system, rng.gen_range(5.0..300.0), items);
            let station = 60_000_000 + i64::from(system) + 1000 * rng.gen_range(0..stations);
            open.contract.start_location_id = Some(station);
            open
        })
        .collect()
}

/// The rows a search finds when it fills every pair, with nothing pruned.
fn unpruned(setup: &Setup, query: &Query, params: &Params) -> Vec<Deal> {
    let market = setup.market();
    let ends = Ends::find(query, &setup.graph, &setup.statics);
    let index = Index::new(&market, &ends, params);
    let mut best = Best::new(params);
    for pair in index.pairs(&market, query, params) {
        best.add(index.deals(&market, params, &pair, None).into_iter());
    }
    best.finish()
}

/// A row's places, profit, contracts, and character.
type RowKey = (Spot, Spot, u64, Vec<i64>, Option<u64>);

/// What rows are compared by: the places, the profit, the contracts bought, and whose assets are
/// carried (ADR 0037).
fn rows(deals: &[Deal]) -> Vec<RowKey> {
    let row = |deal: &Deal| {
        let lots = deal.lots.iter().map(|lot| lot.contract_id).collect();
        (
            deal.from,
            deal.to,
            deal.profit.to_bits(),
            lots,
            deal.character(),
        )
    };
    deals.iter().map(row).collect()
}

/// Up to 3 characters' assets, each of up to 5 types at random stations of `systems`, and now and
/// then at a structure, with the characters' names (ADR 0037).
fn random_assets(rng: &mut StdRng, setup: &mut Setup, systems: &[i32], stations: i64) {
    for character in 1..=rng.gen_range(0..=3_u64) {
        for _ in 0..rng.gen_range(1..=5) {
            let system = systems[rng.gen_range(0..systems.len())];
            let location = match rng.gen_bool(0.1) {
                true => FIRST_STRUCTURE_ID + i64::from(system),
                false => 60_000_000 + i64::from(system) + 1000 * rng.gen_range(0..stations),
            };
            let at = setup.snapshot.assets.entry(location).or_insert_with(|| {
                crate::market::snapshot::HeldAt {
                    system,
                    units: BTreeMap::new(),
                }
            });
            let units = at
                .units
                .entry((character, rng.gen_range(1..=5)))
                .or_default();
            *units += rng.gen_range(1..=30);
        }
        let name = format!("Pilot {character}");
        setup.snapshot.characters.insert(character, name);
    }
}

#[test]
fn the_bound_of_every_pair_holds_with_contracts_and_assets_and_pruning_changes_nothing() {
    let mut rng = StdRng::seed_from_u64(31);
    // The assets come from a generator of their own, so that the rest is drawn as before them.
    let mut assets_rng = StdRng::seed_from_u64(37);
    let (mut checked, mut with_lots, mut mixed, mut lost, mut repackaged) = (0, 0, 0, 0, 0);
    // Contracts bought with a least return of a unit, and deals with assets: all, those with a
    // contract too, and those of assets that cost nothing.
    let mut held = 0;
    let (mut with_assets, mut assets_and_lots, mut free) = (0, 0, 0);
    // Characters' fills that `held_pays` skipped.
    let mut skipped = 0;
    for round in 0..500 {
        let stations = rng.gen_range(1..=3);
        let (statics, systems) = random_world_of(&mut rng, stations);
        let mut sells = random_orders(&mut rng, &systems, 1, (10, 60));
        let mut buys = random_orders(&mut rng, &systems, 1000, (5, 50));
        spread(&mut rng, &mut sells, stations);
        spread(&mut rng, &mut buys, stations);
        let lots = random_contracts(&mut rng, &systems, stations);
        let mut setup = with(statics, sells, buys, lots);
        random_assets(&mut assets_rng, &mut setup, &systems, stations);
        let query = random_query(&mut rng);
        let mut params = random_params(&mut rng, round);
        if rng.gen_bool(0.3) {
            params.bids = random_filter(&mut rng);
        }
        params.hide_flagged = rng.gen_bool(0.2);
        params.assets = assets_rng.gen_bool(0.7);
        let market = setup.market();
        let ends = Ends::find(&query, &setup.graph, &setup.statics);
        let index = Index::new(&market, &ends, &params);
        let bounds: HashMap<(u32, u32), f64> = index
            .pairs(&market, &query, &params)
            .into_iter()
            .map(|pair| ((pair.source, pair.system), pair.bound))
            .collect();
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        for (source, at) in index.sources.iter().enumerate() {
            let distances = setup
                .graph
                .distances(&[at.number], query.route_security, limit);
            for &system in &ends.destinations {
                if distances[system] == UNREACHABLE {
                    continue;
                }
                let pair = Pair {
                    bound: f64::INFINITY,
                    source: source as u32,
                    system: system as u32,
                    jumps: distances[system],
                };
                let deals = index.deals(&market, &params, &pair, None);
                // Skipping the characters whose assets cannot earn there changes nothing: every
                // character filled gives the same deals.
                let lots = index.lots_at(&pair, &params);
                let mut every = index.deals_with(&market, &params, &pair, None, &lots, None);
                for held in &index.sources[source].held {
                    skipped += usize::from(!index.held_pays(held, system));
                    let found = index.deals_with(&market, &params, &pair, None, &lots, Some(held));
                    every.extend(found.into_iter().filter(|deal| deal.assets.is_some()));
                }
                assert_eq!(deals, every, "round {round}");
                for deal in deals {
                    checked += 1;
                    with_lots += usize::from(!deal.lots.is_empty());
                    mixed += usize::from(!deal.lots.is_empty() && !deal.lines.is_empty());
                    let items = || deal.lots.iter().flat_map(|lot| &lot.items);
                    // Each contract returns the least return of a unit as a whole (ADR 0035).
                    for lot in &deal.lots {
                        let earns = lot.profit / lot.price;
                        assert!(earns >= params.min_item_roi, "round {round}: {lot:?}");
                        held += usize::from(params.min_item_roi > 0.0);
                    }
                    // Each unit of an asset returns the least return too, and its deal is of one
                    // character, listed only with some of its assets (ADR 0037).
                    if let Some(assets) = &deal.assets {
                        assert!(params.assets && !assets.lines.is_empty(), "round {round}");
                        with_assets += 1;
                        assets_and_lots += usize::from(!deal.lots.is_empty());
                        for line in &assets.lines {
                            assert!(line.units > 0 && line.units <= line.held, "round {round}");
                            match line.cost > 0.0 {
                                true => {
                                    let earns = line.profit / line.cost;
                                    assert!(earns >= params.min_item_roi * (1.0 - 1e-9) - 1e-9);
                                }
                                false => free += 1,
                            }
                        }
                    }
                    lost += items().filter(|it| it.left == Some(Left::RigLost)).count();
                    repackaged += items().filter(|it| it.assembled > 0).count();
                    let bound = bounds.get(&(pair.source, pair.system));
                    let bound = bound.unwrap_or_else(|| panic!("round {round}: no pair"));
                    let key = deal.key(params.sort);
                    assert!(
                        key <= *bound * (1.0 + 1e-9) + 1e-9,
                        "round {round}: {key} over {bound} in {deal:?}"
                    );
                }
            }
        }
        let found = setup.search(&query, &params).deals;
        assert_eq!(
            rows(&found),
            rows(&unpruned(&setup, &query, &params)),
            "round {round}"
        );
        // A deal is found again between its two places, as a favorite is (ADR 0031), for its
        // character where it carries one's assets.
        for deal in &found {
            let pair = (deal.from, deal.to);
            let again = between_for(&market, &query, &params, pair, deal.character());
            let again = again.unwrap_or_else(|| panic!("round {round}: {deal:?}"));
            assert_eq!(
                rows(&[again]),
                rows(std::slice::from_ref(deal)),
                "round {round}"
            );
        }
    }
    println!(
        "{checked} deals, {with_lots} with contracts, {mixed} of them with market goods, {held} \
         contracts with a least return of a unit, {with_assets} with assets, {assets_and_lots} of \
         them with contracts, {free} asset lines at no cost, {skipped} characters' fills skipped"
    );
    assert!(skipped > 100, "{skipped}");
    assert!(with_lots > 300 && mixed > 100, "{with_lots} {mixed}");
    assert!(held > 100, "{held}");
    assert!(
        with_assets > 300 && assets_and_lots > 50 && free > 50,
        "{with_assets} {assets_and_lots} {free}"
    );
    // The assembled ships and the rigs taken as fitted are among them.
    assert!(lost > 3 && repackaged > 100, "{lost} {repackaged}");
}

#[test]
fn a_deal_with_contracts_that_fails_the_minimum_return_is_filled_again_with_their_choice_in_each_fill()
 {
    // At no tax: contract 7 costs 1,000 and its 10 units of type 1 sell for 1,200, 20% as a
    // whole; contract 8 costs 1,000 and its 10 of type 4 sell for 1,044.80, 4.48%. On the market,
    // 400 units of type 2 return 4.5% and 100 of type 3 6%.
    let sells = vec![order(1, 2, 1, 100.0, 400), order(2, 3, 1, 100.0, 100)];
    let buys = vec![
        order(11, 1, 4, 120.0, 10),
        order(12, 2, 4, 104.5, 400),
        order(13, 3, 4, 106.0, 100),
        order(14, 4, 4, 104.48, 10),
    ];
    let lots = vec![
        contract(7, 1, 1000.0, vec![given(1, 10)]),
        contract(8, 1, 1000.0, vec![given(4, 10)]),
    ];
    let setup = with(world(&[]), sells, buys, lots);
    let params = Params {
        min_profit: 40.0,
        min_roi: 0.07,
        min_item_roi: 0.04,
        ..params()
    };
    let deals = search(&setup, &params);
    assert_eq!(deals.len(), 1);
    let deal = &deals[0];
    // At 4.51%, the lowest hundredth of a percent above type 2's 4.5%: contract 7 and type 3, 800
    // on 11,000, 7.27%. Contract 8 is held to it as a whole, and left out, though with it the deal
    // would still meet the minimum return: 844.80 on 12,000, 7.04%.
    let lines: Vec<(i32, u64)> = deal.lines.iter().map(|l| (l.type_id, l.units)).collect();
    assert_eq!(lines, [(3, 100)]);
    let ids: Vec<i64> = deal.lots.iter().map(|lot| lot.contract_id).collect();
    assert_eq!(ids, [7]);
    assert_eq!((deal.profit, deal.cost), (800.0, 11_000.0));
    assert_eq!(deal.min_item_roi, 4.51 / 100.0);
    // Below 4.48%, contract 8 goes too: 2,644.80 on 52,000 at 4%, 5.09%, and the deal falls
    // short.
    let lifted = |least: f64| Params {
        min_item_roi: least,
        min_profit: f64::NEG_INFINITY,
        min_roi: f64::NEG_INFINITY,
        ..params
    };
    let spot = |system: i32| Spot {
        system,
        location: 60_000_000 + i64::from(system),
    };
    let low = between(
        &setup.market(),
        &Query::default(),
        &lifted(0.04),
        spot(1),
        spot(4),
    );
    let low = low.unwrap();
    let mut ids: Vec<i64> = low.lots.iter().map(|lot| lot.contract_id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [7, 8]);
    assert!((low.profit - 2644.8).abs() < 1e-6, "{}", low.profit);
    assert_eq!(low.cost, 52_000.0);
    // The deal listed is the fill under the least return it was found with, with no minimum
    // return. The minimum profit stays, since the volume of a contract that pays counts it.
    let found_with = Params {
        min_item_roi: 0.0451,
        min_roi: f64::NEG_INFINITY,
        ..params
    };
    let again = between(
        &setup.market(),
        &Query::default(),
        &found_with,
        spot(1),
        spot(4),
    );
    assert_eq!(again.as_ref(), Some(deal));
}
