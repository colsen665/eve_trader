use super::*;
use crate::esi::contracts::ContractItem;
use crate::esi::contracts::ContractType;
use crate::graph::tests::world;
use crate::market::snapshot::{OpenContract, Snapshot};

const NOW: i64 = 1_000_000;

fn contract(id: i64, location: i64, issued: Option<i64>) -> Contract {
    Contract {
        contract_id: id,
        kind: ContractType::ItemExchange,
        price: Some(100.0),
        volume: None,
        start_location_id: Some(location),
        date_issued: issued,
        date_expired: NOW + 1,
        for_corporation: false,
        issuer_id: None,
        title: None,
    }
}

/// Systems 1 and 2, a station each; system 1 passes From, and a structure in it has orders.
fn passes(contract: &Contract, budget: f64, structures: bool) -> Option<i32> {
    let statics = world(&[(1, 0.9, 1), (2, 0.9, 1)], &[]);
    let sources = HashSet::from([1]);
    let structure_systems = HashMap::from([(FIRST_STRUCTURE_ID + 5, 1)]);
    let rules = Rules {
        now: NOW,
        budget,
        structures,
        sources: &sources,
        statics: &statics,
        structure_systems: &structure_systems,
    };
    rules.system(contract)
}

#[test]
fn a_contract_passes_the_rules_of_adr_0030_before_its_items_are_known() {
    let at = |location| contract(1, location, Some(NOW));
    assert_eq!(passes(&at(60_000_001), 100.0, false), Some(1));
    assert_eq!(
        passes(&at(60_000_001), 99.0, false),
        None,
        "over the budget"
    );
    assert_eq!(
        passes(&at(60_000_002), 1e9, false),
        None,
        "not passed by From"
    );
    assert_eq!(
        passes(&at(60_000_009), 1e9, false),
        None,
        "not a known station"
    );
    let structure = at(FIRST_STRUCTURE_ID + 5);
    assert_eq!(passes(&structure, 1e9, false), None, "structures are off");
    assert_eq!(passes(&structure, 1e9, true), Some(1));
    assert_eq!(
        passes(&at(FIRST_STRUCTURE_ID + 6), 1e9, true),
        None,
        "no orders there"
    );
    for change in [
        |c: &mut Contract| c.kind = ContractType::Auction,
        |c: &mut Contract| c.kind = ContractType::Courier,
        |c: &mut Contract| c.for_corporation = true,
        |c: &mut Contract| c.date_expired = NOW,
        |c: &mut Contract| c.price = None,
        |c: &mut Contract| c.start_location_id = None,
    ] {
        let mut changed = at(60_000_001);
        change(&mut changed);
        assert_eq!(passes(&changed, 1e9, true), None, "{changed:?}");
    }
}

#[test]
fn the_newest_are_first_and_those_without_a_time_last_by_falling_id() {
    let mut contracts: Vec<(Contract, i32)> = [
        (1, Some(10)),
        (2, None),
        (3, Some(30)),
        (4, Some(10)),
        (5, None),
    ]
    .into_iter()
    .map(|(id, issued)| (contract(id, 60_000_001, issued), 1))
    .collect();
    newest_first(&mut contracts);
    let ids: Vec<i64> = contracts.iter().map(|(c, _)| c.contract_id).collect();
    assert_eq!(ids, [3, 4, 1, 5, 2]);
}

fn open(id: i64, items: Vec<ContractItem>) -> OpenContract {
    OpenContract {
        contract: contract(id, 60_000_001, Some(NOW)),
        system: 1,
        items,
    }
}

fn item(type_id: i32, is_included: bool) -> ContractItem {
    ContractItem {
        type_id,
        quantity: 1,
        is_included,
        is_singleton: false,
        is_blueprint_copy: false,
    }
}

#[test]
fn the_snapshot_keeps_contracts_by_place_once_and_counts_those_asking_for_items() {
    let mut snapshot = Snapshot::default();
    let mut auction = open(4, vec![item(1, true)]);
    auction.contract.kind = ContractType::Auction;
    snapshot.add_contracts([
        open(3, vec![item(1, true)]),
        open(1, vec![item(1, true), item(2, false)]),
        open(2, vec![item(1, true)]),
        auction,
    ]);
    snapshot.add_contracts([open(3, vec![item(9, true)])]);
    let ids: Vec<i64> = snapshot.contracts[&60_000_001]
        .iter()
        .map(|open| open.contract.contract_id)
        .collect();
    assert_eq!(ids, [2, 3], "in order of ID, the first kept");
    assert_eq!(snapshot.contracts[&60_000_001][1].items[0].type_id, 1);
    assert_eq!(snapshot.left_out.contracts_asking, 1);
    assert_eq!(snapshot.contract_count(), 2);
}

#[tokio::test]
async fn item_requests_stop_only_after_failures_in_a_row() {
    use crate::esi::test_server::{Reply, Server};
    use crate::esi::{EsiConfig, unix_now};
    use std::time::Duration;
    // Contract 10 fails at once, 1 last of all, and the others answer between them.
    let server = Server::start(|request| match request.target.split('/').nth(4) {
        Some("10") => Reply::new(502, "{}"),
        Some("1") => Reply::new(502, "{}").delay(Duration::from_millis(300)),
        _ => Reply::new(200, "[]")
            .header("x-pages", 1)
            .delay(Duration::from_millis(30)),
    })
    .await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        retries: 0,
        ..EsiConfig::default()
    }));
    let contracts = (1..=10)
        .rev()
        .map(|id| Contract {
            date_expired: unix_now() + 3600,
            ..contract(id, 60_000_001, None)
        })
        .collect();
    let fetched = fetch_items(&client, contracts, |_, _| ()).await;
    assert!(!fetched.stopped);
    assert_eq!((fetched.failed, fetched.items.len()), (2, 8));
    assert_eq!(fetched.not_asked, 0);
}

#[test]
fn a_new_listing_leaves_out_the_contracts_it_no_longer_has_and_dates_them() {
    let mut snapshot = Snapshot::default();
    snapshot.add_contracts([
        open(1, vec![item(1, true)]),
        open(2, vec![item(1, true)]),
        open(3, vec![item(1, true)]),
    ]);
    snapshot.contracts_as_of.insert(1, 100);
    let listing = RegionContracts {
        region: 1,
        contracts: vec![contract(1, 60_000_001, None), contract(3, 60_000_001, None)],
        as_of: Some(200),
        pages: 1,
        failed: Vec::new(),
    };
    snapshot.keep_listed(&listing, 60_000_001).unwrap();
    let ids: Vec<i64> = snapshot.contracts[&60_000_001]
        .iter()
        .map(|open| open.contract.contract_id)
        .collect();
    assert_eq!(ids, [1, 3]);
    assert_eq!(snapshot.contracts_as_of[&1], 200);
    // A listing with a page that failed changes nothing.
    let failed = RegionContracts {
        contracts: Vec::new(),
        as_of: Some(300),
        failed: vec![(2, "502".to_string())],
        ..listing
    };
    assert!(snapshot.keep_listed(&failed, 60_000_001).is_err());
    assert_eq!(snapshot.contract_count(), 2);
    assert_eq!(snapshot.contracts_as_of[&1], 200);
}

#[tokio::test]
async fn a_listing_is_as_old_as_its_oldest_page() {
    use crate::esi::EsiConfig;
    use crate::esi::test_server::{Reply, Server};
    let server = Server::start(|request| {
        let time = match request.page() {
            1 => "Tue, 01 Dec 2026 10:05:00 GMT",
            _ => "Tue, 01 Dec 2026 10:00:00 GMT",
        };
        let body = r#"[{"contract_id":1,"date_expired":"2026-12-31T10:00:00Z"}]"#;
        Reply::new(200, body)
            .header("x-pages", 2)
            .header("last-modified", time)
    })
    .await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        ..EsiConfig::default()
    }));
    let found = listed(&client, &[10000002], Freshness::Cached, &Watch::new(1)).await;
    let oldest = chrono::DateTime::parse_from_rfc2822("Tue, 01 Dec 2026 10:00:00 GMT").unwrap();
    assert_eq!(found[0].as_of, Some(oldest.timestamp()));
    assert_eq!(
        found[0].contracts.len(),
        1,
        "the same contract on both pages, once"
    );
}

#[tokio::test]
async fn a_region_that_says_it_has_too_many_pages_of_contracts_fails_without_asking_for_them() {
    use crate::esi::test_server::{Reply, Server};
    use crate::esi::{EsiConfig, MOST_PAGES};
    let server = Server::start(|request| {
        let pages = match request.target.contains("/10000002/") {
            true => MOST_PAGES + 1,
            false => 1,
        };
        Reply::new(200, "[]").header("x-pages", pages)
    })
    .await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        ..EsiConfig::default()
    }));
    let watch = Watch::new(2);
    let found = listed(&client, &[10000002, 10000043], Freshness::Cached, &watch).await;
    assert_eq!(server.requests().len(), 2);
    assert_eq!(found[0].failed.len(), 1);
    assert!(
        found[0].failed[0].1.contains("pages"),
        "{:?}",
        found[0].failed
    );
    assert!(found[1].failed.is_empty());
}

#[tokio::test]
async fn item_requests_stop_at_the_second_failure_in_a_row() {
    use crate::esi::test_server::{Reply, Server};
    use crate::esi::{EsiConfig, unix_now};
    let server = Server::start(|_| Reply::new(502, "{}")).await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        retries: 0,
        ..EsiConfig::default()
    }));
    let contracts = (1..=10)
        .map(|id| Contract {
            date_expired: unix_now() + 3600,
            ..contract(id, 60_000_001, None)
        })
        .collect();
    let fetched = fetch_items(&client, contracts, |_, _| ()).await;
    assert!(fetched.stopped);
    assert_eq!((fetched.failed, fetched.items.len()), (UNANSWERED, 0));
    assert_eq!(fetched.not_asked, 10 - UNANSWERED);
}

#[test]
fn the_scans_counts_are_a_line_for_the_log_and_a_stopped_fetch_is_seen() {
    let scan = ContractScan {
        budget: f64::INFINITY,
        regions: 2,
        pages: 36,
        failed_pages: 1,
        listed: 29_000,
        eligible: 26_300,
        known: 1_200,
        asked: 500,
        gone: 3,
        failed: 4,
        waiting: 24_600,
        stopped: false,
    };
    assert_eq!(
        scan.text(),
        "Contracts: 36 pages of 2 regions, 1 failed; 29,000 item exchanges listed, 26,300 kept \
         by the rules, 1,200 with items known before; items asked for 500, 3 gone, 4 failed; \
         24,600 left for later scans"
    );
    let stopped = ContractScan {
        stopped: true,
        ..scan.clone()
    };
    let text = stopped.text();
    assert!(text.starts_with(&scan.text()), "{text}");
    assert!(
        text.ends_with("; the item requests stopped, since ESI looked unavailable"),
        "{text}"
    );
}

#[test]
fn a_scan_that_lost_contracts_warns_and_one_that_lost_none_does_not() {
    let clean = ContractScan {
        listed: 5,
        eligible: 5,
        asked: 5,
        ..ContractScan::default()
    };
    assert!(clean.warnings().is_empty());
    for count in [1, 2] {
        let pages = ContractScan {
            failed_pages: count,
            ..clean.clone()
        };
        assert_eq!(
            pages.warnings(),
            [format!(
                "{count} pages of contracts failed, so the contracts on them were not searched"
            )]
        );
        let failed = ContractScan {
            failed: count,
            ..clean.clone()
        };
        assert_eq!(
            failed.warnings(),
            [format!(
                "The items of {count} contracts could not be fetched, so they were not searched"
            )]
        );
    }
    // A stop names the contracts that wait, and those that failed before it as well.
    let stopped = ContractScan {
        failed: 3,
        stopped: true,
        waiting: 7,
        ..clean
    };
    assert_eq!(
        stopped.warnings(),
        [
            "The items of 3 contracts could not be fetched, so they were not searched",
            "The requests for contracts' items stopped, since ESI looked unavailable; 7 \
             contracts wait for a later scan"
        ]
    );
}

#[test]
fn the_fetch_between_scans_says_where_it_stands_and_logs_only_what_changes_its_course() {
    let listed = Report::Listed {
        kept: 1_500,
        left: 1_200,
        failed_pages: 0,
    };
    assert_eq!(listed.line(), "Contract items: 1,200 left to fetch");
    assert_eq!(
        listed.log().unwrap(),
        "Contracts in the background: 1,500 kept by the last scan's rules, 1,200 without items \
         known"
    );
    let failed = Report::Listed {
        kept: 3,
        left: 0,
        failed_pages: 2,
    };
    assert_eq!(failed.line(), "Contract items: none left to fetch");
    assert!(
        failed
            .log()
            .unwrap()
            .ends_with("; 2 pages of the listing failed")
    );
    let asked = Report::Asked {
        asked: 40,
        gone: 1,
        failed: 2,
        left: 1_160,
    };
    assert_eq!(
        asked.line(),
        "Contract items: 1,160 left, 40 asked for, 1 gone, 2 failed"
    );
    assert_eq!(asked.log(), None, "each answer would fill the log");
    let held = Report::Held {
        errors: 12,
        seconds: 41,
    };
    assert_eq!(
        held.line(),
        "Contract items: held 41 s, ESI has 12 errors left in its window"
    );
    assert_eq!(held.log(), Some(held.line()));
    let waiting = Report::Waiting {
        at: 11 * 3600 + 4 * 60 + 59,
    };
    assert!(
        waiting.line().ends_with("listed again from 11:04 UTC"),
        "{}",
        waiting.line()
    );
    let stopped = Report::Stopped(Stop::NoAnswer { left: 9 });
    assert_eq!(
        stopped.line(),
        "Contract items: stopped after 2 server errors in a row, 9 left. A scan starts it again"
    );
    let unavailable = Report::Stopped(Stop::Unavailable(Unavailable { failed: 2, at: 0 }));
    assert!(unavailable.line().ends_with("A scan starts it again"));
    assert!(unavailable.log().unwrap().contains("ESI looks unavailable"));
}
