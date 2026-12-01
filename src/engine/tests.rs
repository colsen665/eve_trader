use super::*;
use crate::EsiConfig;
use crate::deals::steady::BidFilter;
use crate::deals::{Limits, SortKey};
use crate::esi::cache::scratch_dir;
use crate::esi::markets::FIRST_STRUCTURE_ID;
use crate::esi::test_market::{TAKEN, TestMarket, order, statics};
use crate::graph::tests::world;
use crate::market::query::Place;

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
        sort: SortKey::Profit,
        depth: 10,
        hide_flagged: false,
        bids: BidFilter::default(),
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
        from: Place::System(1),
        to: Place::System(4),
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
    let loaded = engine.load(query, plan, Freshness::Cached, |_| ()).await;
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
        from: Place::System(1),
        to: Place::System(4),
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
        .await;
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
    let data = engine.load(query, plan, Freshness::Cached, |_| ()).await;
    let data = Arc::new(RwLock::new(data));
    let deal = first(&engine, &data, &params());
    for _ in 0..2 {
        let before = market.server.requests().len();
        engine.recheck(&data, &params(), &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &strict, &deal, |_| ()).await;
    assert_eq!(found.deal.unwrap().profit, 120.0 * 0.5);
    market.change(|state| {
        state.modified = Some(TAKEN + 600);
        state.orders[3].1.price = 9.0;
        state.orders[4].1.price = 10.0;
    });
    let found = engine.recheck(&data, &strict, &deal, |_| ()).await;
    assert_eq!(found.deal, None);
    assert!(found.replaced);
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
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
    assert_eq!(found.problems.len(), 1);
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
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
    assert!(!found.replaced);
    assert_eq!(found.problems.len(), 4);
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
        let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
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
        .await;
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
    engine.extend(&data, &missing, |_| ()).await;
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
    let found = engine.recheck(&data, &hiding(), &deal, |_| ()).await;
    assert_eq!(found.deal, None);
    let left_out = found.left_out.unwrap();
    assert_eq!(left_out.by, Filter::Flags);
    assert_eq!(left_out.deal.profit, deal.profit);
    assert!(left_out.deal.flags.new);
    assert_eq!(market.targets(before).len(), 4, "nothing more is asked for");
    // Without the toggle it is an ordinary deal.
    let found = engine.recheck(&data, &params(), &deal, |_| ()).await;
    assert!(found.deal.is_some() && found.left_out.is_none());
}

#[tokio::test]
async fn a_haul_that_the_bid_filters_leave_out_is_not_gone() {
    let (market, engine, data, deal) = two_bids_each().await;
    market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| order.order_id < 24);
    });
    let params = skipping(params(), 1);
    let found = engine.recheck(&data, &params, &deal, |_| ()).await;
    assert_eq!(found.deal, None);
    let left_out = found.left_out.unwrap();
    assert_eq!(left_out.by, Filter::Bids);
    assert_eq!(left_out.deal.profit, 80.0 * 10.0 + 40.0 * 5.0);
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
    let found = engine.recheck(&data, &params, &deal, |_| ()).await;
    assert_eq!(found.deal, None);
    assert_eq!(found.left_out.unwrap().by, Filter::Bids);
}

#[tokio::test]
async fn what_leaves_a_haul_out_is_told_apart_when_both_are_set() {
    let cases: [(&[i32], usize, i64, Filter); 4] = [
        // The toggle alone hides every bid, and of the two there are the filter skips one.
        (&[1, 2], 1, i64::MAX, Filter::Flags),
        // Nothing is flagged, and the filter skips both.
        (&[], 2, i64::MAX, Filter::Bids),
        // Each of them leaves out everything.
        (&[1, 2], 2, i64::MAX, Filter::Both),
        // The toggle hides the first bids and the filter skips the only ones left. Either alone
        // would leave one.
        (&[1, 2], 1, 24, Filter::Both),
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
        let found = engine.recheck(&data, &params, &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &params, &deal, |_| ()).await;
    assert_eq!((found.deal, found.left_out), (None, None));
}

#[tokio::test]
async fn a_part_that_is_left_out_leaves_an_ordinary_deal() {
    let (market, engine, data, deal) = two_bids_each().await;
    make_new(&market, &[2]);
    let found = engine.recheck(&data, &hiding(), &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &minimum(240.0), &deal, |_| ()).await;
    assert_eq!(found.deal.as_ref().unwrap().profit, 240.0);
    assert_eq!(found.left_out, None, "it meets the minimum");
    let found = engine.recheck(&data, &minimum(241.0), &deal, |_| ()).await;
    assert_eq!(found.deal.as_ref().unwrap().profit, 240.0);
    let left_out = found.left_out.unwrap();
    assert_eq!(
        (left_out.by, left_out.deal.profit),
        (Filter::Flags, deal.profit)
    );
    let found = engine.recheck(&data, &minimum(1e6), &deal, |_| ()).await;
    assert!(found.deal.is_some());
    assert_eq!(found.left_out, None, "it would not meet it without them");
    let without = Params {
        hide_flagged: false,
        ..minimum(1e6)
    };
    let found = engine.recheck(&data, &without, &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &params, &deal, |_| ()).await;
    assert!(found.deal.is_some());
    assert_eq!(found.left_out.unwrap().by, Filter::Both);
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
    let loaded = engine.load(query, plan, Freshness::Cached, |_| ()).await;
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
        from: Place::System(1),
        to: Place::System(4),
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
            query: held.query,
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
        query: held.query,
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
async fn a_recheck_takes_the_tax_of_the_place() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &FOR_GOOD).await;
    let deal = first(&engine, &data, &taxed());
    assert_eq!(deal.profit, (80.0 * 20.0 + 40.0 * 15.0) * 0.875 - 1200.0);
    let found = engine.recheck(&data, &taxed(), &deal, |_| ()).await;
    assert_eq!(found.deal, Some(deal), "nothing changed");
}

#[tokio::test]
async fn a_recheck_after_the_end_of_a_tax_takes_the_usual_one() {
    let market = TestMarket::start().await;
    let (engine, data) = half_tax(&market, &ENDED).await;
    let deal = first(&engine, &data, &taxed());
    assert!(deal.own_tax.is_some());
    let found = engine.recheck(&data, &taxed(), &deal, |_| ()).await;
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
    let found = engine.recheck(&data, &skip, &deal, |_| ()).await;
    assert_eq!(found.deal, None);
    let left_out = found.left_out.expect("still profitable without the filter");
    assert_eq!((left_out.by, left_out.deal), (Filter::Bids, deal));
    let (engine, data) = half_tax(&market, &ENDED).await;
    let deal = first(&engine, &data, &taxed());
    let found = engine.recheck(&data, &skip, &deal, |_| ()).await;
    assert_eq!((found.deal, found.left_out), (None, None), "it is gone");
}
