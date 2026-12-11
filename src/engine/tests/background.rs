//! The fetch of contracts' items between scans (ADR 0030, P11-11): which contracts, in what order,
//! when it holds and stops, and that it and a scan never ask for the same contract.

use super::*;
use crate::esi::contracts::items_path;
use crate::esi::test_market::{contract_json, items_json};
use crate::market::contracts::{
    BACKGROUND_CHUNK, Finds, ITEMS_AT_ONCE, Pace, Report, Stop, Wanted, fetch_items_after,
};
use crate::market::snapshot::OpenContract;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

/// The station of system 1, where the test market's goods are bought.
const AT: i64 = 60_000_001;

/// From system 1 to system 4, with contracts, asking for the items of `count` a scan.
fn asking_for(count: usize) -> Query {
    Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        contracts: true,
        contract_scan_count: count,
        ..Query::default()
    }
}

/// Puts contracts with IDs `ids` in region 1 at system 1, the higher issued later, each giving one
/// unit of item 2 for 5.
fn put(market: &TestMarket, ids: std::ops::RangeInclusive<i64>) {
    let now = unix_now();
    market.change(|state| {
        for id in ids {
            let issued = now - 10_000 + id;
            state
                .contracts
                .push((1, contract_json(id, AT, 5.0, issued)));
            state.items.insert(id, items_json(&[(2, 1)]));
        }
    });
}

fn engine_on(market: &TestMarket, name: &str) -> (Arc<Engine>, std::path::PathBuf) {
    let dir = scratch_dir(name);
    (engine_in(market, &dir), dir)
}

/// An engine on the cache in `dir`, as a later run of the program has.
fn engine_in(market: &TestMarket, dir: &std::path::Path) -> Arc<Engine> {
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        cache_dir: Some(dir.to_path_buf()),
        retries: 0,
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

/// The contracts whose items were asked for since `from` requests ago, in the order the requests
/// came, each as often as it was asked for.
fn asked(market: &TestMarket, from: usize) -> Vec<i64> {
    let targets = market.targets(from);
    targets
        .iter()
        .filter_map(|target| {
            let rest = target.strip_prefix("/contracts/public/items/")?;
            rest.split('/').next()?.parse().ok()
        })
        .collect()
}

fn listings(market: &TestMarket) -> usize {
    let targets = market.targets(0);
    let listed = |target: &&String| target.starts_with("/contracts/public/1/");
    targets.iter().filter(listed).count()
}

/// What the fetch between scans reported, as the test reads it, and the task that runs it.
struct Fetching {
    task: tokio::task::JoinHandle<()>,
    reports: UnboundedReceiver<Report>,
    seen: Vec<Report>,
    /// What it found, as the scan's data holds it.
    found: Finds,
}

impl Fetching {
    fn start(engine: &Arc<Engine>, wanted: Wanted, pace: Pace) -> Self {
        let (sender, reports) = unbounded_channel();
        let engine = engine.clone();
        let found = Finds::default();
        let finds = found.clone();
        let task = tokio::spawn(async move {
            let report = |report| {
                let _ = sender.send(report);
            };
            engine
                .fetch_between_scans(&wanted, &finds, pace, report)
                .await;
        });
        Self {
            task,
            reports,
            seen: Vec::new(),
            found,
        }
    }

    /// Takes in reports until one is the one `wanted` says.
    async fn until(&mut self, wanted: impl Fn(&Report) -> bool) -> Report {
        let wait = async {
            loop {
                let report = self.reports.recv().await.expect("it reports until it ends");
                self.seen.push(report.clone());
                if wanted(&report) {
                    return report;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(20), wait)
            .await
            .unwrap_or_else(|_| panic!("it took too long: {:?}", self.seen))
    }

    /// Takes in reports until the fetch has asked for everything and waits for a later listing.
    async fn until_waiting(&mut self) {
        self.until(|report| matches!(report, Report::Waiting { .. }))
            .await;
    }
}

impl Drop for Fetching {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A pace that lists again as soon as the pages say they expired.
fn quick() -> Pace {
    Pace {
        relist_after_at_least: Duration::ZERO,
        ..Pace::default()
    }
}

#[tokio::test]
async fn it_asks_the_newest_unknown_contracts_the_rules_keep_and_a_scan_then_asks_none() {
    let market = TestMarket::start().await;
    put(&market, 1..=100);
    let now = unix_now();
    market.change(|state| {
        // Over the budget of 20, and at system 2, which From does not pass: neither is kept.
        state.contracts.push((1, contract_json(101, AT, 50.0, now)));
        state
            .contracts
            .push((1, contract_json(102, 60_000_002, 5.0, now)));
        for id in [101, 102] {
            state.items.insert(id, items_json(&[(2, 1)]));
        }
    });
    let (engine, dir) = engine_on(&market, "background_order");
    // The scan asks for the newest contract only, since its count is 1.
    let loaded = scan(&engine, &asking_for(1), 20.0).await;
    assert_eq!(asked(&market, 0), [100]);
    let wanted = loaded
        .wanted
        .clone()
        .expect("a scan with contracts keeps its rules");
    assert_eq!(wanted.budget, 20.0);
    assert_eq!(wanted.regions, [1]);
    let before = market.server.requests().len();

    let mut fetching = Fetching::start(&engine, wanted, Pace::default());
    let first = fetching
        .until(|report| matches!(report, Report::Listed { .. }))
        .await;
    assert_eq!(
        first,
        Report::Listed {
            kept: 100,
            left: 99,
            failed_pages: 0
        }
    );
    fetching.until_waiting().await;
    // The chunks come one after the other, each the newest of what was left: 99 down to 60, then
    // 59 down to 20, then the rest. Within one the requests are 4 in flight, so in no fixed order.
    let all = asked(&market, before);
    assert_eq!(all.len(), 99, "once each, and not 101 or 102");
    let mut next = 99;
    for (number, chunk) in all.chunks(BACKGROUND_CHUNK).enumerate() {
        let mut sorted = chunk.to_vec();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let last = next - sorted.len() as i64 + 1;
        let expected: Vec<i64> = (last..=next).rev().collect();
        assert_eq!(sorted, expected, "chunk {}", number + 1);
        next = last - 1;
    }
    assert_eq!(next, 0);
    assert!(
        !fetching
            .seen
            .iter()
            .any(|report| matches!(report, Report::Held { .. })),
        "{:?}",
        fetching.seen
    );
    // The listing came from the cache: only the scan's request was made.
    assert_eq!(listings(&market), 1);
    // The next scan finds them all known and asks for none.
    let before = market.server.requests().len();
    let loaded = scan(&engine, &asking_for(1), 20.0).await;
    assert!(asked(&market, before).is_empty());
    let said = loaded.contracts.unwrap();
    assert_eq!((said.known, said.asked, said.waiting), (100, 0, 0));
    // Nor does one in another run, which finds them in the cache the fetch wrote.
    let later = engine_in(&market, &dir);
    let before = market.server.requests().len();
    let loaded = scan(&later, &asking_for(1), 20.0).await;
    assert!(asked(&market, before).is_empty());
    assert_eq!(loaded.contracts.unwrap().known, 100);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn it_reads_the_listing_again_once_its_pages_expire_and_a_gone_contract_is_asked_once() {
    let market = TestMarket::start().await;
    put(&market, 1..=3);
    market.change(|state| {
        // Contract 2 is gone: ESI answers 404, which is not kept in the cache.
        state.items.remove(&2);
        state.listing_lifetime = Some(2);
    });
    let (engine, dir) = engine_on(&market, "background_relist");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    assert_eq!(asked(&market, 0), [3]);
    let wanted = loaded.wanted.unwrap();
    let mut fetching = Fetching::start(&engine, wanted, quick());
    fetching.until_waiting().await;
    assert_eq!(listings(&market), 1, "the scan's pages were current");
    let mut first = asked(&market, 0);
    first.sort_unstable();
    assert_eq!(first, [1, 2, 3]);
    let last = fetching
        .seen
        .iter()
        .rev()
        .find(|report| matches!(report, Report::Asked { .. }));
    assert_eq!(
        last,
        Some(&Report::Asked {
            asked: 2,
            gone: 1,
            failed: 0,
            left: 0
        })
    );

    // A contract issued since is in the listing once its pages are read again, 2 s after.
    let issued = unix_now();
    market.change(|state| {
        state.contracts.push((1, contract_json(4, AT, 5.0, issued)));
        state.items.insert(4, items_json(&[(2, 1)]));
    });
    fetching
        .until(|report| matches!(report, Report::Listed { .. }))
        .await;
    assert_eq!(listings(&market), 2);
    fetching.until_waiting().await;
    let all = asked(&market, 0);
    assert_eq!(
        all.iter().filter(|&&id| id == 2).count(),
        1,
        "the gone contract is not asked for again: {all:?}"
    );
    assert_eq!(all.iter().filter(|&&id| id == 4).count(), 1, "{all:?}");
    assert_eq!(all.len(), 4, "{all:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn it_holds_while_few_errors_are_left_and_goes_on_when_the_window_resets() {
    let market = TestMarket::start().await;
    put(&market, 1..=6);
    // ESI says 5 errors are left, and that its window resets in 1 s.
    market.change(|state| state.error_limit = (5, 1));
    let (engine, dir) = engine_on(&market, "background_hold");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    assert_eq!(asked(&market, 0), [6]);
    let before = market.server.requests().len();
    let mut fetching = Fetching::start(&engine, loaded.wanted.unwrap(), Pace::default());
    let held = fetching
        .until(|report| matches!(report, Report::Held { .. }))
        .await;
    let Report::Held { errors, seconds } = held else {
        unreachable!()
    };
    assert_eq!(errors, 5);
    assert!(seconds <= 2, "{seconds}");
    // Nothing is asked for while it holds.
    market.change(|state| state.error_limit = (100, 55));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(asked(&market, before).is_empty());
    // Once the window has reset it asks for the rest.
    fetching.until_waiting().await;
    assert_eq!(asked(&market, before).len(), 5);
    // Its window has ended, so what it said no longer holds anything back.
    assert!(
        engine
            .client
            .errors_left_on(&items_path(1))
            .is_none_or(|(errors, _)| errors == 100)
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn it_does_not_hold_at_the_number_of_errors_it_keeps() {
    let market = TestMarket::start().await;
    put(&market, 1..=3);
    let keep = Pace::default().keep_errors;
    market.change(|state| state.error_limit = (keep, 30));
    let (engine, dir) = engine_on(&market, "background_keep");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    let mut fetching = Fetching::start(&engine, loaded.wanted.unwrap(), Pace::default());
    fetching.until_waiting().await;
    assert!(
        !fetching
            .seen
            .iter()
            .any(|report| matches!(report, Report::Held { .. })),
        "{:?}",
        fetching.seen
    );
    assert_eq!(asked(&market, 0).len(), 3);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn it_stops_after_two_server_errors_in_a_row_and_asks_for_no_more() {
    let market = TestMarket::start().await;
    put(&market, 1..=30);
    let (engine, dir) = engine_on(&market, "background_down");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    market.change(|state| state.down.push(("/contracts/public/items/", 502)));
    let before = market.server.requests().len();
    let mut fetching = Fetching::start(&engine, loaded.wanted.unwrap(), Pace::default());
    let stopped = fetching
        .until(|report| matches!(report, Report::Stopped(_)))
        .await;
    let Report::Stopped(Stop::NoAnswer { left }) = stopped else {
        panic!("{stopped:?}")
    };
    assert!(left >= 29 - ITEMS_AT_ONCE - 1, "{left}");
    let at_stop = asked(&market, before).len();
    assert!(at_stop <= ITEMS_AT_ONCE + 1, "{at_stop}");
    // It ended on its own, and nothing is asked for afterwards. The requests in flight at the
    // stop are dropped, but one already sent can reach the server after it returned, so what
    // comes later is held to those it had started: the first ITEMS_AT_ONCE and the one after the
    // first failure, the newest of the 29 not known, each once.
    tokio::time::timeout(Duration::from_secs(5), &mut fetching.task)
        .await
        .expect("it returns")
        .unwrap();
    let returned = market.server.requests().len();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let started: Vec<i64> = (0..=ITEMS_AT_ONCE as i64).map(|newer| 29 - newer).collect();
    let all = asked(&market, before);
    let mut once = all.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), all.len(), "{all:?}");
    assert!(all.iter().all(|id| started.contains(id)), "{all:?}");
    let late = market.targets(returned);
    assert_eq!(asked(&market, returned).len(), late.len(), "{late:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn failures_in_a_row_are_counted_across_the_calls_of_one_fetch() {
    let market = TestMarket::start().await;
    put(&market, 1..=2);
    market.change(|state| state.down.push(("/contracts/public/items/", 502)));
    let (engine, dir) = engine_on(&market, "background_across");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    let contracts = |ids: &[i64]| -> Vec<crate::esi::contracts::Contract> {
        let json = |id| serde_json::from_value(contract_json(id, AT, 5.0, unix_now())).unwrap();
        ids.iter().map(|&id| json(id)).collect()
    };
    drop(loaded);
    // One failure after one before is two in a row, and one alone is not.
    let client = &engine.client;
    let fetched = fetch_items_after(client, contracts(&[1]), 1, |_, _| (), |_, _| ()).await;
    assert!(fetched.stopped);
    assert_eq!(fetched.in_a_row, 2);
    let fetched = fetch_items_after(client, contracts(&[1]), 0, |_, _| (), |_, _| ()).await;
    assert!(!fetched.stopped);
    assert_eq!(fetched.in_a_row, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_scan_that_runs_beside_the_fetch_asks_for_no_contract_twice() {
    let market = TestMarket::start().await;
    put(&market, 1..=120);
    market.change(|state| state.delay = Duration::from_millis(10));
    let (engine, dir) = engine_on(&market, "background_race");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    let before = market.server.requests().len();
    let mut fetching = Fetching::start(&engine, loaded.wanted.unwrap(), Pace::default());
    // The fetch is in its second chunk when the scan starts, and is not stopped for it.
    fetching
        .until(|report| matches!(report, Report::Asked { .. }))
        .await;
    let loaded = scan(&engine, &asking_for(30), f64::INFINITY).await;
    let said = loaded.contracts.unwrap();
    assert!(said.known >= BACKGROUND_CHUNK, "{said:?}");
    fetching.until_waiting().await;
    let all = asked(&market, before);
    let mut times: HashMap<i64, usize> = HashMap::new();
    for id in &all {
        *times.entry(*id).or_default() += 1;
    }
    let twice: Vec<_> = times.iter().filter(|(_, times)| **times > 1).collect();
    assert!(twice.is_empty(), "asked for twice: {twice:?}");
    assert_eq!(all.len(), 119, "every contract but the scan's first, once");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_scan_alone_leaves_the_rest_for_a_later_scan() {
    // `--report` is one scan and nothing after it: only the view starts the fetch between scans.
    let market = TestMarket::start().await;
    put(&market, 1..=10);
    let (engine, dir) = engine_on(&market, "background_report");
    let loaded = scan(&engine, &asking_for(2), f64::INFINITY).await;
    assert_eq!(asked(&market, 0).len(), 2);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(asked(&market, 0).len(), 2);
    assert_eq!(loaded.contracts.unwrap().waiting, 8);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_scan_without_contracts_keeps_no_rules_for_it() {
    let market = TestMarket::start().await;
    put(&market, 1..=3);
    let (engine, dir) = engine_on(&market, "background_off");
    let query = Query {
        contracts: false,
        ..asking_for(1)
    };
    let loaded = scan(&engine, &query, f64::INFINITY).await;
    assert!(loaded.wanted.is_none());
    assert!(asked(&market, 0).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn it_stops_when_esi_answers_none_of_the_listing() {
    let market = TestMarket::start().await;
    put(&market, 1..=3);
    let (engine, dir) = engine_on(&market, "background_unavailable");
    let loaded = scan(&engine, &asking_for(1), f64::INFINITY).await;
    // The listing is current in the cache, so ask for it by dropping the cache's grace: a
    // second client on the same cache, whose pages are asked for once they are expired.
    market.change(|state| state.down.push(("/contracts/public/1/", 502)));
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        cache_dir: Some(dir.join("other")),
        retries: 0,
        ..EsiConfig::default()
    }));
    let other = Arc::new(Engine::new(statics(), client, &dir));
    let mut fetching = Fetching::start(&other, loaded.wanted.unwrap(), Pace::default());
    let stopped = fetching
        .until(|report| matches!(report, Report::Stopped(_)))
        .await;
    assert!(
        matches!(stopped, Report::Stopped(Stop::Unavailable(_))),
        "{stopped:?}"
    );
    assert!(stopped.log().unwrap().contains("ESI looks unavailable"));
    let _ = std::fs::remove_dir_all(dir);
}

/// How many contracts the snapshot holds, and their IDs.
fn in_data(loaded: &Loaded) -> Vec<i64> {
    let ids = loaded.snapshot.contracts.values().flatten();
    let mut ids: Vec<i64> = ids.map(|open| open.contract.contract_id).collect();
    ids.sort_unstable();
    ids
}

#[tokio::test]
async fn it_finds_contracts_with_items_that_are_open_and_not_in_the_data_and_add_found_adds_each_once()
 {
    let market = TestMarket::start().await;
    put(&market, 1..=10);
    let now = unix_now();
    market.change(|state| {
        // Gone: ESI answers 404. Over the budget of 20: not kept by the rules.
        state.items.remove(&3);
        state.contracts.push((1, contract_json(101, AT, 50.0, now)));
        state.items.insert(101, items_json(&[(2, 1)]));
    });
    let (engine, dir) = engine_on(&market, "background_found");
    let mut loaded = scan(&engine, &asking_for(1), 20.0).await;
    assert_eq!(in_data(&loaded), [10], "the scan asked for the newest");
    assert!(loaded.found.is_empty());
    let mut fetching = Fetching::start(&engine, loaded.wanted.clone().unwrap(), quick());
    fetching.until_waiting().await;
    // 9 asked for, one of them gone; the scan's own contract is not found again.
    assert_eq!(fetching.found.len(), 8);
    // The scan's data is that of the fetch's sink here, as the view hands it over.
    loaded.found = fetching.found.clone();
    let before = market.server.requests().len();
    assert_eq!(loaded.add_found(&engine.statics, unix_now()), 8);
    assert_eq!(in_data(&loaded), [1, 2, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(
        market.server.requests().len(),
        before,
        "adding asks for nothing"
    );
    // Nothing is held, and a second `a` adds none.
    assert_eq!(loaded.found.len(), 0);
    assert_eq!(loaded.add_found(&engine.statics, unix_now()), 0);
    assert_eq!(in_data(&loaded).len(), 9);
    // A contract the fetch reports again after it was added is not held again.
    let id = 5;
    let (contract, system, items) = {
        let held = loaded.snapshot.contracts.values().flatten();
        let open = held
            .into_iter()
            .find(|open| open.contract.contract_id == id);
        let open = open.unwrap().clone();
        (open.contract, open.system, open.items)
    };
    loaded.found.insert(OpenContract {
        contract,
        system,
        items,
    });
    assert_eq!(loaded.found.len(), 0);
    let _ = std::fs::remove_dir_all(dir);
}
