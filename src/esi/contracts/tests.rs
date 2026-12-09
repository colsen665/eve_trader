use super::*;
use crate::esi::cache::{Cache, key_of, scratch_dir};
use crate::esi::test_server::{Reply, Request, Server};
use crate::esi::{EsiConfig, Freshness, LONGEST_KEPT, ResponseSink, unix_now};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// A contract in the shape recalled from ESI's documentation, with fields not read here.
fn contract_json(id: i64, kind: &str, expires: &str) -> String {
    format!(
        r#"{{"buyout":null,"collateral":0.0,"contract_id":{id},"date_expired":"{expires}",
        "date_issued":"2026-12-01T10:00:00Z","days_to_complete":0,"end_location_id":60003760,
        "for_corporation":false,"issuer_corporation_id":98000001,"issuer_id":2112000001,
        "price":1500000.0,"reward":0.0,"start_location_id":60003760,"title":"Two things",
        "type":"{kind}","volume":12.5,"not_read_here":[1,2]}}"#
    )
}

fn item_json(record: i64, type_id: i32, included: bool) -> String {
    format!(
        r#"{{"is_included":{included},"item_id":{record},"quantity":3,"record_id":{record},
        "type_id":{type_id}}}"#
    )
}

fn contract(id: i64, date_expired: i64) -> Contract {
    let mut contract: Contract =
        serde_json::from_str(&contract_json(id, "item_exchange", "2026-12-31T10:00:00Z")).unwrap();
    contract.date_expired = date_expired;
    contract
}

fn client(base: &str, dir: Option<&std::path::Path>, expire: bool) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        cache_dir: dir.map(std::path::Path::to_path_buf),
        expire,
        ..EsiConfig::default()
    }))
}

fn requests_to(server: &Server, path: &str) -> Vec<Request> {
    server
        .requests()
        .into_iter()
        .filter(|request| request.target.starts_with(path))
        .collect()
}

/// The cache key of the first page of a contract's items.
fn items_key(base: &str, contract_id: i64) -> String {
    let url = format!("{base}/{}?page=1", items_path(contract_id));
    key_of(&url::Url::parse(&url).unwrap())
}

const DAY: i64 = 24 * 3600;

#[test]
fn a_contract_is_read_from_the_recalled_shape() {
    let read: Contract =
        serde_json::from_str(&contract_json(7, "item_exchange", "2026-12-31T10:00:00Z")).unwrap();
    assert_eq!(read.contract_id, 7);
    assert_eq!(read.kind, ContractType::ItemExchange);
    assert_eq!(read.price, Some(1_500_000.0));
    assert_eq!(read.volume, Some(12.5));
    assert_eq!(read.start_location_id, Some(60003760));
    assert_eq!(read.date_issued, Some(1_796_119_200));
    assert_eq!(read.date_expired, 1_798_711_200);
    assert_eq!(read.issuer_id, Some(2_112_000_001));
    assert_eq!(read.title.as_deref(), Some("Two things"));
    assert!(read.is_open_item_exchange());
}

#[test]
fn every_type_is_read_and_one_not_known_is_unknown() {
    let kind = |text: &str| {
        serde_json::from_str::<Contract>(&contract_json(1, text, "2026-12-31T10:00:00Z"))
            .unwrap()
            .kind
    };
    for known in [
        ContractType::ItemExchange,
        ContractType::Auction,
        ContractType::Courier,
        ContractType::Loan,
        ContractType::Unknown,
    ] {
        assert_eq!(kind(known.as_str()), known);
    }
    assert_eq!(kind("barter"), ContractType::Unknown);
}

#[test]
fn a_contract_with_only_its_id_and_expiry_is_read() {
    let read: Contract =
        serde_json::from_str(r#"{"contract_id":5,"date_expired":"2026-12-31T10:00:00Z"}"#).unwrap();
    assert_eq!(read.kind, ContractType::Unknown);
    assert_eq!(
        (read.price, read.date_issued, &read.title),
        (None, None, &None)
    );
    assert!(!read.for_corporation, "open when it does not say");
    let for_corporation = r#"{"contract_id":5,"date_expired":"2026-12-31T10:00:00Z",
        "type":"item_exchange","for_corporation":true}"#;
    let read: Contract = serde_json::from_str(for_corporation).unwrap();
    assert!(!read.is_open_item_exchange());
    assert!(serde_json::from_str::<Contract>(r#"{"contract_id":5}"#).is_err());
    let bad_time = r#"{"contract_id":5,"date_expired":"2026-12-31T10:00:00Z","date_issued":"x"}"#;
    assert!(serde_json::from_str::<Contract>(bad_time).is_err());
}

#[test]
fn an_item_is_read_with_its_flags_or_without() {
    let read: ContractItem = serde_json::from_str(&item_json(11, 34, true)).unwrap();
    assert_eq!((read.type_id, read.quantity), (34, 3));
    assert!(read.is_included && !read.is_blueprint_copy && !read.is_singleton);
    let copy = r#"{"is_blueprint_copy":true,"is_included":true,"item_id":1040000000001,
        "material_efficiency":10,"quantity":1,"record_id":12,"runs":20,"time_efficiency":20,
        "type_id":691,"is_singleton":true}"#;
    let read: ContractItem = serde_json::from_str(copy).unwrap();
    assert!(read.is_blueprint_copy && read.is_singleton);
    let bare: ContractItem =
        serde_json::from_str(r#"{"type_id":34,"quantity":1,"is_included":false}"#).unwrap();
    assert!(!bare.is_included && !bare.is_blueprint_copy);
}

#[tokio::test]
async fn a_regions_contracts_are_read_page_by_page() {
    let server = Server::start(|request| {
        let id = i64::from(request.page()) * 10;
        let body = format!(
            "[{},{}]",
            contract_json(id, "item_exchange", "2026-12-31T10:00:00Z"),
            contract_json(id + 1, "courier", "2026-12-31T10:00:00Z")
        );
        Reply::new(200, body).header("x-pages", 2)
    })
    .await;
    let client = client(&server.base, None, false);
    let path = contracts_path(10000002);
    let first = client
        .page::<Contract>(&path, &[], 1, Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(first.pages, 2);
    let ids: Vec<i64> = first.items.iter().map(|c| c.contract_id).collect();
    assert_eq!(ids, [10, 11]);
    let second = client
        .page::<Contract>(&path, &[], 2, Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(second.items[1].kind, ContractType::Courier);
    let targets: Vec<String> = server.requests().into_iter().map(|r| r.target).collect();
    assert_eq!(
        targets,
        [
            "/contracts/public/10000002/?page=1",
            "/contracts/public/10000002/?page=2"
        ]
    );
}

#[tokio::test]
async fn a_contracts_items_are_read_from_every_page() {
    let server = Server::start(|request| {
        let record = i64::from(request.page());
        let body = format!("[{}]", item_json(record, 33 + record as i32, record == 1));
        Reply::new(200, body).header("x-pages", 2)
    })
    .await;
    let client = client(&server.base, None, false);
    let items = contract_items(&client, &contract(77, unix_now() + 3600))
        .await
        .unwrap();
    let Items::Listed(items) = items else {
        panic!("listed: {items:?}")
    };
    let types: Vec<i32> = items.iter().map(|item| item.type_id).collect();
    assert_eq!(types, [34, 35]);
    assert!(items[0].is_included && !items[1].is_included);
    let targets: Vec<String> = server.requests().into_iter().map(|r| r.target).collect();
    assert_eq!(
        targets,
        [
            "/contracts/public/items/77/?page=1",
            "/contracts/public/items/77/?page=2"
        ]
    );
}

#[tokio::test]
async fn a_contract_whose_pages_stop_partway_is_gone_and_none_of_its_pages_is_kept() {
    // Three pages are announced. Page 2 of contract 1 is a 204, of 2 a 403, of 3 a 404, of 4 a
    // page with no items; contract 5 answers every page.
    let dir = scratch_dir("contract_items_partway");
    let server = Server::start(|request| {
        let id: i64 = request.target.split('/').nth(4).unwrap().parse().unwrap();
        let page = i64::from(request.page());
        let items =
            Reply::new(200, format!("[{}]", item_json(page, 34, true))).header("x-pages", 3);
        match (id, page) {
            (_, 1) | (5, _) => items,
            (1, _) => Reply::new(204, ""),
            (2, _) => Reply::new(403, "{}"),
            (3, _) => Reply::new(404, "{}"),
            _ => Reply::new(200, "[]").header("x-pages", 3),
        }
    })
    .await;
    let client = client(&server.base, Some(&dir), false);
    let expires = unix_now() + 3600;
    for (id, status) in [(1, 204), (2, 403), (3, 404), (4, 200)] {
        let items = contract_items(&client, &contract(id, expires)).await;
        assert_eq!(items.unwrap(), Items::Gone { status }, "contract {id}");
        let asked = requests_to(&server, &format!("/contracts/public/items/{id}/"));
        assert_eq!(
            asked.len(),
            2,
            "contract {id}: no page after the one that stopped"
        );
        assert_eq!(cached_items(&client, &contract(id, expires)).await, None);
    }
    let whole = contract_items(&client, &contract(5, expires))
        .await
        .unwrap();
    let Items::Listed(whole) = whole else {
        panic!("listed: {whole:?}")
    };
    assert_eq!(whole.len(), 3);
    let (cache, base) = (&Cache::new(&dir), &server.base);
    // Whether a page is stored, and until when it is kept.
    let stored = |id: i64, page: u32| async move {
        let url = format!("{base}/{}?page={page}", items_path(id));
        let entry = cache.read(&key_of(&url::Url::parse(&url).unwrap())).await;
        entry.map(|entry| entry.meta.keep_until)
    };
    for id in 1..=4 {
        assert_eq!(stored(id, 1).await, Some(None), "contract {id}");
    }
    assert_eq!(stored(1, 2).await, Some(None), "the 204 of page 2");
    assert_eq!(stored(5, 2).await, Some(Some(expires)));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_204_403_or_404_on_the_items_is_a_contract_gone_not_an_error() {
    let server = Server::start(|request| {
        let status = match request.target.split('/').nth(4) {
            Some("1") => 204,
            Some("2") => 403,
            _ => 404,
        };
        Reply::new(status, "")
    })
    .await;
    let client = client(&server.base, None, false);
    let expires = unix_now() + 3600;
    for (id, status) in [(1, 204), (2, 403), (3, 404)] {
        let items = contract_items(&client, &contract(id, expires)).await;
        assert_eq!(items.unwrap(), Items::Gone { status }, "contract {id}");
    }
    assert_eq!(server.requests().len(), 3, "none of them is retried");
}

#[tokio::test]
async fn a_contract_gone_at_the_error_limit_is_still_gone_and_the_limit_holds() {
    let server = Server::start(|_| {
        Reply::new(404, "")
            .header("x-esi-error-limit-remain", 0)
            .header("x-esi-error-limit-reset", 1)
    })
    .await;
    let client = client(&server.base, None, false);
    let items = contract_items(&client, &contract(3, unix_now() + 3600)).await;
    assert_eq!(items.unwrap(), Items::Gone { status: 404 });
    assert!(client.limits.held_until().is_some());
}

#[tokio::test]
async fn a_server_error_on_the_items_is_an_error_that_counts_as_unanswered() {
    let server = Server::start(|_| Reply::new(502, "{}")).await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        retries: 0,
        ..EsiConfig::default()
    }));
    let error = contract_items(&client, &contract(1, unix_now() + 3600))
        .await
        .unwrap_err();
    assert!(error.is_unanswered(), "{error}");
}

#[tokio::test]
async fn the_items_are_kept_until_the_contract_expires_and_not_asked_for_again() {
    let dir = scratch_dir("contract_items_kept");
    // ESI's own cache time is a second, so only the contract's expiry keeps them.
    let server = Server::start(|request| match request.target.split('/').nth(4) {
        Some("9") => Reply::new(204, "").header("expires", "Tue, 08 Dec 2026 10:00:01 GMT"),
        _ => Reply::new(200, format!("[{}]", item_json(1, 34, true)))
            .header("date", "Tue, 08 Dec 2026 10:00:00 GMT")
            .header("expires", "Tue, 08 Dec 2026 10:00:01 GMT"),
    })
    .await;
    let lasting = contract(1, unix_now() + 30 * DAY);
    let over = contract(2, unix_now() - 60);
    let gone = contract(9, unix_now() + 3600);
    for expire in [false, true] {
        // A new client each time, as a new run, and one with --expire.
        let client = client(&server.base, Some(&dir), expire);
        for contract in [&lasting, &over, &gone] {
            contract_items(&client, contract).await.unwrap();
        }
        tokio::time::sleep(Duration::from_millis(1100)).await;
    }
    let asked = |id: i64| requests_to(&server, &format!("/contracts/public/items/{id}/")).len();
    assert_eq!(asked(1), 1, "kept until the contract expires");
    assert_eq!(asked(9), 1, "a contract seen gone is kept as gone");
    assert_eq!(asked(2), 2, "an expired contract's items are not kept");

    // ESI's expiry is kept beside the contract's, and the cache does not prune the entry before.
    let cache = Cache::new(&dir);
    let key = items_key(&server.base, 1);
    let kept = cache.read(&key).await.unwrap();
    assert_eq!(kept.meta.keep_until, Some(lasting.date_expired));
    assert!(kept.meta.expires <= unix_now() + 1, "{}", kept.meta.expires);
    let days = |count: i64| SystemTime::now() + Duration::from_secs((count * DAY) as u64);
    cache.prune_at(days(8)).await.unwrap();
    assert!(cache.read(&key).await.is_some(), "kept past 7 days");
    cache.prune_at(days(31)).await.unwrap();
    assert!(cache.read(&key).await.is_none(), "pruned once it expired");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_expiry_far_off_is_kept_no_longer_than_the_bound() {
    let dir = scratch_dir("contract_items_bound");
    let server = Server::start(|_| Reply::new(200, format!("[{}]", item_json(1, 34, true)))).await;
    let client = client(&server.base, Some(&dir), false);
    let far = contract(1, unix_now() + 10 * LONGEST_KEPT);
    contract_items(&client, &far).await.unwrap();
    let cache = Cache::new(&dir);
    let kept = cache.read(&items_key(&server.base, 1)).await.unwrap();
    let until = kept.meta.keep_until.unwrap();
    assert!(until <= unix_now() + LONGEST_KEPT, "{until}");
    assert!(until > unix_now() + LONGEST_KEPT - 60, "{until}");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn items_that_do_not_read_are_not_kept_and_are_asked_for_again() {
    let dir = scratch_dir("contract_items_unread");
    // A response that is not current at once, so only keeping it would answer from the cache.
    let server = Server::start(|request| {
        let body = match request.index {
            0 => "[{\"type_id\":\"not a number\"}]".to_string(),
            _ => format!("[{}]", item_json(1, 34, true)),
        };
        Reply::new(200, body)
            .header("date", "Tue, 08 Dec 2026 10:00:00 GMT")
            .header("expires", "Tue, 08 Dec 2026 10:00:00 GMT")
    })
    .await;
    let lasting = contract(1, unix_now() + 30 * DAY);
    let first = contract_items(&client(&server.base, Some(&dir), false), &lasting).await;
    assert!(matches!(first, Err(EsiError::Deserialize(_))), "{first:?}");
    let kept = Cache::new(&dir).read(&items_key(&server.base, 1)).await;
    assert_eq!(kept.unwrap().meta.keep_until, None);
    let second = contract_items(&client(&server.base, Some(&dir), false), &lasting).await;
    assert!(matches!(second, Ok(Items::Listed(ref items)) if items.len() == 1));
    assert_eq!(server.requests().len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn each_route_has_its_own_rate_limit_group_entry_and_its_own_tokens() {
    let server = Server::start(|request| {
        let (group, remaining, body) = if request.target.contains("/items/") {
            (
                "contract-items",
                900,
                format!("[{}]", item_json(1, 34, true)),
            )
        } else {
            (
                "contract-list",
                5000,
                format!("[{}]", contract_json(1, "auction", "2026-12-31T10:00:00Z")),
            )
        };
        Reply::new(200, body)
            .header("x-ratelimit-group", group)
            .header("x-ratelimit-limit", "6000/15m")
            .header("x-ratelimit-remaining", remaining)
            .header("x-ratelimit-used", 2)
    })
    .await;
    let seen: Arc<Mutex<Vec<(String, u16, String)>>> = Arc::default();
    let sink = seen.clone();
    let client = EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        on_response: Some(Arc::new(
            move |path: &str, status: u16, headers: &reqwest::header::HeaderMap| {
                let group = headers["x-ratelimit-group"].to_str().unwrap().to_string();
                sink.lock().unwrap().push((path.to_string(), status, group));
            },
        ) as ResponseSink),
        ..EsiConfig::default()
    });
    for region in [10000002, 10000043] {
        client
            .page::<Contract>(&contracts_path(region), &[], 1, Freshness::Cached)
            .await
            .unwrap();
    }
    contract_items(&client, &contract(5, unix_now() + 3600))
        .await
        .unwrap();

    let list = client.budget_of(&contracts_path(10000002)).unwrap();
    let items = client.budget_of(&items_path(6)).unwrap();
    assert_eq!(
        (list.group.as_str(), list.remaining),
        ("contract-list", 5000)
    );
    assert_eq!(
        (items.group.as_str(), items.remaining),
        ("contract-items", 900)
    );
    assert_eq!(client.budget_of(&contracts_path(1)), Some(list));
    assert!(client.budget_of("markets/10000002/orders/").is_none());

    let spent = client.spent_on(&contracts_path(1));
    assert_eq!((spent.tokens, spent.responses), (4, 2), "both regions");
    let spent = client.spent_on(&items_path(1));
    assert_eq!((spent.tokens, spent.responses), (2, 1));
    assert_eq!(client.stats().tokens, 6, "every route in the client's sum");

    let seen = seen.lock().unwrap().clone();
    let seen: Vec<(&str, u16, &str)> = seen
        .iter()
        .map(|(path, status, group)| (path.as_str(), *status, group.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            ("/contracts/public/10000002/", 200, "contract-list"),
            ("/contracts/public/10000043/", 200, "contract-list"),
            ("/contracts/public/items/5/", 200, "contract-items"),
        ]
    );
}

#[test]
fn each_route_has_its_own_key() {
    use crate::esi::limits::route_of;
    let list = route_of("GET", &format!("/{}", contracts_path(10000002)));
    let items = route_of("GET", &format!("/{}", items_path(194_000_000)));
    assert_eq!(list, "GET contracts/public/{id}");
    assert_eq!(items, "GET contracts/public/items/{id}");
    assert_eq!(
        list,
        route_of("GET", &format!("/{}", contracts_path(10000043)))
    );
    assert_eq!(items, route_of("GET", &format!("/{}", items_path(1))));
}

#[tokio::test]
async fn kept_items_are_known_from_the_cache_alone_and_others_are_not() {
    let server = Server::start(|request| match request.target.split('/').nth(4) {
        Some("1") => Reply::new(204, ""),
        Some("3") => Reply::new(404, ""),
        _ => {
            let record = i64::from(request.page());
            let body = format!("[{}]", item_json(record, 33 + record as i32, true));
            Reply::new(200, body).header("x-pages", 2)
        }
    })
    .await;
    let dir = scratch_dir("contracts_cached_items");
    let kept = client(&server.base, Some(&dir), false);
    let expires = unix_now() + 3600;
    for id in [1, 2, 3] {
        assert_eq!(cached_items(&kept, &contract(id, expires)).await, None);
    }
    assert!(server.requests().is_empty(), "nothing is asked of ESI");
    let mut asked = Vec::new();
    for id in [1, 2, 3] {
        asked.push(contract_items(&kept, &contract(id, expires)).await.unwrap());
    }
    let before = server.requests().len();
    let known = |id| {
        let kept = kept.clone();
        async move { cached_items(&kept, &contract(id, expires)).await }
    };
    assert_eq!(known(1).await, Some(asked[0].clone()));
    assert_eq!(known(2).await, Some(asked[1].clone()));
    let Some(Items::Listed(items)) = known(2).await else {
        panic!("listed");
    };
    assert_eq!(items.len(), 2, "every page");
    assert_eq!(known(3).await, None, "a 404 is not kept");
    assert_eq!(server.requests().len(), before);
    // Without a cache nothing is known.
    let bare = client(&server.base, None, false);
    contract_items(&bare, &contract(2, expires)).await.unwrap();
    assert_eq!(cached_items(&bare, &contract(2, expires)).await, None);
    // Nor once the contract has expired.
    let ending = contract(4, unix_now() + 2);
    contract_items(&kept, &ending).await.unwrap();
    assert!(cached_items(&kept, &ending).await.is_some());
    tokio::time::sleep(Duration::from_millis(2100)).await;
    assert_eq!(cached_items(&kept, &ending).await, None);
}
