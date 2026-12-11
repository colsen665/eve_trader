use super::*;
use crate::EsiConfig;
use crate::deals::steady::BidFilter;
use crate::deals::{Extra, Limits};
use crate::esi::cache::scratch_dir;
use crate::esi::markets::FIRST_STRUCTURE_ID;
use crate::esi::test_market::{TAKEN, TestMarket, order, statics, traded_statics};
use crate::graph::tests::world;
use crate::market::query::{Place, parse_floor, parse_security};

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
        sort: SortKey::Profit,
        depth: 10,
        hide_flagged: false,
        bids: BidFilter::default(),
        include_npc: false,
        market: true,
        assets: false,
    }
}

fn spread() -> Params {
    Params {
        bids: BidFilter {
            max_spread: Some(1000.0),
            ..BidFilter::default()
        },
        ..params()
    }
}

/// An engine on a market, with everything from system 1 to system 4 loaded.
async fn loaded(market: &TestMarket) -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    let query = Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        ..Query::default()
    };
    loaded_for(market, query).await
}

async fn loaded_for(market: &TestMarket, query: Query) -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    loaded_with(market, query, statics(), &STATIONS).await
}

async fn loaded_with(
    market: &TestMarket,
    query: Query,
    statics: StaticData,
    taxes: &'static [StationTax],
) -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        ..EsiConfig::default()
    }));
    let dir = scratch_dir("engine_names");
    let engine = Arc::new(Engine {
        taxes,
        ..Engine::new(statics, client, &dir)
    });
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Cached, |_| ())
        .await
        .unwrap();
    (engine, Arc::new(RwLock::new(loaded)))
}

fn first(engine: &Engine, loaded: &RwLock<Loaded>, params: &Params) -> Deal {
    let found = engine.search(&loaded.read().unwrap(), params, TAKEN);
    found.deals.into_iter().next().expect("a deal")
}

#[tokio::test]
async fn a_plan_that_allows_nothing_says_what_to_widen() {
    let market = TestMarket::start().await;
    let (engine, _) = loaded(&market).await;
    let query = Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        max_jumps: Some(2),
        ..Query::default()
    };
    assert!(engine.plan(&query, false).unwrap_err().contains("Widen"));
}

#[tokio::test]
async fn what_is_loaded_is_searched() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    assert_eq!(deal.profit, 80.0 * 10.0 + 40.0 * 5.0);
    assert_eq!((deal.jumps, deal.as_of), (3, Some(TAKEN)));
    let held = data.read().unwrap();
    assert!(held.books.iter().all(|book| book.orders.is_empty()));
    assert_eq!(held.taken(), Some((TAKEN, TAKEN)));
    assert_eq!(held.averages_error, None);
    assert_eq!(held.averages[&1], 20.0);
}

#[tokio::test]
async fn averages_that_fail_are_said_and_the_rest_is_kept() {
    let market = TestMarket::start().await;
    market.change(|state| state.refused.push("/markets/prices"));
    let (engine, data) = loaded(&market).await;
    let error = data.read().unwrap().averages_error.clone().unwrap();
    assert!(error.contains("cannot be flagged"), "{error}");
    assert_eq!(first(&engine, &data, &params()).lines.len(), 2);
}

#[tokio::test]
async fn a_recheck_fetches_only_the_items_of_the_deal_at_its_two_ends() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    let before = market.server.requests().len();
    let mut counts = Vec::new();
    let found = engine
        .recheck(&data, &params(), &deal, |done| counts.push(done))
        .await
        .unwrap();
    let mut targets = market.targets(before);
    targets.sort();
    assert_eq!(
        targets,
        [
            "/markets/1/orders/?order_type=sell&type_id=1&page=1",
            "/markets/1/orders/?order_type=sell&type_id=2&page=1",
            "/markets/2/orders/?order_type=buy&type_id=1&page=1",
            "/markets/2/orders/?order_type=buy&type_id=2&page=1",
        ]
    );
    assert_eq!(counts, [1, 2, 3, 4]);
    assert_eq!(found.deal, Some(deal), "nothing changed");
    assert!(found.problems.is_empty() && found.replaced);
    assert!(found.unreplaced.is_empty());
}

#[tokio::test]
async fn a_recheck_asks_esi_even_when_the_cache_is_current() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_revalidate");
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        cache_dir: Some(dir.clone()),
        cache_grace: std::time::Duration::from_secs(1_000_000),
        ..EsiConfig::default()
    }));
    let engine = Arc::new(Engine::new(statics(), client, &dir));
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let data = engine
        .load(query, plan, Freshness::Cached, |_| ())
        .await
        .unwrap();
    let data = Arc::new(RwLock::new(data));
    let deal = first(&engine, &data, &params());
    for _ in 0..2 {
        let before = market.server.requests().len();
        engine
            .recheck(&data, &params(), &deal, |_| ())
            .await
            .unwrap();
        assert_eq!(market.targets(before).len(), 4);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_recheck_also_fetches_the_sell_orders_a_filter_compares_with() {
    let market = TestMarket::start().await;
    market.change(|state| {
        state.orders.push((2, order(31, Side::Sell, 1, 4, 30.0, 5)));
    });
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    let listings = engine.listings(&deal, &spread());
    assert_eq!(listings.len(), 6);
    assert!(listings.contains(&(2, Side::Sell, 1)));
}

#[tokio::test]
async fn a_recheck_replaces_those_orders_and_fills_the_haul_again() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        // The sell order is dearer and another one is new. The buy order of item 2 is gone.
        state.orders[0].1.price = 12.0;
        state
            .orders
            .push((1, order(14, Side::Sell, 1, 1, 11.0, 10)));
        state.orders.retain(|(_, order)| order.order_id != 22);
    });
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    let after = found.deal.unwrap();
    assert_eq!(after.lines.len(), 1, "item 2 has no buyer");
    assert_eq!(after.cost, 10.0 * 11.0 + 70.0 * 12.0);
    assert_eq!(after.lines[0].highest_ask, 12.0);
    assert_eq!(after.as_of, Some(TAKEN + 300));
    // What was replaced is what the next search sees.
    assert_eq!(first(&engine, &data, &params()), after);
    assert_eq!(
        data.read().unwrap().taken(),
        Some((TAKEN, TAKEN + 300)),
        "the rest is as old as it was"
    );
}

#[tokio::test]
async fn a_haul_with_nothing_left_is_gone_and_one_below_the_minimum_is_not() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let strict = Params {
        min_profit: 900.0,
        min_roi: 0.5,
        ..params()
    };
    let deal = first(&engine, &data, &strict);
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 10.5;
        state.orders[4].1.price = 10.5;
    });
    let found = engine.recheck(&data, &strict, &deal, |_| ()).await.unwrap();
    assert_eq!(found.deal.unwrap().profit, 120.0 * 0.5);
    market.change(|state| {
        state.modified = Some(TAKEN + 600);
        state.orders[3].1.price = 9.0;
        state.orders[4].1.price = 10.0;
    });
    let found = engine.recheck(&data, &strict, &deal, |_| ()).await.unwrap();
    assert_eq!(found.deal, None);
    assert!(found.replaced);
}

#[tokio::test]
async fn a_recheck_holds_the_cargo_of_a_deal_filled_again_to_meet_the_minimum_return() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    // Item 1 returns 100% and item 2 50%: both make 1,000 on 1,200, 83%. Item 1 alone makes 800
    // on 800, so the deal is filled again under a least return of each unit above 50% (ADR 0035).
    let strict = Params {
        min_roi: 0.9,
        ..params()
    };
    let deal = first(&engine, &data, &strict);
    assert_eq!((deal.lines.len(), deal.profit), (1, 800.0));
    assert!(deal.min_item_roi > 0.5 && deal.min_item_roi <= 1.0);
    let found = engine.recheck(&data, &strict, &deal, |_| ()).await.unwrap();
    assert_eq!(
        found.deal,
        Some(deal.clone()),
        "not both items, 1,000 at 83%"
    );
    // Item 1 dearer: the haul re-checked is below the minimum return, and still item 1 alone.
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 11.0;
    });
    let found = engine.recheck(&data, &strict, &deal, |_| ()).await.unwrap();
    let now = found.deal.unwrap();
    assert_eq!((now.lines.len(), now.min_item_roi), (1, deal.min_item_roi));
    assert_eq!(now.profit, 80.0 * 9.0, "720 on 880, 82%");
    assert!(!now.meets_minimums(&strict));
}

#[tokio::test]
async fn a_haul_that_earns_less_than_its_extra_is_below_the_minimum_and_not_gone() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let extra = Params {
        extra: Extra {
            fixed: 100.0,
            per_jump: 0.0,
        },
        ..params()
    };
    let deal = first(&engine, &data, &extra);
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 10.5;
        state.orders[4].1.price = 10.5;
    });
    let found = engine.recheck(&data, &extra, &deal, |_| ()).await.unwrap();
    // 60 earned, less 100.
    let now = found.deal.expect("its figures");
    assert_eq!(now.profit, 120.0 * 0.5 - 100.0);
    assert!(!now.meets_minimums(&extra));
    assert_eq!(found.left_out, None);
}

#[tokio::test]
async fn a_listing_that_fails_keeps_its_older_orders_and_age() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
        state.orders[3].1.price = 19.0;
        state.refused.push("order_type=sell&type_id=1&");
    });
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.problems.len(), 1);
    assert_eq!(found.unreplaced, BTreeSet::from([1]));
    for part in ["T1", "sell", "R1", "refused"] {
        assert!(found.problems[0].contains(part), "{:?}", found.problems);
    }
    let after = found.deal.unwrap();
    assert_eq!(after.lines[0].highest_ask, 10.0, "the older sell order");
    assert_eq!(after.lines[0].lowest_bid, 19.0, "the newer buy order");
    assert_eq!(after.as_of, Some(TAKEN), "the oldest that is used");
    let held = data.read().unwrap();
    assert_eq!(held.snapshot.taken(1, Side::Sell, 1), Some(TAKEN));
    assert_eq!(held.snapshot.taken(2, Side::Buy, 1), Some(TAKEN + 300));
    assert_eq!(held.snapshot.taken(1, Side::Sell, 3), Some(TAKEN));
}

#[tokio::test]
async fn a_recheck_where_everything_fails_replaces_nothing() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    market.change(|state| state.refused.push("type_id"));
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert!(!found.replaced);
    assert_eq!(found.problems.len(), 4);
    assert_eq!(found.unreplaced, BTreeSet::from([1, 2]));
    assert_eq!(first(&engine, &data, &params()), deal);
}

#[tokio::test]
async fn an_answer_that_is_older_mixed_or_of_unknown_age_is_not_taken() {
    let older = |market: &TestMarket| market.change(|it| it.modified = Some(TAKEN - 1));
    let unknown = |market: &TestMarket| market.change(|it| it.modified = None);
    let mixed = |market: &TestMarket| {
        market.change(|state| {
            state.modified = Some(TAKEN + 300);
            state.mixed.push("type_id");
        });
    };
    type Case<'a> = (&'a dyn Fn(&TestMarket), &'a str);
    let cases: [Case; 3] = [
        (&older, "older than"),
        (&unknown, "without their age"),
        (&mixed, "different snapshots"),
    ];
    for (change, why) in cases {
        let market = TestMarket::start().await;
        let (engine, data) = loaded(&market).await;
        let deal = first(&engine, &data, &params());
        market.change(|state| state.orders[0].1.price = 12.0);
        change(&market);
        let found = engine
            .recheck(&data, &params(), &deal, |_| ())
            .await
            .unwrap();
        assert!(!found.replaced, "{why}");
        assert_eq!(found.problems.len(), 4, "{why}");
        assert!(found.problems[0].contains(why), "{:?}", found.problems);
        assert_eq!(found.deal, Some(deal), "{why}");
    }
}

#[tokio::test]
async fn the_same_age_is_taken() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert!(found.replaced);
}

#[tokio::test]
async fn structures_stay_left_out_of_a_recheck() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    market.change(|state| {
        let mut cheap = order(15, Side::Sell, 1, 1, 1.0, 100);
        cheap.location_id = FIRST_STRUCTURE_ID;
        state.orders.push((1, cheap));
        let mut dear = order(25, Side::Buy, 1, 4, 99.0, 100);
        dear.location_id = FIRST_STRUCTURE_ID;
        dear.range = crate::esi::markets::OrderRange::Region;
        state.orders.push((2, dear));
    });
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal, Some(deal));
}

#[tokio::test]
async fn only_what_is_missing_is_fetched_for_a_filter() {
    let market = TestMarket::start().await;
    market.change(|state| {
        state.orders.push((2, order(31, Side::Sell, 1, 4, 21.0, 5)));
        state.orders.push((2, order(32, Side::Sell, 2, 4, 30.0, 5)));
    });
    let (engine, data) = loaded(&market).await;
    let tight = Params {
        bids: BidFilter {
            max_spread: Some(10.0),
            ..BidFilter::default()
        },
        ..params()
    };
    let without = engine.search(&data.read().unwrap(), &tight, TAKEN);
    assert_eq!(without.deals, [], "no sell order to compare with");
    assert!(engine.missing(&data.read().unwrap(), false).is_empty());
    let missing = engine.missing(&data.read().unwrap(), true);
    assert_eq!(missing, [(2, Side::Sell)]);

    market.change(|state| state.modified = Some(TAKEN + 300));
    let before = market.server.requests().len();
    let mut steps = Vec::new();
    engine
        .extend(&data, &missing, |step| steps.push(step))
        .await
        .unwrap();
    assert_eq!(
        market.targets(before),
        ["/markets/2/orders/?order_type=sell&page=1"]
    );
    assert!(matches!(
        steps[0],
        Step::Scan(Progress::Counting { done: 1, total: 1 })
    ));
    assert!(engine.missing(&data.read().unwrap(), true).is_empty());
    let deal = first(&engine, &data, &tight);
    assert_eq!(deal.lines.len(), 1, "item 2 has too wide a spread");
    assert_eq!(deal.lines[0].type_id, 1);
    assert_eq!(deal.as_of, Some(TAKEN), "the older of what it uses");
    // What was there is still there, and the new sell orders are only compared with.
    assert_eq!(first(&engine, &data, &params()).profit, 1000.0);
    assert_eq!(data.read().unwrap().books.len(), 3);
}

#[tokio::test]
async fn a_book_that_failed_is_still_missing() {
    let market = TestMarket::start().await;
    market.change(|state| state.refused.push("/markets/2/orders/?order_type=buy"));
    let (engine, data) = loaded(&market).await;
    let missing = engine.missing(&data.read().unwrap(), false);
    assert_eq!(missing, [(2, Side::Buy)]);
    market.change(|state| state.refused.clear());
    engine.extend(&data, &missing, |_| ()).await.unwrap();
    assert_eq!(first(&engine, &data, &params()).profit, 1000.0);
    let books = data.read().unwrap().books.clone();
    assert_eq!(books.len(), 2, "replaced, and not listed twice");
    assert!(books.iter().all(|book| book.failed.is_empty()));
}

#[tokio::test]
async fn the_budget_is_that_of_the_order_requests() {
    let market = TestMarket::start().await;
    let (engine, _) = loaded(&market).await;
    let budget = engine.client.budget_of("markets/77/orders/").unwrap();
    assert_eq!((budget.remaining, budget.limit), (11_000, 12_000));
    assert_eq!(engine.client.budget_of("universe/names/"), None);
}

/// A market where each of items 1 and 2 has a second buy order, so neither is flagged for having
/// one, with the same loaded as above.
async fn two_bids_each() -> (TestMarket, Arc<Engine>, Arc<RwLock<Loaded>>, Deal) {
    let market = TestMarket::start().await;
    market.change(|state| {
        let second = [
            order(24, Side::Buy, 1, 4, 19.0, 80),
            order(25, Side::Buy, 2, 4, 14.0, 80),
        ];
        state.orders.extend(second.map(|order| (2, order)));
    });
    let (engine, data) = loaded(&market).await;
    let deal = first(&engine, &data, &params());
    (market, engine, data, deal)
}

/// Makes the buy orders of some items new, which is flagged.
fn make_new(market: &TestMarket, types: &[i32]) {
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        for (_, order) in &mut state.orders {
            if order.is_buy_order && types.contains(&order.type_id) {
                order.issued = unix_now();
            }
        }
    });
}

fn hiding() -> Params {
    Params {
        hide_flagged: true,
        ..params()
    }
}

fn skipping(params: Params, skip: usize) -> Params {
    let bids = BidFilter {
        skip,
        ..BidFilter::default()
    };
    Params { bids, ..params }
}

#[tokio::test]
async fn a_haul_that_the_flag_toggle_leaves_out_is_not_gone() {
    let (market, engine, data, deal) = two_bids_each().await;
    make_new(&market, &[1, 2]);
    let before = market.server.requests().len();
    let found = engine
        .recheck(&data, &hiding(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal, None);
    let left_out = found.left_out.unwrap();
    assert_eq!(left_out.by, Filter::FLAGS);
    assert_eq!(left_out.deal.profit, deal.profit);
    assert!(left_out.deal.flags.new);
    assert_eq!(market.targets(before).len(), 4, "nothing more is asked for");
    // Without the toggle it is an ordinary deal.
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert!(found.deal.is_some() && found.left_out.is_none());
}

/// `two_bids_each`, where the owner of every station demands items 1 and 2 and every buy order
/// lasts 365 days, so that each is an NPC's. The deal is the one found with them let in.
async fn npc_bids() -> (TestMarket, Arc<Engine>, Arc<RwLock<Loaded>>, Deal) {
    let market = TestMarket::start().await;
    market.change(|state| {
        let second = [
            order(24, Side::Buy, 1, 4, 19.0, 80),
            order(25, Side::Buy, 2, 4, 14.0, 80),
        ];
        state.orders.extend(second.map(|order| (2, order)));
        for (_, order) in &mut state.orders {
            if order.is_buy_order {
                order.duration = 365;
            }
        }
    });
    let query = Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        ..Query::default()
    };
    let statics = traded_statics(&[], &[1, 2]);
    let (engine, data) = loaded_with(&market, query, statics, &STATIONS).await;
    let deal = first(&engine, &data, &with_npcs());
    (market, engine, data, deal)
}

fn with_npcs() -> Params {
    Params {
        include_npc: true,
        ..params()
    }
}

#[tokio::test]
async fn a_haul_whose_buyers_are_npcs_is_not_gone_and_says_so() {
    let (market, engine, data, deal) = npc_bids().await;
    market.change(|state| state.modified = Some(TAKEN + 300));
    let before = market.server.requests().len();
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal, None, "NPC buy orders are left out");
    let left_out = found.left_out.unwrap();
    assert_eq!(left_out.by, Filter::NPC);
    assert_eq!(left_out.by.name(), "NPC buy orders left out (v)");
    assert_eq!(left_out.deal.profit, deal.profit);
    assert_eq!(
        market.targets(before).len(),
        4,
        "counted in memory, nothing more is asked for"
    );
    // With them let in it is an ordinary deal, and nothing is left out.
    let found = engine
        .recheck(&data, &with_npcs(), &deal, |_| ())
        .await
        .unwrap();
    assert!(found.deal.is_some() && found.left_out.is_none());
}

#[tokio::test]
async fn npc_buy_orders_are_named_with_the_others_only_when_the_haul_needs_them_lifted() {
    let (market, engine, data, deal) = npc_bids().await;
    // Flagged for being new as well: lifting either of the two alone leaves the haul out.
    make_new(&market, &[1, 2]);
    let found = engine
        .recheck(&data, &hiding(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal, None);
    let left_out = found.left_out.unwrap();
    assert_eq!(left_out.by, Filter::of(true, false, true));
    assert_eq!(left_out.by.name(), "flags (F) and NPC buy orders (v)");
    // With the NPC orders let in, the flags alone are named.
    let found = engine
        .recheck(
            &data,
            &Params {
                include_npc: true,
                ..hiding()
            },
            &deal,
            |_| (),
        )
        .await
        .unwrap();
    assert_eq!(found.left_out.unwrap().by, Filter::FLAGS);
}

#[tokio::test]
async fn what_is_left_out_is_counted_with_as_few_fills_as_the_causes_need() {
    use std::cell::Cell;
    let (_market, _engine, _data, deal) = npc_bids().await;
    let all = Params {
        hide_flagged: true,
        include_npc: false,
        ..skipping(params(), 1)
    };
    // Nothing applies, so nothing is filled.
    let none = Params {
        include_npc: true,
        ..params()
    };
    let fills = Cell::new(0);
    let counted = |lifted: &Params| {
        fills.set(fills.get() + 1);
        Some(Deal {
            profit: lifted.min_profit,
            ..deal.clone()
        })
    };
    assert_eq!(left_out(None, &none, &counted), None);
    assert_eq!(fills.get(), 0);
    // One applies, so one fill tells what it leaves out, and it is named without more.
    fills.set(0);
    let found = left_out(None, &params(), &counted).unwrap();
    assert_eq!((found.by, fills.get()), (Filter::NPC, 1));
    // All three apply, and any two lifted are enough: none is needed and none lifts it alone, so
    // all are named.
    let two = |lifted: &Params| {
        let count = usize::from(!lifted.hide_flagged)
            + usize::from(!lifted.bids.is_active())
            + usize::from(lifted.include_npc);
        (count >= 2).then(|| deal.clone())
    };
    assert_eq!(
        left_out(None, &all, &two).unwrap().by,
        Filter::of(true, true, true)
    );
    // Any one lifted is enough: each is named.
    let one = |lifted: &Params| {
        let count = usize::from(!lifted.hide_flagged)
            + usize::from(!lifted.bids.is_active())
            + usize::from(lifted.include_npc);
        (count >= 1).then(|| deal.clone())
    };
    assert_eq!(
        left_out(None, &all, &one).unwrap().by,
        Filter::of(true, true, true)
    );
}

#[tokio::test]
async fn a_haul_that_the_bid_filters_leave_out_is_not_gone() {
    let (market, engine, data, deal) = two_bids_each().await;
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| order.order_id < 24);
    });
    let params = skipping(params(), 1);
    let found = engine.recheck(&data, &params, &deal, |_| ()).await.unwrap();
    assert_eq!(found.deal, None);
    let left_out = found.left_out.unwrap();
    assert_eq!(left_out.by, Filter::BIDS);
    assert_eq!(left_out.deal.profit, 80.0 * 10.0 + 40.0 * 5.0);
}

#[tokio::test]
async fn a_haul_left_out_that_earns_less_than_its_extra_is_still_named_with_its_figures() {
    let (market, engine, data, deal) = two_bids_each().await;
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| order.order_id < 24);
    });
    let params = Params {
        extra: Extra {
            fixed: 1500.0,
            per_jump: 0.0,
        },
        ..skipping(params(), 1)
    };
    let found = engine.recheck(&data, &params, &deal, |_| ()).await.unwrap();
    assert_eq!(found.deal, None);
    let left_out = found.left_out.expect("left out, not gone");
    assert_eq!(left_out.by, Filter::BIDS);
    assert_eq!(left_out.deal.profit, 80.0 * 10.0 + 40.0 * 5.0 - 1500.0);
    assert!(!left_out.deal.meets_minimums(&params));
}

#[tokio::test]
async fn a_spread_that_leaves_a_haul_out_is_not_gone_either() {
    let (market, engine, data, deal) = two_bids_each().await;
    market.change(|state| {
        let sells = [
            order(31, Side::Sell, 1, 4, 90.0, 5),
            order(32, Side::Sell, 2, 4, 90.0, 5),
        ];
        state.orders.extend(sells.map(|order| (2, order)));
    });
    let mut params = spread();
    params.bids.max_spread = Some(10.0);
    let found = engine.recheck(&data, &params, &deal, |_| ()).await.unwrap();
    assert_eq!(found.deal, None);
    assert_eq!(found.left_out.unwrap().by, Filter::BIDS);
}

#[tokio::test]
async fn what_leaves_a_haul_out_is_told_apart_when_both_are_set() {
    let cases: [(&[i32], usize, i64, Filter); 4] = [
        // The toggle alone hides every bid, and of the two there are the filter skips one.
        (&[1, 2], 1, i64::MAX, Filter::FLAGS),
        // Nothing is flagged, and the filter skips both.
        (&[], 2, i64::MAX, Filter::BIDS),
        // Each of them leaves out everything.
        (&[1, 2], 2, i64::MAX, Filter::of(true, true, false)),
        // The toggle hides the first bids and the filter skips the only ones left. Either alone
        // would leave one.
        (&[1, 2], 1, 24, Filter::of(true, true, false)),
    ];
    for (types, skip, new_below, by) in cases {
        let (market, engine, data, deal) = two_bids_each().await;
        make_new(&market, types);
        market.change(|state| {
            state.modified = Some(TAKEN + 300);
            let old = |order: &&mut (i32, _)| {
                let order: &crate::esi::markets::MarketOrder = &order.1;
                order.order_id >= new_below
            };
            state
                .orders
                .iter_mut()
                .filter(old)
                .for_each(|it| it.1.issued = 0);
        });
        let params = skipping(hiding(), skip);
        let found = engine.recheck(&data, &params, &deal, |_| ()).await.unwrap();
        assert_eq!(found.deal, None, "{by:?}");
        let left_out = found.left_out.unwrap();
        assert_eq!(left_out.by, by, "{types:?} {skip}");
        assert_eq!(left_out.deal.profit, deal.profit, "without both of them");
    }
}

#[tokio::test]
async fn gone_means_gone_without_the_filters_too() {
    let (market, engine, data, deal) = two_bids_each().await;
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| !order.is_buy_order);
    });
    let params = skipping(hiding(), 1);
    let found = engine.recheck(&data, &params, &deal, |_| ()).await.unwrap();
    assert_eq!((found.deal, found.left_out), (None, None));
}

#[tokio::test]
async fn a_part_that_is_left_out_leaves_an_ordinary_deal() {
    let (market, engine, data, deal) = two_bids_each().await;
    make_new(&market, &[2]);
    let found = engine
        .recheck(&data, &hiding(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal.unwrap().lines.len(), 1);
    assert_eq!(found.left_out, None);
}

#[tokio::test]
async fn a_remainder_below_a_minimum_says_whether_the_filters_are_why() {
    let (market, engine, data, deal) = two_bids_each().await;
    make_new(&market, &[1]);
    // Item 2 alone is worth 40 at 15 and 10 at 14 against 10 a unit.
    let minimum = |min_profit| Params {
        min_profit,
        ..hiding()
    };
    let found = engine
        .recheck(&data, &minimum(240.0), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal.as_ref().unwrap().profit, 240.0);
    assert_eq!(found.left_out, None, "it meets the minimum");
    let found = engine
        .recheck(&data, &minimum(241.0), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal.as_ref().unwrap().profit, 240.0);
    let left_out = found.left_out.unwrap();
    assert_eq!(
        (left_out.by, left_out.deal.profit),
        (Filter::FLAGS, deal.profit)
    );
    let found = engine
        .recheck(&data, &minimum(1e6), &deal, |_| ())
        .await
        .unwrap();
    assert!(found.deal.is_some());
    assert_eq!(found.left_out, None, "it would not meet it without them");
    let without = Params {
        hide_flagged: false,
        ..minimum(1e6)
    };
    let found = engine
        .recheck(&data, &without, &deal, |_| ())
        .await
        .unwrap();
    assert!(found.deal.is_some() && found.left_out.is_none());
}

#[tokio::test]
async fn both_filters_are_named_for_a_minimum_that_needs_both_lifted() {
    let (market, engine, data, deal) = two_bids_each().await;
    make_new(&market, &[1]);
    let params = Params {
        min_profit: deal.profit,
        ..skipping(hiding(), 1)
    };
    let found = engine.recheck(&data, &params, &deal, |_| ()).await.unwrap();
    assert!(found.deal.is_some());
    assert_eq!(found.left_out.unwrap().by, Filter::of(true, true, false));
}

#[tokio::test]
async fn names_can_be_used_while_others_are_fetched() {
    let market = TestMarket::start().await;
    market.change(|state| state.names_delay = std::time::Duration::from_millis(200));
    let (shared, data) = loaded(&market).await;
    let deals = vec![first(&shared, &data, &params())];
    let dir = scratch_dir("engine_names_slow");
    let engine = Engine::new(statics(), shared.client.clone(), &dir);
    let engine = Arc::new(engine);
    assert!(engine.lacks_names(&deals));
    let asking = tokio::spawn({
        let (engine, deals) = (engine.clone(), deals.clone());
        async move { engine.fetch_names(&deals).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(engine.names.try_lock().is_ok());
    assert!(!asking.is_finished());
    assert!(asking.await.unwrap().is_ok());
    assert!(!engine.lacks_names(&deals));
    let _ = std::fs::remove_dir_all(dir);
}

/// Item 1 is bought in system 1 at 10, and wanted at the academy in Amarr, which is in system 8494
/// here, at 20.
async fn academy() -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    let market = TestMarket::start().await;
    market.change(|state| {
        state.orders.truncate(1);
        let buy = order(21, Side::Buy, 1, 8494, 20.0, 80);
        state.orders.push((2, buy));
    });
    let statics = world(&[(1, 0.9, 1), (8494, 0.6, 2)], &[(1, 8494)]);
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        ..EsiConfig::default()
    }));
    let dir = scratch_dir("engine_academy");
    let engine = Arc::new(Engine::new(statics, client, &dir));
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Cached, |_| ())
        .await
        .unwrap();
    (engine, Arc::new(RwLock::new(loaded)))
}

fn taxed() -> Params {
    Params {
        tax: 0.25,
        ..params()
    }
}

/// Station 60,000,004 has half of the usual tax, for good.
const FOR_GOOD: [StationTax; 1] = [StationTax {
    station: 60_000_004,
    share: 0.5,
    end: i64::MAX,
}];

/// The same until after the orders were taken, which is long over on the clock a re-check reads.
const ENDED: [StationTax; 1] = [StationTax {
    end: TAKEN + 1,
    ..FOR_GOOD[0]
}];

async fn half_tax(
    market: &TestMarket,
    taxes: &'static [StationTax],
) -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    let query = Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        ..Query::default()
    };
    loaded_with(market, query, statics(), taxes).await
}

#[tokio::test]
async fn the_known_stations_have_their_tax_at_the_time_of_the_search_and_the_report_says_so() {
    let (engine, data) = academy().await;
    let held = data.read().unwrap();
    let report = |now| {
        let found = engine.search(&held, &taxed(), now);
        assert_eq!(found.deals.len(), 1);
        let options = crate::options::Options {
            query: held.query.clone(),
            params: taxed(),
        };
        let names = engine.names.lock().unwrap();
        let text = crate::report::Report {
            found: &found,
            options: &options,
            books: &held.books,
            statics: &engine.statics,
            graph: &engine.graph,
            names: &names,
            now,
        }
        .text();
        (found.deals[0].profit, text)
    };
    // It sells for 1,600 and costs 800. 12.5% of the sale is 200, and 25% is 400.
    let end = STATIONS[0].end;
    let (profit, text) = report(end - 1);
    assert_eq!(profit, 600.0);
    let line = "\n   sales tax 12.5% instead of 25% before 2027-05-10, unverified\n";
    assert!(text.contains(line), "{text}");
    let (profit, text) = report(end);
    assert_eq!(profit, 400.0);
    assert!(!text.contains("tax"), "{text}");
}

#[tokio::test]
async fn the_report_says_of_another_place_that_its_tax_is_its_own() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let held = data.read().unwrap();
    let mut found = engine.search(&held, &taxed(), TAKEN);
    let deal = &mut found.deals[0];
    let other = |own_tax| crate::deals::Other {
        to: deal.from,
        jumps: 7,
        profit: 5e6,
        own_tax,
    };
    let tax = deal.own_tax.map(|tax| crate::deals::tax::OwnTax {
        end: STATIONS[0].end,
        ..tax
    });
    deal.others = vec![other(tax), other(None)];
    deal.own_tax = None;
    let options = crate::options::Options {
        query: held.query.clone(),
        params: taxed(),
    };
    let names = engine.names.lock().unwrap();
    let text = crate::report::Report {
        found: &found,
        options: &options,
        books: &held.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now: TAKEN,
    }
    .text();
    let place = "   or to S1 (station 60000001) in 7 jumps, profit 5.00M\n";
    let tax = "      with sales tax 12.5% instead of 25% before 2027-05-10, unverified\n";
    assert!(text.contains(&format!("{place}{tax}{place}\n")), "{text}");
    assert_eq!(text.matches("sales tax").count(), 1, "{text}");
}

#[tokio::test]
async fn the_report_gives_the_cost_with_the_extra_and_each_part() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let held = data.read().unwrap();
    let report = |extra| {
        let params = Params { extra, ..taxed() };
        let found = engine.search(&held, &params, TAKEN);
        let options = crate::options::Options {
            query: held.query.clone(),
            params,
        };
        let names = engine.names.lock().unwrap();
        let text = crate::report::Report {
            found: &found,
            options: &options,
            books: &held.books,
            statics: &engine.statics,
            graph: &engine.graph,
            names: &names,
            now: TAKEN,
        }
        .text();
        (found.deals[0].clone(), text)
    };
    let (plain, text) = report(Extra::default());
    assert!(!text.contains("extra"), "{text}");
    let (deal, text) = report(Extra {
        fixed: 30.0,
        per_jump: 7.0,
    });
    let jumps = f64::from(deal.jumps);
    assert!(deal.jumps > 0);
    assert_eq!(deal.cost, plain.cost);
    assert_eq!(deal.profit, plain.profit - 30.0 - 7.0 * jumps);
    let short = crate::format::short;
    let figures = format!(
        "   profit {} ({} per jump), cost {}, ROI",
        short(deal.profit),
        short(deal.per_jump()),
        short(plain.cost + 30.0 + 7.0 * jumps)
    );
    let parts = format!(
        "   goods {}, fixed extra 30.00, per-jump extra {}\n",
        short(plain.cost),
        short(7.0 * jumps)
    );
    assert!(text.contains(&figures), "{text}");
    assert!(text.contains(&parts), "{text}");
}

#[tokio::test]
async fn the_report_names_the_least_return_of_a_unit_when_it_is_set() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let held = data.read().unwrap();
    let report = |least: f64| {
        let params = Params {
            min_item_roi: least,
            ..taxed()
        };
        let found = engine.search(&held, &params, TAKEN);
        let options = crate::options::Options {
            query: held.query.clone(),
            params,
        };
        let names = engine.names.lock().unwrap();
        crate::report::Report {
            found: &found,
            options: &options,
            books: &held.books,
            statics: &engine.statics,
            graph: &engine.graph,
            names: &names,
            now: TAKEN,
        }
        .text()
    };
    let plain = report(0.0);
    assert!(!plain.contains("Each unit"), "{plain}");
    let said =
        "Each unit carried returns at least 0.3% after tax, and each contract as a whole.\n\n";
    let set = report(0.003);
    assert!(set.starts_with(said), "{set}");
    // 0.051% read as a share, multiplied back, is 0.05099999999999999 before it is rounded.
    let set = report(0.051 / 100.0);
    assert!(
        set.starts_with("Each unit carried returns at least 0.051% "),
        "{set}"
    );
    assert!(report(0.5).starts_with("Each unit carried returns at least 50% after tax"));
}

#[tokio::test]
async fn the_report_says_the_least_return_a_deal_was_filled_again_under() {
    let market = TestMarket::start().await;
    let (engine, data) = loaded(&market).await;
    let held = data.read().unwrap();
    let report = |min_roi: f64| {
        let params = Params {
            min_roi,
            ..params()
        };
        let found = engine.search(&held, &params, TAKEN);
        let options = crate::options::Options {
            query: held.query.clone(),
            params,
        };
        let names = engine.names.lock().unwrap();
        let text = crate::report::Report {
            found: &found,
            options: &options,
            books: &held.books,
            statics: &engine.statics,
            graph: &engine.graph,
            names: &names,
            now: TAKEN,
        }
        .text();
        (text, found.deals[0].min_item_roi)
    };
    // Both items make 83%; item 1 alone 100%.
    let (text, found_with) = report(0.9);
    let said = format!(
        "\n   min item ROI raised to {}% to meet min ROI\n",
        crate::report::share_percent(found_with)
    );
    assert!(found_with > 0.5, "{found_with}");
    assert!(text.contains(&said), "{text}");
    let (text, _) = report(0.8);
    assert!(!text.contains("raised"), "{text}");
}

#[tokio::test]
async fn the_report_cleans_the_names_of_places_of_control_characters() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let held = data.read().unwrap();
    let found = engine.search(&held, &taxed(), TAKEN);
    let store = Arc::new(crate::text_store::MemoryTextStore::default());
    let name = "S\u{1b}[2J\u{9b}1";
    let file = format!(
        r#"{{"{}":{}}}"#,
        found.deals[0].from.location,
        serde_json::json!(name)
    );
    crate::text_store::TextStore::set(&*store, "station_names.json", &file).unwrap();
    let names = crate::names::StationNames::load_from(store);
    let options = crate::options::Options {
        query: held.query.clone(),
        params: taxed(),
    };
    let text = crate::report::Report {
        found: &found,
        options: &options,
        books: &held.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now: TAKEN,
    }
    .text();
    assert!(text.contains("S\u{fffd}[2J\u{fffd}1"), "{text}");
    assert!(
        !text.contains('\u{1b}') && !text.contains('\u{9b}'),
        "{text}"
    );
}

#[tokio::test]
async fn a_recheck_takes_the_tax_of_the_place() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let deal = first(&engine, &data, &taxed());
    assert_eq!(deal.profit, (80.0 * 20.0 + 40.0 * 15.0) * 0.875 - 1200.0);
    let found = engine
        .recheck(&data, &taxed(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.deal, Some(deal), "nothing changed");
}

#[tokio::test]
async fn a_recheck_after_the_end_of_a_tax_takes_the_usual_one() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &ENDED).await;
    let deal = first(&engine, &data, &taxed());
    assert!(deal.own_tax.is_some());
    let found = engine
        .recheck(&data, &taxed(), &deal, |_| ())
        .await
        .unwrap();
    let after = found.deal.unwrap();
    assert_eq!(after.own_tax, None);
    assert_eq!(after.profit, (80.0 * 20.0 + 40.0 * 15.0) * 0.75 - 1200.0);
    let changes = crate::deals::change::changes(&deal, Some(&after));
    assert_eq!(changes.len(), 2, "both items earn less");
}

#[tokio::test]
async fn what_is_left_out_is_told_with_the_tax_of_the_place() {
    // At the usual tax the bids earn nothing, and they are all that the skip leaves out.
    let market = TestMarket::start().await;
    market.change(|state| {
        state.orders[3].1.price = 12.0;
        state.orders[4].1.price = 12.0;
    });
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let deal = first(&engine, &data, &taxed());
    assert_eq!(deal.profit, 120.0 * 0.5);
    let skip = skipping(taxed(), 1);
    let found = engine.recheck(&data, &skip, &deal, |_| ()).await.unwrap();
    assert_eq!(found.deal, None);
    let left_out = found.left_out.expect("still profitable without the filter");
    assert_eq!((left_out.by, left_out.deal), (Filter::BIDS, deal));
    let (engine, data) = half_tax(&market, &ENDED).await;
    let deal = first(&engine, &data, &taxed());
    let found = engine.recheck(&data, &skip, &deal, |_| ()).await.unwrap();
    assert_eq!((found.deal, found.left_out), (None, None), "it is gone");
}

// Items of interest (ADR 0015).

/// An engine of its own, with its data under `dir`, and everything of the market loaded.
async fn everything(market: &TestMarket, dir: &Path) -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        cache_dir: Some(dir.join("cache")),
        ..EsiConfig::default()
    }));
    let engine = Arc::new(Engine::new(statics(), client, &dir.join("data")));
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Cached, |_| ())
        .await
        .unwrap();
    (engine, Arc::new(RwLock::new(loaded)))
}

fn per_jumps(scored: &Scored) -> Vec<(i32, i32, i32, f64)> {
    let pairs = scored.items.iter().flat_map(|(type_id, pairs)| {
        pairs
            .iter()
            .map(move |paid| (*type_id, paid.from, paid.to, paid.per_jump))
    });
    pairs.collect()
}

#[tokio::test]
async fn each_item_is_scored_alone_without_the_minimums() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score");
    let (engine, data) = everything(&market, &dir).await;
    let strict = Params {
        min_profit: 1e9,
        ..params()
    };
    let scored = engine.score(&data.read().unwrap(), &strict, TAKEN + 60);
    assert_eq!(scored.class, 9, "1,000 m3");
    // Item 1 earns 80 x 10 in 3 jumps, item 2 40 x 5 in 3, and item 3 20 x 4 in 1.
    assert_eq!(
        per_jumps(&scored),
        [
            (1, 1, 2, 800.0 / 3.0),
            (2, 1, 2, 200.0 / 3.0),
            (3, 1, 1, 80.0)
        ]
    );
    assert!(scored.items.values().flatten().all(|paid| paid.at == TAKEN));
    assert_eq!(scored.covered.len(), 4);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_item_is_scored_net_of_the_extra_costs() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_extra");
    let (engine, data) = everything(&market, &dir).await;
    let score = |fixed, per_jump| {
        let params = Params {
            extra: Extra { fixed, per_jump },
            ..params()
        };
        per_jumps(&engine.score(&data.read().unwrap(), &params, TAKEN))
    };
    // 800 and 200 in 3 jumps, and 80 in 1, less 50 and 20 a jump.
    assert_eq!(
        score(50.0, 20.0),
        [(1, 1, 2, 230.0), (2, 1, 2, 30.0), (3, 1, 1, 10.0)]
    );
    // An item that earns less than its extra is not scored.
    assert_eq!(
        score(70.0, 20.0),
        [(1, 1, 2, 670.0 / 3.0), (2, 1, 2, 70.0 / 3.0)]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_item_is_scored_with_the_least_return_of_a_unit() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_least");
    let (engine, data) = everything(&market, &dir).await;
    let score = |least| {
        let params = Params {
            min_item_roi: least,
            ..params()
        };
        per_jumps(&engine.score(&data.read().unwrap(), &params, TAKEN))
    };
    // Each unit bought at 10 returns 100% sold at 20 (item 1), 50% at 15 (item 2), and 40% at 14
    // (item 3). An item whose units return less than the least is part of no cargo (ADR 0035).
    assert_eq!(
        score(0.45),
        [(1, 1, 2, 800.0 / 3.0), (2, 1, 2, 200.0 / 3.0)]
    );
    assert_eq!(score(0.5), [(1, 1, 2, 800.0 / 3.0), (2, 1, 2, 200.0 / 3.0)]);
    assert_eq!(score(0.6), [(1, 1, 2, 800.0 / 3.0)]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_book_that_failed_is_not_scored_and_its_pairs_are_kept() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_failed");
    let (engine, data) = everything(&market, &dir).await;
    engine.rescore(&data.read().unwrap(), &params(), TAKEN);
    market.change(|state| {
        state.refused.push("/markets/2/orders/?order_type=buy");
        state.orders[5].1.price = 10.5;
    });
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Revalidate, |_| ())
        .await
        .unwrap();
    let scored = engine.score(&loaded, &params(), TAKEN);
    assert!(!scored.covered.contains(&(2, Side::Buy)));
    assert_eq!(
        per_jumps(&scored),
        [(3, 1, 1, 10.0)],
        "only within region 1"
    );
    let (said, problem) = engine.rescore(&loaded, &params(), TAKEN);
    assert!(!problem, "{said}");
    assert_eq!(
        said,
        "1 item paid alone in the hold. 3 are of interest for holds of 512 to 1,023 m3"
    );
    let top = engine.interest.lock().unwrap().top(9, TAKEN);
    let order: Vec<(i32, f64)> = top
        .iter()
        .map(|item| (item.type_id, item.pairs[0].per_jump))
        .collect();
    assert_eq!(order, [(1, 800.0 / 3.0), (2, 200.0 / 3.0), (3, 10.0)]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_item_is_scored_on_its_three_best_pairs_by_profit_per_jump() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_best");
    // Item 3 is also sold in system 2, and wanted in systems 3 and 4.
    market.change(|state| {
        state
            .orders
            .push((1, order(31, Side::Sell, 3, 2, 11.0, 20)));
        state.orders.push((1, order(32, Side::Buy, 3, 3, 16.0, 20)));
        state.orders.push((2, order(33, Side::Buy, 3, 4, 20.0, 20)));
    });
    let (engine, data) = everything(&market, &dir).await;
    // By profit, the best would be from system 1 to 4, 200 in 3 jumps.
    let scored = engine.score(&data.read().unwrap(), &params(), TAKEN);
    let pairs: Vec<(i32, i32, f64)> = scored.items[&3]
        .iter()
        .map(|paid| (paid.from, paid.to, paid.per_jump))
        .collect();
    assert_eq!(pairs, [(1, 1, 100.0), (1, 2, 90.0), (1, 1, 80.0)]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_book_with_a_page_that_failed_is_not_covered() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_page");
    // Region 2's buy orders have two pages, and the second fails.
    market.change(|state| {
        state.mixed.push("/markets/2/orders/?order_type=buy");
        state
            .refused
            .push("/markets/2/orders/?order_type=buy&page=2");
    });
    let (engine, data) = everything(&market, &dir).await;
    let held = data.read().unwrap();
    let book = held
        .books
        .iter()
        .find(|book| (book.region, book.side) == (2, Side::Buy));
    let book = book.unwrap();
    assert!(!book.is_missing() && book.failed.len() == 1);
    let scored = engine.score(&held, &params(), TAKEN);
    assert!(!scored.covered.contains(&(2, Side::Buy)));
    assert_eq!(per_jumps(&scored), [(3, 1, 1, 80.0)]);
    let _ = std::fs::remove_dir_all(dir);
}

/// A kept pair as its two systems and its profit per jump.
type Kept = (i32, i32, f64);

/// What is kept for holds of 1,000 m3: each item's pairs.
fn kept(engine: &Engine) -> Vec<(i32, Vec<Kept>)> {
    let top = engine.interest.lock().unwrap().top(9, TAKEN);
    let pairs = |item: &crate::interest::Item| -> Vec<Kept> {
        let pairs = item.pairs.iter();
        pairs
            .map(|p| (p.from_system, p.to_system, p.per_jump))
            .collect()
    };
    let mut kept: Vec<_> = top.iter().map(|item| (item.type_id, pairs(item))).collect();
    kept.sort_by_key(|(type_id, _)| *type_id);
    kept
}

async fn rescan(engine: &Engine, query: Query) -> (String, bool) {
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Revalidate, |_| ())
        .await
        .unwrap();
    engine.rescore(&loaded, &params(), TAKEN)
}

#[tokio::test]
async fn a_narrower_scan_keeps_the_pairs_it_could_not_reach_in_the_same_regions() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_narrower");
    let (engine, data) = everything(&market, &dir).await;
    engine.rescore(&data.read().unwrap(), &params(), TAKEN);
    let before = kept(&engine);
    assert_eq!(
        before,
        [
            (1, vec![(1, 4, 800.0 / 3.0)]),
            (2, vec![(1, 4, 200.0 / 3.0)]),
            (3, vec![(1, 2, 80.0)])
        ]
    );
    // None of them pays any more.
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        for (_, order) in &mut state.orders {
            if order.is_buy_order {
                order.price = 9.0;
            }
        }
    });
    // Every book is fetched, and no pair is within reach of these settings.
    let narrower = [
        Query {
            max_jumps: Some(0),
            ..Query::default()
        },
        Query {
            from: Place::System(2).into(),
            ..Query::default()
        },
        Query {
            to: Place::System(3).into(),
            ..Query::default()
        },
        Query {
            to_security: parse_security("0.7").unwrap(),
            ..Query::default()
        },
        Query {
            from_security: parse_security("0.7").unwrap(),
            ..Query::default()
        },
    ];
    for query in narrower {
        let (said, problem) = rescan(&engine, query.clone()).await;
        assert!(!problem, "{said}");
        assert_eq!(kept(&engine), before, "{query:?}");
    }
    // Above 0.7 on the way, system 3 cannot be passed, so 1 to 4 is out of reach. Item 3's pair is
    // next door, and no longer pays.
    let safer = Query {
        route_security: parse_floor("0.8").unwrap(),
        ..Query::default()
    };
    rescan(&engine, safer).await;
    assert_eq!(kept(&engine), before[..2]);
    // Within 3 jumps, the others are reached too.
    let three = Query {
        max_jumps: Some(3),
        ..Query::default()
    };
    rescan(&engine, three).await;
    assert_eq!(kept(&engine), []);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_narrower_scan_replaces_a_pair_it_reaches() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_reached");
    let (engine, data) = everything(&market, &dir).await;
    engine.rescore(&data.read().unwrap(), &params(), TAKEN);
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 13.0;
        state.orders[5].1.price = 9.0;
    });
    let query = Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        ..Query::default()
    };
    rescan(&engine, query).await;
    // Item 1 earns 80 x 3 now, and item 3's pair, which it could not reach, is kept.
    assert_eq!(
        kept(&engine),
        [
            (1, vec![(1, 4, 80.0)]),
            (2, vec![(1, 4, 200.0 / 3.0)]),
            (3, vec![(1, 2, 80.0)])
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_pair_is_kept_with_its_systems_and_whether_a_structure_is_at_either_end() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_structure_ends");
    // Item 5 is sold in a structure, and item 6 is wanted in one.
    market.change(|state| {
        let mut sold = order(51, Side::Sell, 5, 1, 10.0, 10);
        sold.location_id = FIRST_STRUCTURE_ID + 1;
        state.orders.push((1, sold));
        state.orders.push((1, order(52, Side::Buy, 5, 2, 20.0, 10)));
        state
            .orders
            .push((1, order(61, Side::Sell, 6, 1, 10.0, 10)));
        let mut wanted = order(62, Side::Buy, 6, 2, 20.0, 10);
        wanted.location_id = FIRST_STRUCTURE_ID + 2;
        state.orders.push((1, wanted));
    });
    let (engine, _) = everything(&market, &dir).await;
    let query = Query {
        structures: true,
        ..Query::default()
    };
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Cached, |_| ())
        .await
        .unwrap();
    let scored = engine.score(&loaded, &params(), TAKEN);
    let ends = |type_id: i32| -> Vec<(i32, i32, bool)> {
        let pairs = scored.items[&type_id].iter();
        pairs
            .map(|p| (p.from_system, p.to_system, p.structure))
            .collect()
    };
    assert_eq!(ends(5), [(1, 2, true)]);
    assert_eq!(ends(6), [(1, 2, true)]);
    assert_eq!(ends(3), [(1, 2, false)]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_pair_with_a_structure_is_covered_only_by_a_scan_with_structures() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_structures");
    let (engine, data) = everything(&market, &dir).await;
    let scored = engine.score(&data.read().unwrap(), &params(), TAKEN);
    let mut covers = engine.coverage(&scored);
    let pair = Paid {
        from: 1,
        to: 2,
        from_system: 1,
        to_system: 4,
        structure: false,
        per_jump: 1.0,
        at: TAKEN,
    };
    assert!(covers(&pair));
    assert!(!covers(&Paid {
        structure: true,
        ..pair
    }));
    assert!(!covers(&Paid {
        from_system: 99,
        ..pair
    }));
    let with = Scored {
        query: Query {
            structures: true,
            ..scored.query.clone()
        },
        ..scored.clone()
    };
    assert!(engine.coverage(&with)(&Paid {
        structure: true,
        ..pair
    }));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_scan_where_every_book_failed_changes_nothing() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_nothing");
    let (engine, data) = everything(&market, &dir).await;
    engine.rescore(&data.read().unwrap(), &params(), TAKEN);
    market.change(|state| state.refused.push("/orders/"));
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Revalidate, |_| ())
        .await
        .unwrap();
    let (said, problem) = engine.rescore(&loaded, &params(), TAKEN);
    assert!(problem && said.contains("as they were"), "{said}");
    assert_eq!(engine.interest_types(1000.0), BTreeSet::from([1, 2, 3]));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn scores_are_kept_for_the_next_run() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_kept");
    let (engine, data) = everything(&market, &dir).await;
    assert!(engine.interest_types(1000.0).is_empty());
    let (said, problem) = engine.rescore(&data.read().unwrap(), &params(), TAKEN);
    assert!(!problem, "{said}");
    assert_eq!(
        said,
        "3 items paid alone in the hold. 3 are of interest for holds of 512 to 1,023 m3"
    );
    let (again, _) = everything(&market, &dir).await;
    assert_eq!(again.interest_types(1000.0), BTreeSet::from([1, 2, 3]));
    assert_eq!(
        again.interest_types(2000.0),
        BTreeSet::new(),
        "another class"
    );
    assert_eq!(again.interest_types(1023.0), BTreeSet::from([1, 2, 3]));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_damaged_file_is_said_until_a_scan_replaces_it() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_score_damaged");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data").join(FILE), "{").unwrap();
    let (engine, data) = everything(&market, &dir).await;
    assert!(engine.interest.lock().unwrap().note.is_some());
    let (said, problem) = engine.rescore(&data.read().unwrap(), &params(), TAKEN);
    assert!(!problem, "{said}");
    assert_eq!(engine.interest.lock().unwrap().note, None);
    let _ = std::fs::remove_dir_all(dir);
}

/// Makes `types` the items of interest for holds of 1,000 m3, each paying from region 1 to 2.
fn interested(engine: &Engine, types: &[i32]) {
    let paid = |per_jump| Paid {
        from: 1,
        to: 2,
        from_system: 1,
        to_system: 4,
        structure: false,
        per_jump,
        at: TAKEN,
    };
    let found = types
        .iter()
        .map(|&type_id| (type_id, vec![paid(f64::from(10 - type_id))]))
        .collect();
    let mut interest = engine.interest.lock().unwrap();
    interest.rescore(9, found, |_| true, TAKEN);
}

#[tokio::test]
async fn items_of_interest_are_fetched_by_type_and_merged_with_the_other_orders() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh");
    let (engine, data) = everything(&market, &dir).await;
    interested(&engine, &[1]);
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
        state.orders[1].1.price = 11.0;
        state.orders[3].1.price = 21.0;
    });
    let (refresh, count) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    assert_eq!(count, 1);
    assert_eq!(refresh.listings, [(1, Side::Sell, 1), (2, Side::Buy, 1)]);
    let before = market.server.requests().len();
    let mut counts = Vec::new();
    let found = engine
        .refresh(&data, &refresh, Freshness::Revalidate, |done, _| {
            counts.push(done)
        })
        .await
        .unwrap();
    assert_eq!(counts, [1, 2]);
    assert_eq!((found.listings, found.books), (2, 0));
    assert!(found.problems.is_empty());
    assert_eq!(found.in_full, 1);
    let mut targets = market.targets(before);
    targets.sort();
    assert_eq!(
        targets,
        [
            "/markets/1/orders/?order_type=sell&type_id=1&page=1",
            "/markets/2/orders/?order_type=buy&type_id=1&page=1",
        ]
    );
    let deal = first(&engine, &data, &params());
    let line = |type_id: i32| {
        deal.lines
            .iter()
            .find(|line| line.type_id == type_id)
            .unwrap()
    };
    assert_eq!((line(1).highest_ask, line(1).lowest_bid), (12.0, 21.0));
    assert_eq!(line(2).highest_ask, 10.0, "item 2 is as it was");
    assert_eq!(deal.as_of, Some(TAKEN), "the oldest orders it uses");
    let held = data.read().unwrap();
    assert_eq!(held.snapshot.taken(1, Side::Sell, 1), Some(TAKEN + 300));
    assert_eq!(held.snapshot.taken(1, Side::Sell, 2), Some(TAKEN));
    assert_eq!(held.taken(), Some((TAKEN, TAKEN + 300)));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn the_progress_counts_the_pages_of_books_and_then_the_listings() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh_progress");
    let (engine, data) = everything(&market, &dir).await;
    interested(&engine, &[1, 2]);
    let (mut refresh, _) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    refresh.listings.push((1, Side::Buy, 3));
    assert_eq!(refresh.requests(), 3);
    let mut counts = Vec::new();
    let found = engine
        .refresh(&data, &refresh, Freshness::Revalidate, |done, total| {
            counts.push((done, total))
        })
        .await
        .unwrap();
    // The first pages say that the books have no more, which keeps the total.
    assert_eq!(counts, [(1, 3), (2, 3), (2, 3), (3, 3)]);
    assert_eq!((found.books, found.listings), (2, 1));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn the_total_of_a_refresh_takes_the_pages_its_first_pages_announce() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh_total");
    let (engine, data) = everything(&market, &dir).await;
    // Taken for one page, the book has two.
    market.change(|state| state.mixed.push("/markets/1/orders/?order_type=sell"));
    let refresh = Refresh {
        books: vec![(1, Side::Sell, 1)],
        ..Refresh::default()
    };
    let mut counts = Vec::new();
    engine
        .refresh(&data, &refresh, Freshness::Revalidate, |done, total| {
            counts.push((done, total))
        })
        .await
        .unwrap();
    assert_eq!(counts.first(), Some(&(1, 1)));
    assert!(counts.len() > 1, "{counts:?}");
    assert!(
        counts[1..].iter().all(|(_, total)| *total == 2),
        "{counts:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_book_of_the_same_age_is_taken() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh_same_age");
    let (engine, data) = everything(&market, &dir).await;
    interested(&engine, &[1, 2]);
    let (refresh, _) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    market.change(|state| state.orders[0].1.price = 12.0);
    let found = engine
        .refresh(&data, &refresh, Freshness::Revalidate, |_, _| ())
        .await
        .unwrap();
    assert_eq!((found.books, found.problems), (2, Vec::<String>::new()));
    assert_eq!(found.in_full, 2, "by whole books");
    let held = data.read().unwrap();
    assert_eq!(held.snapshot.sells[&1][0].price, 12.0);
    let books: Vec<(i32, Side)> = held.books.iter().map(|it| (it.region, it.side)).collect();
    assert_eq!(
        books,
        [
            (1, Side::Sell),
            (1, Side::Buy),
            (2, Side::Sell),
            (2, Side::Buy)
        ],
        "each once"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_book_that_could_not_be_fetched_is_not_refreshed() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh_missing");
    market.change(|state| state.refused.push("/markets/2/orders/?order_type=buy"));
    let (engine, data) = everything(&market, &dir).await;
    interested(&engine, &[1]);
    let (refresh, count) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    assert_eq!(count, 1);
    assert_eq!(refresh.listings, [(1, Side::Sell, 1)]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_whole_book_is_fetched_where_it_costs_fewer_requests() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh_book");
    let (engine, data) = everything(&market, &dir).await;
    // Items 1 and 2 are in one book of one page each way.
    interested(&engine, &[1, 2]);
    let (refresh, _) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    assert_eq!(refresh.books, [(1, Side::Sell, 1), (2, Side::Buy, 1)]);
    assert!(refresh.listings.is_empty());
    // A re-check of item 2 after the book is newer, and is kept.
    market.change(|state| state.modified = Some(TAKEN + 600));
    let deal = first(&engine, &data, &params());
    engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
        state.orders[1].1.price = 11.0;
        state.orders[2].1.price = 9.0;
    });
    let before = market.server.requests().len();
    let found = engine
        .refresh(&data, &refresh, Freshness::Revalidate, |_, _| ())
        .await
        .unwrap();
    assert_eq!(
        (found.listings, found.books),
        (0, 2),
        "{:?}",
        found.problems
    );
    let mut targets = market.targets(before);
    targets.sort();
    assert_eq!(
        targets,
        [
            "/markets/1/orders/?order_type=sell&page=1",
            "/markets/2/orders/?order_type=buy&page=1",
        ]
    );
    let held = data.read().unwrap();
    let ask = |type_id| held.snapshot.sells[&type_id][0].price;
    assert_eq!(
        (ask(1), ask(2), ask(3)),
        (10.0, 10.0, 9.0),
        "re-checked later"
    );
    assert_eq!(held.snapshot.taken(1, Side::Sell, 3), Some(TAKEN + 300));
    assert_eq!(held.snapshot.taken(1, Side::Sell, 1), Some(TAKEN + 600));
    assert_eq!(held.snapshot.as_of[&(1, Side::Sell)], TAKEN + 300);
    assert_eq!(held.snapshot.rechecked.len(), 4, "those of the re-check");
    let book = held.books.iter().find(|book| book.region == 1).unwrap();
    assert!(book.orders.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_whole_book_replaces_every_type_and_drops_what_is_gone() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_refresh_gone");
    let (engine, data) = everything(&market, &dir).await;
    interested(&engine, &[1, 2]);
    let (refresh, _) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| order.order_id != 13);
        state.orders.push((1, order(14, Side::Sell, 4, 2, 3.0, 5)));
    });
    let found = engine
        .refresh(&data, &refresh, Freshness::Revalidate, |_, _| ())
        .await
        .unwrap();
    assert_eq!(found.books, 2);
    let held = data.read().unwrap();
    assert!(
        !held.snapshot.sells.contains_key(&3),
        "its only order is gone"
    );
    assert_eq!(held.snapshot.sells[&4][0].order_id, 14);
    assert_eq!(
        held.snapshot.buys[&3][0].order_id, 23,
        "region 1's buy orders stay"
    );
    assert_eq!(held.snapshot.counts(), (3, 3));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_book_that_is_older_failed_or_mixed_replaces_nothing() {
    for (change, why) in [
        (0, "older than those here"),
        (1, "could not be fetched in full"),
        (2, "different snapshots"),
        (3, "without their age"),
    ] {
        let market = TestMarket::start().await;
        let dir = scratch_dir(&format!("engine_refresh_refused_{change}"));
        let (engine, data) = everything(&market, &dir).await;
        interested(&engine, &[1, 2]);
        let (refresh, _) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
        let deal = first(&engine, &data, &params());
        market.change(|state| {
            state.orders[0].1.price = 12.0;
            match change {
                0 => state.modified = Some(TAKEN - 1),
                1 => state.refused.push("/markets/1/"),
                2 => {
                    state.modified = Some(TAKEN + 300);
                    state.mixed.push("/markets/1/");
                }
                _ => state.modified = None,
            }
        });
        let found = engine
            .refresh(&data, &refresh, Freshness::Revalidate, |_, _| ())
            .await
            .unwrap();
        let problems = found.problems.join(" ");
        assert!(problems.contains(why), "{why}: {problems}");
        assert!(problems.contains("The sell orders in R1"), "{problems}");
        assert_eq!(found.in_full, 0, "both are bought in R1: {why}");
        assert_eq!(first(&engine, &data, &params()).lines, deal.lines, "{why}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[tokio::test]
async fn only_the_items_of_interest_are_loaded_for_the_report() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_load_interest");
    let (engine, data) = everything(&market, &dir).await;
    let full = engine.search(&data.read().unwrap(), &params(), TAKEN);
    assert_eq!(full.deals[0].lines.len(), 2, "with item 2");
    let query = Query::default();
    let books: BTreeSet<(i32, Side)> = engine
        .plan(&query, false)
        .unwrap()
        .books
        .into_iter()
        .collect();
    let mut pages = HashMap::new();
    for &(region, side) in &books {
        let count = engine.cached_pages(region, side).await;
        pages.extend(count.map(|count| ((region, side), count)));
    }
    assert_eq!(pages.len(), 4, "from the cache of the scan");
    let pages_of = |region, side| pages.get(&(region, side)).copied();
    let load = async |types: &[i32]| {
        interested(&engine, types);
        let (refresh, _) = engine.interest_plan(&params(), &books, pages_of, TAKEN);
        let before = market.server.requests().len();
        let plan = engine.plan(&query, false).unwrap();
        let (loaded, problems) = engine
            .load_interest(
                query.clone(),
                plan,
                &refresh,
                Freshness::Revalidate,
                |_, _| (),
            )
            .await
            .unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let found = engine.search(&loaded, &params(), TAKEN);
        (refresh, loaded, found, market.targets(before))
    };
    // A book of one page and one item of interest is fetched by the item.
    let (refresh, loaded, found, targets) = load(&[1]).await;
    assert_eq!(refresh.listings, [(1, Side::Sell, 1), (2, Side::Buy, 1)]);
    assert!(refresh.books.is_empty());
    assert_eq!(targets.len(), 3, "with the average prices");
    assert_eq!(found.deals.len(), 1);
    let types: Vec<i32> = found.deals[0].lines.iter().map(|it| it.type_id).collect();
    assert_eq!(types, [1], "item 2 is not of interest");
    assert_eq!(found.deals[0].profit, 800.0);
    assert!(loaded.books.is_empty());
    assert_eq!(loaded.taken(), Some((TAKEN, TAKEN)));
    // With two, the book is fetched whole, and every item in it can be carried.
    let (refresh, loaded, found, _) = load(&[1, 2]).await;
    assert_eq!(refresh.books, [(1, Side::Sell, 1), (2, Side::Buy, 1)]);
    assert!(refresh.listings.is_empty());
    assert_eq!(loaded.books.len(), 2);
    assert_eq!(found.deals[0], full.deals[0]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_listing_that_fails_for_the_report_is_named() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_load_interest_failed");
    let (engine, _) = everything(&market, &dir).await;
    interested(&engine, &[1]);
    market.change(|state| state.refused.push("order_type=buy&type_id=1&"));
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let books: BTreeSet<(i32, Side)> = plan.books.iter().copied().collect();
    let (refresh, _) = engine.interest_plan(&params(), &books, |_, _| None, TAKEN);
    let (loaded, problems) = engine
        .load_interest(query, plan, &refresh, Freshness::Revalidate, |_, _| ())
        .await
        .unwrap();
    assert_eq!(problems.len(), 1);
    assert_eq!(
        problems[0],
        "T1: the buy orders in R2 could not be fetched: ESI error (status 400): refused"
    );
    assert!(engine.search(&loaded, &params(), TAKEN).deals.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// An engine whose requests are sent again once after a failure, with everything loaded.
async fn retrying_once(
    market: &TestMarket,
    dir: &Path,
    in_flight: usize,
) -> (Arc<Engine>, Arc<RwLock<Loaded>>) {
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        retries: 1,
        max_inflight: in_flight,
        ..EsiConfig::default()
    }));
    let engine = Arc::new(Engine::new(statics(), client, &dir.join("data")));
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine.load(query, plan, Freshness::Cached, |_| ()).await;
    (engine, Arc::new(RwLock::new(loaded.unwrap())))
}

#[tokio::test]
async fn a_scan_stops_when_esi_answers_none_of_its_first_pages() {
    for status in [504, 502, 0] {
        let market = TestMarket::start().await;
        let dir = scratch_dir(&format!("engine_down_{status}"));
        let (engine, _) = retrying_once(&market, &dir, 1).await;
        market.change(|state| state.down.push(("/orders/", status)));
        let query = Query::default();
        let plan = engine.plan(&query, false).unwrap();
        assert_eq!(plan.books.len(), 4);
        let before = market.server.requests().len();
        let before_tokens = engine.order_tokens();
        let stopped = engine
            .load(query, plan, Freshness::Revalidate, |_| ())
            .await
            .err()
            .expect("it stopped");
        assert_eq!(stopped.failed, 2, "{status}");
        // One in flight, which keeps its turn through its retry: two first pages, each sent twice,
        // and perhaps a third that took the turn before the job was dropped.
        let sent = market.server.requests().len() - before;
        assert!((4..=5).contains(&sent), "{status}: {sent}");
        let spent = engine.order_tokens().since(before_tokens);
        match status {
            0 => assert_eq!(spent.responses, 0, "nothing answered"),
            _ => assert_eq!((spent.tokens, spent.unreported), (0, 0), "{status}"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[tokio::test]
async fn an_answer_before_the_failures_lets_a_scan_go_on() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_down_answered");
    let (engine, _) = retrying_once(&market, &dir, 4).await;
    market.change(|state| {
        // The two books of region 1 fail, after the others are answered.
        state.down.push(("/markets/1/", 504));
        state.down_delay = std::time::Duration::from_millis(300);
    });
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let loaded = engine
        .load(query, plan, Freshness::Revalidate, |_| ())
        .await
        .unwrap();
    let failed: Vec<i32> = loaded
        .books
        .iter()
        .filter(|book| !book.failed.is_empty())
        .map(|book| book.region)
        .collect();
    assert_eq!(failed, [1, 1]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_single_listing_that_fails_does_not_stop_a_recheck() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_down_one");
    let (engine, data) = retrying_once(&market, &dir, 1).await;
    let deal = first(&engine, &data, &params());
    market.change(|state| state.down.push(("order_type=sell&type_id=1&", 504)));
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
    let found = found.unwrap();
    assert_eq!(found.unreplaced, BTreeSet::from([1]));
    assert!(found.problems[0].contains("504"), "{:?}", found.problems);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn every_job_stops_and_changes_nothing_when_esi_does_not_answer() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_down_jobs");
    let (engine, data) = retrying_once(&market, &dir, 4).await;
    let deal = first(&engine, &data, &params());
    interested(&engine, &[1, 2]);
    let (refresh, _) = engine.refresh_plan(&data.read().unwrap(), &params(), TAKEN);
    market.change(|state| {
        state.orders[0].1.price = 12.0;
        state.down.push(("/orders/", 504));
    });
    let recheck = engine.recheck(&data, &params(), &deal, |_| ()).await;
    assert!(recheck.unwrap_err().failed >= 2);
    let refreshed = engine
        .refresh(&data, &refresh, Freshness::Revalidate, |_, _| ())
        .await;
    assert!(refreshed.unwrap_err().failed >= 2);
    let missing = [(1, Side::Sell), (2, Side::Sell)];
    let extended = engine.extend(&data, &missing, |_| ()).await;
    assert!(extended.unwrap_err().failed >= 2);
    assert_eq!(
        first(&engine, &data, &params()),
        deal,
        "nothing was replaced"
    );
    let query = Query::default();
    let plan = engine.plan(&query, false).unwrap();
    let interest = engine
        .load_interest(query, plan, &refresh, Freshness::Revalidate, |_, _| ())
        .await;
    assert!(interest.is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_the_order_requests_spent_is_said_with_what_did_not_say() {
    let spent = |tokens, responses, unreported| Spent {
        tokens,
        responses,
        unreported,
    };
    assert_eq!(
        spent_text("the re-check", spent(232, 116, 0)),
        "The order requests of the re-check spent 232 tokens by ESI's count, over 116 responses"
    );
    assert_eq!(
        spent_text("the scan", spent(2, 1, 0)),
        "The order requests of the scan spent 2 tokens by ESI's count, over 1 response"
    );
    assert!(spent_text("x", spent(2, 3, 1)).ends_with(", of which 1 did not say what it cost"));
    assert!(spent_text("x", spent(0, 3, 3)).ends_with(", of which 3 did not say what they cost"));
}

#[tokio::test]
async fn no_page_count_is_known_without_a_cache() {
    let market = TestMarket::start().await;
    let (engine, _) = loaded(&market).await;
    assert_eq!(engine.cached_pages(1, Side::Sell).await, None);
}

#[tokio::test]
async fn a_search_answers_for_the_pairs_it_covers() {
    let market = TestMarket::start().await;
    let dir = scratch_dir("engine_coverage_of");
    let (engine, data) = everything(&market, &dir).await;
    let loaded = data.read().unwrap();
    let found = engine.search(&loaded, &params(), TAKEN);
    let deal = found.deals.into_iter().next().expect("a deal");
    let mut covers = engine.coverage_of(&loaded);
    assert!(covers.covers(deal.from, deal.to));
    let nowhere = Spot {
        system: 99,
        ..deal.to
    };
    assert!(!covers.covers(deal.from, nowhere));
    let pairs = [(deal.from, deal.to), (deal.from, nowhere)];
    let (found, answers) = engine.search_with(&loaded, &params(), TAKEN, &pairs);
    assert_eq!(found, engine.search(&loaded, &params(), TAKEN));
    let first = answers[0].as_ref().expect("covered");
    assert_eq!(
        first.as_ref().map(|it| (it.profit, it.jumps)),
        Some((deal.profit, deal.jumps))
    );
    assert_eq!(answers[1], None, "not covered");
    let _ = std::fs::remove_dir_all(dir);
}

mod assets;
mod background;
mod contracts;

#[test]
fn the_scan_log_says_item_and_is_for_a_count_of_one() {
    let holds = "512 to 1,023 m3";
    for (found, kept, said) in [
        (
            1,
            1,
            "1 item paid alone in the hold. 1 is of interest for holds of 512 to 1,023 m3",
        ),
        (
            1,
            2,
            "1 item paid alone in the hold. 2 are of interest for holds of 512 to 1,023 m3",
        ),
        (
            2,
            1,
            "2 items paid alone in the hold. 1 is of interest for holds of 512 to 1,023 m3",
        ),
        (
            0,
            0,
            "0 items paid alone in the hold. 0 are of interest for holds of 512 to 1,023 m3",
        ),
    ] {
        assert_eq!(scored_text(found, kept, holds), said);
    }
}
