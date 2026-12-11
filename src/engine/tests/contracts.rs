//! Contracts in a scan (ADR 0030): which items are asked for, how many, in what order, and what is
//! searched.

use super::*;
use crate::deals::Left;
use crate::esi::contracts::items_path;
use crate::esi::test_market::{contract_json, items_json};
use crate::market::contracts::ITEMS_AT_ONCE;

/// The station of system 1, where the test market's goods are bought.
const AT: i64 = 60_000_001;

/// From system 1 to system 4, with contracts.
fn with_contracts() -> Query {
    Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        contracts: true,
        ..Query::default()
    }
}

/// The same, with the items asked for of at most `count` contracts a scan.
fn asking_for(count: usize) -> Query {
    Query {
        contract_scan_count: count,
        ..with_contracts()
    }
}

/// Puts `count` contracts in region 1 at system 1, with IDs from 1, the higher issued later, each
/// giving one unit of item 2 for 5, which system 1 sells at 10 and system 4 buys at 15.
fn contracts(market: &TestMarket, count: i64) {
    let now = unix_now();
    market.change(|state| {
        for id in 1..=count {
            let issued = now - 1000 + id;
            state
                .contracts
                .push((1, contract_json(id, AT, 5.0, issued)));
            state.items.insert(id, items_json(&[(2, 1)]));
        }
    });
}

fn engine_on(market: &TestMarket, dir: &std::path::Path, retries: u32) -> Arc<Engine> {
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        cache_dir: Some(dir.to_path_buf()),
        retries,
        ..EsiConfig::default()
    }));
    Arc::new(Engine::new(statics(), client, dir))
}

async fn scan(engine: &Engine, query: &Query, budget: f64) -> Loaded {
    let plan = engine.plan(query, false).unwrap().within(budget);
    engine
        .load(query.clone(), plan, Freshness::Cached, |_| ())
        .await
        .unwrap()
}

/// The contracts whose items were asked for since `from` requests ago, highest ID first. The
/// requests are in flight together, so the order they reach the server in is not fixed.
fn items_asked(market: &TestMarket, from: usize) -> Vec<i64> {
    let targets = market.targets(from);
    let asked = targets.iter().filter_map(|target| {
        let rest = target.strip_prefix("/contracts/public/items/")?;
        rest.split('/').next()?.parse().ok()
    });
    let mut asked: Vec<i64> = asked.collect();
    asked.sort_unstable_by(|a, b| b.cmp(a));
    asked
}

fn lot_ids(deal: &Deal) -> Vec<i64> {
    let mut ids: Vec<i64> = deal.lots.iter().map(|lot| lot.contract_id).collect();
    ids.sort_unstable();
    ids
}

#[tokio::test]
async fn contracts_are_off_unless_asked_for() {
    let market = TestMarket::start().await;
    contracts(&market, 2);
    let (engine, data) = loaded(&market).await;
    let held = data.read().unwrap();
    assert!(!Query::default().contracts);
    assert!(
        engine
            .plan(&held.query, false)
            .unwrap()
            .contracts
            .is_empty()
    );
    assert!(held.contracts.is_none());
    assert!(held.snapshot.contracts.is_empty());
    let asked = market.targets(0);
    assert!(!asked.iter().any(|target| target.contains("contracts")));
}

#[tokio::test]
async fn with_the_market_off_the_contracts_are_the_only_source_and_no_deal_has_a_market_line() {
    let market = TestMarket::start().await;
    contracts(&market, 2);
    let dir = scratch_dir("engine_contracts_no_market");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    // The market alone has a deal with a line and the contracts' deal too, as before.
    let both = engine.search(&loaded, &params(), TAKEN).deals;
    assert!(both.iter().any(|deal| !deal.lines.is_empty()), "{both:?}");
    let none = scan(&engine, &Query::default(), f64::INFINITY).await;
    let before = market.server.requests().len();
    let off = Params {
        market: false,
        ..params()
    };
    let found = engine.search(&loaded, &off, TAKEN);
    assert!(!found.deals.is_empty(), "the contracts still give deals");
    for deal in &found.deals {
        assert!(deal.lines.is_empty(), "a market line in {deal:?}");
        assert_eq!(lot_ids(deal), [1, 2]);
    }
    assert_eq!(market.server.requests().len(), before, "searched in memory");
    // The report heads no table of market goods where a deal has none, and lists the contracts.
    let options = crate::options::Options {
        query: loaded.query.clone(),
        params: off,
    };
    let names = engine.names.lock().unwrap();
    let text = crate::report::Report {
        found: &found,
        options: &options,
        books: &loaded.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now: TAKEN,
    }
    .text();
    assert!(!text.contains("buy up to"), "{text}");
    assert!(text.contains("Contract 1 for"), "{text}");
    drop(names);
    // Without contracts too, no source is on and nothing is found.
    assert!(engine.search(&none, &off, TAKEN).deals.is_empty());
}

#[tokio::test]
async fn a_scan_asks_for_the_newest_up_to_the_cap_and_the_next_scan_for_the_next() {
    let market = TestMarket::start().await;
    contracts(&market, 5);
    let dir = scratch_dir("engine_contracts_cap");
    let engine = engine_on(&market, &dir, 0);
    let query = asking_for(2);
    assert_eq!(engine.plan(&query, false).unwrap().contracts, [1]);

    let loaded = scan(&engine, &query, f64::INFINITY).await;
    assert_eq!(items_asked(&market, 0), [5, 4], "newest issued first");
    let said = loaded.contracts.clone().unwrap();
    assert_eq!((said.listed, said.eligible, said.known), (5, 5, 0));
    assert_eq!((said.asked, said.waiting, said.gone), (2, 3, 0));
    // Only the contracts whose items are known are searched.
    let deal = engine.search(&loaded, &params(), TAKEN).deals[0].clone();
    assert_eq!(lot_ids(&deal), [4, 5]);

    let before = market.server.requests().len();
    let loaded = scan(&engine, &query, f64::INFINITY).await;
    assert_eq!(items_asked(&market, before), [3, 2], "not 5 and 4 again");
    let said = loaded.contracts.clone().unwrap();
    assert_eq!((said.known, said.asked, said.waiting), (2, 2, 1));
    let deal = engine.search(&loaded, &params(), TAKEN).deals[0].clone();
    assert_eq!(lot_ids(&deal), [2, 3, 4, 5]);

    // Another engine on the same cache, as the next run, finds them there.
    let later = engine_on(&market, &dir, 0);
    let before = market.server.requests().len();
    let loaded = scan(&later, &query, f64::INFINITY).await;
    assert_eq!(items_asked(&market, before), [1]);
    assert_eq!(loaded.contracts.unwrap().known, 4);
}

#[tokio::test]
async fn a_contract_the_rules_leave_out_has_no_items_asked_for() {
    let market = TestMarket::start().await;
    contracts(&market, 1);
    let now = unix_now();
    market.change(|state| {
        let mut over = contract_json(2, AT, 50.0, now);
        over["price"] = serde_json::json!(50.0);
        let mut auction = contract_json(3, AT, 1.0, now);
        auction["type"] = serde_json::json!("auction");
        let mut courier = contract_json(4, AT, 1.0, now);
        courier["type"] = serde_json::json!("courier");
        let mut corporation = contract_json(5, AT, 1.0, now);
        corporation["for_corporation"] = serde_json::json!(true);
        // System 2 is not among the sources, and the expired one ended a second ago.
        let elsewhere = contract_json(6, 60_000_002, 1.0, now);
        let expired = contract_json(7, AT, 1.0, now - 30 * 86_400 - 1);
        let structure = contract_json(8, FIRST_STRUCTURE_ID + 1, 1.0, now);
        for contract in [
            over,
            auction,
            courier,
            corporation,
            elsewhere,
            expired,
            structure,
        ] {
            state.contracts.push((1, contract));
        }
        for id in 2..=8 {
            state.items.insert(id, items_json(&[(2, 1)]));
        }
    });
    let dir = scratch_dir("engine_contracts_rules");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), 20.0).await;
    assert_eq!(items_asked(&market, 0), [1]);
    let said = loaded.contracts.unwrap();
    assert_eq!((said.listed, said.eligible), (5, 1), "{said:?}");
    // Within the budget, the dear one is asked for.
    let before = market.server.requests().len();
    scan(&engine, &with_contracts(), 50.0).await;
    assert_eq!(items_asked(&market, before), [2]);
}

#[tokio::test]
async fn a_contract_that_asks_for_items_or_is_gone_is_not_searched() {
    let market = TestMarket::start().await;
    contracts(&market, 3);
    market.change(|state| {
        let mut asks = items_json(&[(2, 1), (1, 1)]);
        asks[1]["is_included"] = serde_json::json!(false);
        state.items.insert(2, asks);
        state.items.remove(&3);
    });
    let dir = scratch_dir("engine_contracts_asking");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    let said = loaded.contracts.clone().unwrap();
    assert_eq!((said.asked, said.gone, said.failed), (3, 1, 0));
    assert_eq!(loaded.snapshot.left_out.contracts_asking, 1);
    assert_eq!(loaded.snapshot.contract_count(), 1);
    let deal = engine.search(&loaded, &params(), TAKEN).deals[0].clone();
    assert_eq!(lot_ids(&deal), [1]);
    // Gone is known, and not asked again.
    let before = market.server.requests().len();
    scan(&engine, &with_contracts(), f64::INFINITY).await;
    assert_eq!(items_asked(&market, before), Vec::<i64>::new());
}

#[tokio::test]
async fn item_requests_are_bounded_in_flight_and_cost_no_tokens_or_pacing() {
    let market = TestMarket::start().await;
    contracts(&market, 12);
    // The market group is low, so its requests are spaced; the contract routes are in no group.
    market.change(|state| {
        state.budget = 100;
        state.delay = std::time::Duration::from_millis(30);
    });
    let dir = scratch_dir("engine_contracts_flight");
    let engine = engine_on(&market, &dir, 0);
    let before = market.server.requests().len();
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    assert_eq!(items_asked(&market, before).len(), 12);
    assert_eq!(loaded.contracts.unwrap().asked, 12);
    let most = market.server.most_in_flight();
    assert!((2..=ITEMS_AT_ONCE).contains(&most), "{most}");
    let client = &engine.client;
    assert_eq!(client.budget_of(&items_path(1)), None, "no group to pace");
    let spent = client.spent_on(&items_path(1));
    assert_eq!((spent.tokens, spent.unreported), (0, spent.responses));
    assert_eq!(spent.responses, 12);
    assert!(client.budget_of(&orders_path(1)).is_some());
}

#[tokio::test]
async fn item_requests_stop_when_esi_does_not_answer_and_the_scan_goes_on() {
    let market = TestMarket::start().await;
    contracts(&market, 10);
    market.change(|state| state.down.push(("/contracts/public/items/", 502)));
    let dir = scratch_dir("engine_contracts_down");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    let said = loaded.contracts.clone().unwrap();
    assert!(said.stopped, "{said:?}");
    let asked = items_asked(&market, 0).len();
    assert!(asked <= ITEMS_AT_ONCE + 1, "{asked}");
    // Each contract is counted once: asked for, whether it failed or not, or waiting.
    assert_eq!(said.asked + said.waiting, 10, "{said:?}");
    assert_eq!((said.asked, said.gone), (said.failed, 0), "{said:?}");
    assert!(said.waiting > 0, "{said:?}");
    let line = format!(
        "items asked for {}, 0 gone, {} failed; {} left for later scans; the item requests \
         stopped",
        said.asked, said.failed, said.waiting
    );
    assert!(said.text().contains(&line), "{}", said.text());
    // The market goods are still found.
    assert_eq!(first(&engine, &RwLock::new(loaded), &params()).lots, []);
}

#[tokio::test]
async fn a_failed_page_of_contracts_does_not_stop_a_scan_whose_books_were_answered() {
    let market = TestMarket::start().await;
    contracts(&market, 1);
    market.change(|state| state.down.push(("/contracts/public/1/", 504)));
    let dir = scratch_dir("engine_contracts_page");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    let said = loaded.contracts.unwrap();
    assert_eq!((said.failed_pages, said.listed), (1, 0));
    // Everything down stops the job at its first pages, contracts' among them (ADR 0026).
    market.change(|state| state.down.push(("/markets/", 504)));
    let fresh = engine_on(&market, &scratch_dir("engine_contracts_all_down"), 0);
    let query = with_contracts();
    let plan = fresh.plan(&query, false).unwrap();
    let stopped = fresh.load(query, plan, Freshness::Cached, |_| ()).await;
    assert!(stopped.is_err());
}

#[tokio::test]
async fn a_recheck_fetches_the_bids_of_a_contracts_items() {
    let market = TestMarket::start().await;
    contracts(&market, 1);
    market.change(|state| {
        // The contract gives item 3, which system 4 buys at 30.
        state.orders.push((2, order(24, Side::Buy, 3, 4, 30.0, 5)));
        state.items.insert(1, items_json(&[(3, 1)]));
    });
    let dir = scratch_dir("engine_contracts_recheck");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    let deal = engine.search(&loaded, &params(), TAKEN).deals[0].clone();
    assert_eq!(lot_ids(&deal), [1]);
    let listings = engine.listings(&deal, &params());
    assert!(listings.contains(&(2, Side::Buy, 3)), "{listings:?}");
}

#[tokio::test]
async fn the_pages_of_regions_add_up_without_overflow() {
    use crate::market::contracts::RegionContracts;
    let market = TestMarket::start().await;
    let engine = engine_on(&market, &scratch_dir("engine_contracts_pages"), 0);
    let query = with_contracts();
    let plan = engine.plan(&query, false).unwrap();
    let region = |region| RegionContracts {
        region,
        pages: u32::MAX,
        ..RegionContracts::default()
    };
    let mut snapshot = Snapshot::default();
    let (said, _) = engine
        .contracts(
            &mut snapshot,
            vec![region(1), region(2)],
            &query,
            &plan,
            &mut |_| (),
        )
        .await;
    assert_eq!((said.regions, said.pages), (2, u32::MAX));
}

#[tokio::test]
async fn a_recheck_lists_the_contracts_again_and_one_gone_is_no_longer_in_the_deal() {
    let market = TestMarket::start().await;
    contracts(&market, 2);
    let dir = scratch_dir("engine_contracts_recheck_gone");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    let deal = engine.search(&loaded, &params(), TAKEN).deals[0].clone();
    assert_eq!(lot_ids(&deal), [1, 2]);
    let data = Arc::new(RwLock::new(loaded));
    // Contract 2 was accepted.
    market.change(|state| state.contracts.retain(|(_, it)| it["contract_id"] != 2));
    let before = market.server.requests().len();
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    let listed = market.targets(before);
    assert!(
        listed
            .iter()
            .any(|it| it.starts_with("/contracts/public/1/")),
        "{listed:?}"
    );
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert_eq!(lot_ids(&found.deal.unwrap()), [1]);
    // A listing that fails leaves the contracts as they were, and says so.
    market.change(|state| state.down.push(("/contracts/public/1/", 502)));
    let found = engine
        .recheck(&data, &params(), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(lot_ids(&found.deal.unwrap()), [1]);
    assert!(
        found.problems[0].contains("contracts"),
        "{:?}",
        found.problems
    );
}

#[tokio::test]
async fn the_report_lists_each_contract_with_its_volumes_and_items_and_prints_its_text_safely() {
    let market = TestMarket::start().await;
    contracts(&market, 1);
    market.change(|state| state.contracts[0].1["title"] = "Cheap\u{1b}[2J".into());
    let dir = scratch_dir("engine_contracts_report");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    let plain = Query {
        contracts: false,
        ..with_contracts()
    };
    let without = scan(&engine, &plain, f64::INFINITY).await;
    let now = unix_now();
    let found = engine.search(&loaded, &params(), now);
    let options = crate::options::Options {
        query: loaded.query.clone(),
        params: params(),
    };
    let names = engine.names.lock().unwrap();
    let report = |found: &crate::deals::search::Found| {
        crate::report::Report {
            found,
            options: &options,
            books: &loaded.books,
            statics: &engine.statics,
            graph: &engine.graph,
            names: &names,
            now,
        }
        .text()
    };
    let text = report(&found);
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let head = "Contract 1 for 5.00 \"Cheap\u{fffd}[2J\" issuer 2112000001 expires in 29d";
    assert!(flat.replace(',', "").contains(head), "{text}");
    assert!(
        flat.contains("1.0 m3 pay its price and the minimum profit"),
        "{text}"
    );
    // With a least return per unit set, the volume is said to pay the minimums (ADR 0035).
    let mut asked = options.clone();
    asked.params.min_item_roi = 0.3;
    let asked_text = crate::report::Report {
        found: &found,
        options: &asked,
        books: &loaded.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now,
    }
    .text();
    let asked_flat = asked_text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        asked_flat.contains("1.0 m3 pay its price and the minimums, 1.0 m3 in all"),
        "{asked_text}"
    );
    assert!(
        !asked_flat.contains("and the minimum profit, 1.0"),
        "{asked_text}"
    );
    // So it is of a deal filled again under one to meet the minimum return, with none asked for.
    let mut raised = found.clone();
    raised.deals[0].min_item_roi = 0.05;
    let raised_text = report(&raised);
    let raised_flat = raised_text.split_whitespace().collect::<Vec<_>>().join(" ");
    for said in [
        "1.0 m3 pay its price and the minimums, 1.0 m3 in all",
        "min item ROI raised to 5% to meet min ROI",
    ] {
        assert!(raised_flat.contains(said), "{raised_text}");
    }
    assert!(
        flat.contains("units item carried sells for m3 use"),
        "{text}"
    );
    assert!(flat.contains("1 T2 1 15.00 1.0 needed"), "{text}");
    assert!(!text.contains('\u{1b}'));
    // The deal says it buys a contract, and the legend says what C is.
    assert!(text.contains(", flags 1C\n"), "{text}");
    assert!(text.contains("C: buys a public contract"), "{text}");
    // With no flag but C, the line and the legend are still there.
    let mut only = found.clone();
    only.deals[0].flags = crate::deals::flags::Flags::default();
    let text = report(&only);
    assert!(text.contains(", flags C\n"), "{text}");
    assert!(text.contains("C: buys a public contract"), "{text}");
    // An item left behind says why, and its sale of -0.0 is not shown with a sign.
    let mut left = found.clone();
    let item = left.deals[0].lots[0].items[0].clone();
    let why = [
        Left::NoBuyOrder,
        Left::NoRoom,
        Left::BlueprintCopy,
        Left::RigLost,
    ];
    left.deals[0].lots[0].items = why
        .map(|left| crate::deals::LotItem {
            carried: 0,
            needed: 0,
            sale: -0.0,
            left: Some(left),
            ..item.clone()
        })
        .to_vec();
    let text = report(&left);
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for reason in [
        "no buy order",
        "no room",
        "blueprint copy",
        "rig, taken as fitted: lost when repackaged",
    ] {
        assert!(
            flat.contains(&format!("1 T2 0 0.00 0.0 {reason}")),
            "{reason}\n{text}"
        );
    }
    assert!(
        !text.contains("-0") && !text.contains("left behind"),
        "{text}"
    );
    // A ship says that it may be assembled and to repackage it.
    let mut ship = found.clone();
    ship.deals[0].lots[0].items[0].assembled = 1;
    let text = report(&ship);
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mark = "1 T2 (may be assembled: repackage at the source) 1 15.00 1.0 needed";
    assert!(flat.contains(mark), "{text}");
    assert!(!report(&found).contains("assembled"), "an item that is not");
    // Only the first ten items are listed, and the rest are counted.
    let mut many = found.clone();
    let item = many.deals[0].lots[0].items[0].clone();
    many.deals[0].lots[0].items = vec![item; 11];
    let text = report(&many);
    assert_eq!(text.matches(" needed\n").count(), 10, "{text}");
    assert!(
        text.contains("   and 1 more items, in the same order\n"),
        "{text}"
    );
    // Without contracts it has none.
    let found = engine.search(&without, &params(), now);
    let text = report(&found);
    assert!(
        !text.contains("Contract") && !text.contains("flags 1C"),
        "{text}"
    );
    assert!(text.contains(", flags 1\n"), "{text}");
}

#[tokio::test]
async fn the_count_is_per_query_and_the_default_asks_for_up_to_500() {
    let market = TestMarket::start().await;
    contracts(&market, 5);
    let dir = scratch_dir("engine_contracts_count");
    let engine = engine_on(&market, &dir, 0);
    // Without a count of its own a query asks for all five, as the default is far above them.
    assert_eq!(with_contracts().contract_scan_count, 500);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    assert_eq!(items_asked(&market, 0), [5, 4, 3, 2, 1]);
    let said = loaded.contracts.unwrap();
    assert_eq!((said.asked, said.waiting), (5, 0));
    // A count of 1 asks for the newest only, on an engine that has asked for none.
    let market = TestMarket::start().await;
    contracts(&market, 5);
    let dir = scratch_dir("engine_contracts_count_one");
    let engine = engine_on(&market, &dir, 0);
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    assert_eq!(items_asked(&market, 0), [5]);
    let said = loaded.contracts.unwrap();
    assert_eq!((said.asked, said.waiting), (1, 4));
}

#[tokio::test]
async fn a_scan_with_the_market_off_scores_the_items_of_interest_as_with_it_on() {
    let market = TestMarket::start().await;
    contracts(&market, 2);
    let on = params();
    let off = Params {
        market: false,
        ..on
    };
    let engine = engine_on(&market, &scratch_dir("engine_interest_on"), 0);
    let loaded = scan(&engine, &with_contracts(), f64::INFINITY).await;
    engine.rescore(&loaded, &on, TAKEN);
    let kept = engine.interest_types(1000.0);
    assert!(!kept.is_empty(), "the market has an item that pays");
    // Another scan of the same books, scored with the market off, leaves them as they were.
    let (said, problem) = engine.rescore(&loaded, &off, TAKEN);
    assert!(!problem, "{said}");
    assert_eq!(engine.interest_types(1000.0), kept, "{said}");
    // And so does a first scan with it off.
    let fresh = engine_on(&market, &scratch_dir("engine_interest_off"), 0);
    let loaded = scan(&fresh, &with_contracts(), f64::INFINITY).await;
    fresh.rescore(&loaded, &off, TAKEN);
    assert_eq!(fresh.interest_types(1000.0), kept);
}
