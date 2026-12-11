use super::cache::scratch_dir;
use super::test_server::{Reply, Request, Server};
use super::*;

fn client(base: &str) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        bearer_https_only: false,
        ..EsiConfig::default()
    }))
}

fn cached_client(base: &str, dir: &std::path::Path) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        cache_dir: Some(dir.to_path_buf()),
        bearer_https_only: false,
        ..EsiConfig::default()
    }))
}

async fn get(client: &EsiClient) -> Result<Vec<i32>, EsiError> {
    client.get("things/1/", &[], Freshness::Cached).await
}

/// The gaps between the requests' arrivals.
fn gaps(requests: &[Request]) -> Vec<Duration> {
    requests
        .windows(2)
        .map(|pair| pair[1].arrived - pair[0].arrived)
        .collect()
}

#[tokio::test]
async fn the_user_agent_names_the_program_its_version_and_the_repository_and_no_one() {
    let server = Server::start(|_| Reply::new(200, "[1]")).await;
    get(&client(&server.base)).await.unwrap();
    let agent = &server.requests()[0].headers["user-agent"];
    assert_eq!(
        agent,
        &format!(
            "eve_trader/{} (+{})",
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_REPOSITORY")
        )
    );
    assert!(agent.ends_with(" (+https://github.com/colsen665/eve_trader)"));
    assert!(!agent.contains('@'));
}

#[test]
fn the_browser_sends_the_user_agent_as_x_user_agent() {
    assert_eq!(user_agent_header(false), USER_AGENT_HEADER);
    assert_eq!(user_agent_header(false).as_str(), "user-agent");
    assert_eq!(user_agent_header(true).as_str(), "x-user-agent");
}

#[tokio::test]
async fn a_429_with_retry_after_holds_and_then_retries() {
    let server = Server::start(|request| match request.index {
        0 => Reply::new(429, "{}")
            .budget("100/10s", 0)
            .header("retry-after", 1),
        _ => Reply::new(200, "[7]").budget("100/10s", 50),
    })
    .await;
    assert_eq!(get(&client(&server.base)).await.unwrap(), [7]);
    let gap = gaps(&server.requests())[0];
    assert!(
        gap >= Duration::from_millis(1900),
        "held for Retry-After and a second: {gap:?}"
    );
}

#[tokio::test]
async fn a_hold_keeps_back_other_requests() {
    let server = Server::start(|request| match request.index {
        0 => Reply::new(429, "{}").header("retry-after", 1),
        _ => Reply::new(200, "[7]"),
    })
    .await;
    let client = client(&server.base);
    let (first, second) = tokio::join!(get(&client), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        get(&client).await
    });
    assert!(first.is_ok() && second.is_ok());
    let gap = gaps(&server.requests())[0];
    assert!(
        gap >= Duration::from_millis(1900),
        "the second waited too: {gap:?}"
    );
}

#[tokio::test]
async fn a_429_without_retry_after_backs_off_alone() {
    let server = Server::start(|request| match request.index {
        0 => Reply::new(429, "{}"),
        _ => Reply::new(200, "[7]"),
    })
    .await;
    let client = client(&server.base);
    assert_eq!(get(&client).await.unwrap(), [7]);
    assert!(client.limits.held_until().is_none());
}

/// Four requests, three of them at once, on a budget that is low from the first answer on.
async fn four_on_a_low_budget(answer_after: Duration) -> Server {
    let server = Server::start(move |_| {
        Reply::new(200, "[1]")
            .budget("100/10s", 5)
            .delay(answer_after)
    })
    .await;
    let client = client(&server.base);
    get(&client).await.unwrap();
    tokio::join!(
        async { get(&client).await.unwrap() },
        async { get(&client).await.unwrap() },
        async { get(&client).await.unwrap() },
    );
    server
}

#[tokio::test]
async fn a_low_budget_spaces_requests() {
    // 100 tokens per 10 s at two per request is one request per 200 ms. Only the first and last
    // are compared: the gaps between jitter under load, and without spacing they are all near zero.
    let server = four_on_a_low_budget(Duration::ZERO).await;
    let gaps = gaps(&server.requests());
    let spread: Duration = gaps[1..].iter().sum();
    assert!(spread >= Duration::from_millis(300), "{gaps:?}");
}

#[tokio::test]
async fn a_low_budget_sends_one_request_at_a_time() {
    // The answers take longer than the spacing, so it is the gate that keeps one in flight.
    let server = four_on_a_low_budget(Duration::from_millis(300)).await;
    assert_eq!(server.most_in_flight(), 1);
}

#[tokio::test]
async fn a_budget_above_a_tenth_is_not_paced() {
    let server = Server::start(|_| Reply::new(200, "[1]").budget("100/10s", 50)).await;
    let client = client(&server.base);
    let start = std::time::Instant::now();
    for _ in 0..5 {
        get(&client).await.unwrap();
    }
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[tokio::test]
async fn another_routes_low_budget_does_not_pace_this_one() {
    // Keyed by first path segment, both would be `markets`.
    let server = Server::start(|request| {
        if request.target.contains("orders") {
            Reply::new(200, "[1]").budget("100/100s", 1)
        } else {
            Reply::new(200, "[1]")
        }
    })
    .await;
    let client = client(&server.base);
    let _: Vec<i32> = client
        .get("markets/1/orders/", &[], Freshness::Cached)
        .await
        .unwrap();
    let start = std::time::Instant::now();
    for _ in 0..3 {
        let _: Vec<i32> = client
            .get("markets/prices/", &[], Freshness::Cached)
            .await
            .unwrap();
    }
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[tokio::test]
async fn the_error_limit_holds_and_keeps_a_good_body() {
    let server = Server::start(|_| {
        Reply::new(200, "[1]")
            .header("x-esi-error-limit-remain", 0)
            .header("x-esi-error-limit-reset", 1)
    })
    .await;
    let client = client(&server.base);
    assert_eq!(get(&client).await.unwrap(), [1]);
    assert!(client.limits.held_until().is_some());
    let limit = ErrorLimit::Left {
        errors: 0,
        resets_in: 1,
    };
    assert_eq!(client.error_limit_of("things/1/"), limit);
}

#[tokio::test]
async fn a_page_count_past_the_most_believable_is_an_error() {
    for (pages, read) in [
        (u64::from(MOST_PAGES), true),
        (u64::from(MOST_PAGES) + 1, false),
        (u64::from(u32::MAX) + 2, false),
    ] {
        let server = Server::start(move |_| Reply::new(200, "[1]").header("x-pages", pages)).await;
        let client = client(&server.base);
        let page = client
            .page::<i32>("things/1/", &[], 1, Freshness::Cached)
            .await;
        match read {
            true => assert_eq!(u64::from(page.unwrap().pages), pages),
            false => assert!(
                matches!(page, Err(EsiError::TooManyPages { .. })),
                "{pages}: {page:?}"
            ),
        }
    }
}

#[tokio::test]
async fn at_the_error_limit_a_refusal_is_its_own_answer_and_the_rest_the_limit() {
    for (status, limit) in [
        (400, false),
        (403, false),
        (404, false),
        (420, true),
        (429, true),
        (502, true),
    ] {
        let server = Server::start(move |_| {
            Reply::new(status, "{}")
                .header("x-esi-error-limit-remain", 0)
                .header("x-esi-error-limit-reset", 1)
        })
        .await;
        let client = client(&server.base);
        let error = get(&client).await.unwrap_err();
        match limit {
            true => assert!(matches!(error, EsiError::RateLimit { .. }), "{error}"),
            false => assert!(
                matches!(error, EsiError::Esi { status: answered, .. } if answered == status),
                "{error}"
            ),
        }
        assert!(client.limits.held_until().is_some(), "{status}: held");
        assert_eq!(server.requests().len(), 1, "{status}: not asked again");
    }
}

#[tokio::test]
async fn a_server_error_and_a_dropped_connection_are_retried() {
    let server = Server::start(|request| match request.index {
        0 => Reply::new(503, "{}"),
        1 => Reply::hang_up(),
        _ => Reply::new(200, "[3]"),
    })
    .await;
    let client = client(&server.base);
    assert_eq!(get(&client).await.unwrap(), [3]);
    assert_eq!(server.requests().len(), 3);
    assert_eq!((client.stats().retries, client.stats().errors), (2, 0));
}

#[tokio::test]
async fn a_client_error_is_not_retried() {
    let server = Server::start(|_| Reply::new(400, "bad")).await;
    let error = get(&client(&server.base)).await.unwrap_err();
    assert_eq!(error.to_string(), "ESI error (status 400): bad");
    assert_eq!(server.requests().len(), 1);
}

/// The waypoint request, which changes something and so is not sent again when its answer may
/// have been lost (ADR 0032).
async fn waypoint(client: &EsiClient) -> Result<u16, EsiError> {
    client.set_waypoint(60_003_760, true, "the-token").await
}

#[tokio::test]
async fn a_waypoint_is_sent_with_the_token_and_its_query_and_nothing_else() {
    let server = Server::start(|_| Reply::new(204, "")).await;
    assert_eq!(
        waypoint(&client(&server.base)).await.unwrap(),
        204,
        "its status"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    assert!(request.target.starts_with("/ui/autopilot/waypoint/?"));
    assert_eq!(request.query("destination_id").as_deref(), Some("60003760"));
    assert_eq!(
        request.query("clear_other_waypoints").as_deref(),
        Some("true")
    );
    assert_eq!(request.query("add_to_beginning").as_deref(), Some("false"));
    assert_eq!(
        request.headers.get("authorization").map(String::as_str),
        Some("Bearer the-token")
    );
    assert_eq!(request.body, "");
}

#[tokio::test]
async fn a_waypoint_is_not_sent_again_after_a_server_error_or_a_dropped_connection() {
    for reply in [Reply::new(503, "{}"), Reply::hang_up()] {
        let again = reply.clone();
        let server = Server::start(move |request| match request.index {
            0 => again.clone(),
            _ => Reply::new(204, ""),
        })
        .await;
        let client = client(&server.base);
        let error = waypoint(&client).await.unwrap_err();
        assert!(
            matches!(error, EsiError::Esi { status: 503, .. } | EsiError::Http(_)),
            "{error:?}"
        );
        assert_eq!(server.requests().len(), 1, "{reply:?}");
        assert_eq!(client.stats().retries, 0);
    }
}

#[tokio::test]
async fn a_waypoint_is_sent_again_after_a_429_when_esi_has_held_it() {
    let server = Server::start(|request| match request.index {
        0 => Reply::new(429, "{}").header("retry-after", 1),
        _ => Reply::new(204, ""),
    })
    .await;
    waypoint(&client(&server.base)).await.unwrap();
    assert_eq!(server.requests().len(), 2);
    let gap = gaps(&server.requests())[0];
    assert!(gap >= Duration::from_millis(1900), "held first: {gap:?}");
}

#[tokio::test]
async fn a_waypoint_refused_is_not_sent_again() {
    let server = Server::start(|_| Reply::new(403, r#"{"error": "no"}"#)).await;
    let error = waypoint(&client(&server.base)).await.unwrap_err();
    assert!(
        matches!(error, EsiError::Esi { status: 403, .. }),
        "{error:?}"
    );
    assert_eq!(server.requests().len(), 1);
}

const DATE: &str = "Mon, 30 Nov 2026 22:00:00 GMT";
const SOON: &str = "Mon, 30 Nov 2026 22:05:00 GMT";

#[tokio::test]
async fn a_current_response_is_answered_from_disk() {
    let dir = scratch_dir("esi_current");
    let server = Server::start(|_| {
        Reply::new(200, "[1]")
            .header("date", DATE)
            .header("expires", SOON)
    })
    .await;
    get(&cached_client(&server.base, &dir)).await.unwrap();
    // A second client, as the next run would be.
    let client = cached_client(&server.base, &dir);
    assert_eq!(get(&client).await.unwrap(), [1]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(client.stats().cache_hits, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_expired_response_is_revalidated_and_a_304_keeps_its_body() {
    let dir = scratch_dir("esi_304");
    let server = Server::start(|request| match request.headers.get("if-none-match") {
        None => Reply::new(200, "[1,2]")
            .header("etag", "\"v1\"")
            .header("date", DATE)
            .header("expires", DATE)
            .header("last-modified", DATE)
            .header("x-pages", 9),
        Some(etag) => {
            assert_eq!(etag, "\"v1\"");
            Reply::new(304, "")
                .header("date", DATE)
                .header("expires", SOON)
        }
    })
    .await;
    let client = cached_client(&server.base, &dir);
    let first: Page<i32> = client.page("p/", &[], 1, Freshness::Cached).await.unwrap();
    let second: Page<i32> = client.page("p/", &[], 1, Freshness::Cached).await.unwrap();
    assert_eq!(first, second, "body, page count, and time of the first");
    assert_eq!(first.pages, 9);
    assert_eq!(client.stats().not_modified, 1);
    // The 304 renewed the expiry, so the third is answered from disk.
    let _: Page<i32> = client.page("p/", &[], 1, Freshness::Cached).await.unwrap();
    assert_eq!(server.requests().len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn revalidate_asks_even_when_current() {
    let dir = scratch_dir("esi_revalidate");
    let server = Server::start(|_| {
        Reply::new(200, "[1]")
            .header("date", DATE)
            .header("expires", SOON)
    })
    .await;
    let client = cached_client(&server.base, &dir);
    for _ in 0..2 {
        let _: Vec<i32> = client
            .get("things/1/", &[], Freshness::Revalidate)
            .await
            .unwrap();
    }
    assert_eq!(server.requests().len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

fn stored_client(base: &str, store: &cache::SharedStore) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        cache_store: Some(store.clone()),
        ..EsiConfig::default()
    }))
}

#[tokio::test]
async fn a_given_store_answers_and_is_revalidated_with_its_etag() {
    let server = Server::start(|request| match request.headers.get("if-none-match") {
        None => Reply::new(200, "[1,2]")
            .header("etag", "\"v1\"")
            .header("date", DATE)
            .header("expires", DATE)
            .header("last-modified", DATE)
            .header("x-pages", 9),
        Some(etag) => {
            assert_eq!(etag, "\"v1\"");
            Reply::new(304, "")
                .header("date", DATE)
                .header("expires", SOON)
        }
    })
    .await;
    let store: cache::SharedStore = Arc::new(cache::MemoryStore::new());
    let first: Page<i32> = stored_client(&server.base, &store)
        .page("p/", &[], 1, Freshness::Cached)
        .await
        .unwrap();
    // A second client over the same store, as the next scan of a page would be.
    let client = stored_client(&server.base, &store);
    assert_eq!(client.cached_pages("p/", &[]).await, Some(9));
    let second: Page<i32> = client.page("p/", &[], 1, Freshness::Cached).await.unwrap();
    assert_eq!(first, second, "body, page count, and time of the first");
    assert_eq!(client.stats().not_modified, 1);
    let _: Page<i32> = client.page("p/", &[], 1, Freshness::Cached).await.unwrap();
    assert_eq!(client.stats().cache_hits, 1, "the 304 renewed the expiry");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn a_given_store_takes_the_place_of_the_directory() {
    let dir = scratch_dir("esi_store_over_dir");
    let server = Server::start(|_| {
        Reply::new(200, "[1]")
            .header("date", DATE)
            .header("expires", SOON)
    })
    .await;
    let store: cache::SharedStore = Arc::new(cache::MemoryStore::new());
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        cache_store: Some(store.clone()),
        cache_dir: Some(dir.clone()),
        ..EsiConfig::default()
    }));
    get(&client).await.unwrap();
    assert!(!dir.exists(), "nothing written to the directory");
    assert_eq!(
        get(&stored_client(&server.base, &store)).await.unwrap(),
        [1]
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn pages_are_fetched_in_parallel_and_returned_in_order() {
    let server = Server::start(|request| {
        // Later pages answer sooner, so arrival order is not page order.
        let page = request.page();
        Reply::new(200, format!("[{page}]"))
            .header("x-pages", 6)
            .delay(Duration::from_millis(u64::from(200 - page * 20)))
    })
    .await;
    let client = client(&server.base);
    let mut seen = 0;
    let pages = client
        .pages::<i32>("p/", &[], 2..=6, Freshness::Cached, || seen += 1)
        .await;
    let items: Vec<i32> = pages
        .into_iter()
        .flat_map(|(_, page)| page.unwrap().items)
        .collect();
    assert_eq!(items, [2, 3, 4, 5, 6]);
    assert_eq!(seen, 5);
    assert_eq!(server.most_in_flight(), 4, "as many as max_inflight allows");
}

#[tokio::test]
async fn a_failed_page_is_reported_beside_the_others() {
    let server = Server::start(|request| match request.page() {
        3 => Reply::new(400, "broken"),
        page => Reply::new(200, format!("[{page}]")),
    })
    .await;
    let pages = client(&server.base)
        .pages::<i32>("p/", &[], 2..=4, Freshness::Cached, || ())
        .await;
    let outcome: Vec<(u32, bool)> = pages.iter().map(|(n, page)| (*n, page.is_ok())).collect();
    assert_eq!(outcome, [(2, true), (3, false), (4, true)]);
}

#[tokio::test]
async fn a_404_ends_pagination_after_page_one_only() {
    let server = Server::start(|_| Reply::new(404, "Requested page does not exist!")).await;
    let client = client(&server.base);
    let past: Page<i32> = client.page("p/", &[], 2, Freshness::Cached).await.unwrap();
    assert_eq!((past.items.len(), past.pages), (0, 0));
    let error = client
        .page::<i32>("p/", &[], 1, Freshness::Cached)
        .await
        .unwrap_err();
    assert!(error.is_not_found());
}

#[tokio::test]
async fn an_empty_body_on_a_page_is_an_error() {
    let server = Server::start(|_| Reply::new(200, "").header("x-pages", 2)).await;
    let client = client(&server.base);
    for number in [1, 2] {
        let page = client
            .page::<i32>("p/", &[], number, Freshness::Cached)
            .await;
        assert!(
            matches!(page, Err(EsiError::Deserialize(_))),
            "page {number}: {page:?}"
        );
    }
}

#[tokio::test]
async fn a_post_sends_its_body() {
    let server = Server::start(|request| {
        assert_eq!(request.method, "POST");
        Reply::new(200, request.body.clone())
    })
    .await;
    let echoed: Vec<i64> = client(&server.base)
        .post("universe/names/", &[5, 6])
        .await
        .unwrap();
    assert_eq!(echoed, [5, 6]);
}

#[tokio::test]
async fn tokens_used_are_summed() {
    let server = Server::start(|_| Reply::new(200, "[]").header("x-ratelimit-used", 2)).await;
    let client = client(&server.base);
    get(&client).await.unwrap();
    get(&client).await.unwrap();
    assert_eq!(client.stats().tokens, 4);
}

#[tokio::test]
async fn tokens_are_counted_by_route_with_every_response() {
    // A 429 is answered, and counted, before the request is sent again.
    let server = Server::start(|request| match (request.target.as_str(), request.index) {
        (_, 0) => Reply::new(429, "{}")
            .header("retry-after", 0)
            .header("x-ratelimit-used", 0),
        (target, _) if target.contains("orders") => {
            Reply::new(200, "[]").header("x-ratelimit-used", 2)
        }
        (target, _) if target.contains("names") => Reply::new(200, "[]"),
        _ => Reply::new(200, "[]").header("x-ratelimit-used", 5),
    })
    .await;
    let client = client(&server.base);
    let before = client.spent_on("markets/1/orders/");
    assert_eq!(before, Spent::default());
    for path in ["markets/1/orders/", "markets/2/orders/", "markets/prices/"] {
        let _: Vec<i32> = client.get(path, &[], Freshness::Cached).await.unwrap();
    }
    let _: Vec<i32> = client.post("universe/names/", &[1]).await.unwrap();
    let orders = Spent {
        tokens: 4,
        responses: 3,
        unreported: 0,
    };
    assert_eq!(client.spent_on("markets/10000002/orders/"), orders);
    let prices = Spent {
        tokens: 5,
        responses: 1,
        unreported: 0,
    };
    assert_eq!(client.spent_on("markets/prices/"), prices);
    assert_eq!(
        client.spent_on("universe/names/"),
        Spent::default(),
        "a GET"
    );
    assert_eq!(client.stats().tokens, 9, "every route");
    let _: Vec<i32> = client
        .get("markets/1/orders/", &[], Freshness::Revalidate)
        .await
        .unwrap();
    let after = client.spent_on("markets/1/orders/");
    let one = Spent {
        tokens: 2,
        responses: 1,
        unreported: 0,
    };
    assert_eq!(after.since(orders), one);
}

#[tokio::test]
async fn a_response_without_its_cost_is_counted_as_unreported() {
    let server = Server::start(|request| match request.index {
        0 => Reply::new(200, "[]"),
        _ => Reply::new(200, "[]").header("x-ratelimit-used", " 2 "),
    })
    .await;
    let client = client(&server.base);
    get(&client).await.unwrap();
    let _: Vec<i32> = client
        .get("things/1/", &[], Freshness::Revalidate)
        .await
        .unwrap();
    let spent = Spent {
        tokens: 2,
        responses: 2,
        unreported: 1,
    };
    assert_eq!(client.spent_on("things/2/"), spent);
}

#[tokio::test]
async fn the_error_limit_is_known_by_route() {
    let server = Server::start(|request| match request.target.as_str() {
        target if target.contains("prices") => Reply::new(200, "[]")
            .header("x-esi-error-limit-remain", 100)
            .header("x-esi-error-limit-reset", 55),
        _ if request.index == 2 => Reply::new(200, "[]")
            .header("x-esi-error-limit-remain", 97)
            .header("x-esi-error-limit-reset", 12),
        // One of the two headers alone is not the limit.
        _ => Reply::new(200, "[]").header("x-esi-error-limit-remain", 50),
    })
    .await;
    let client = client(&server.base);
    let orders = "markets/1/orders/";
    assert_eq!(client.error_limit_of(orders), ErrorLimit::Unanswered);
    let _: Vec<i32> = client
        .get("markets/prices/", &[], Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(client.error_limit_of(orders), ErrorLimit::Unanswered);
    let prices = ErrorLimit::Left {
        errors: 100,
        resets_in: 55,
    };
    assert_eq!(client.error_limit_of("markets/prices/"), prices);
    let fetch = async |path: &str| {
        let _: Vec<i32> = client.get(path, &[], Freshness::Revalidate).await.unwrap();
    };
    fetch(orders).await;
    assert_eq!(client.error_limit_of(orders), ErrorLimit::NotSent);
    fetch("markets/2/orders/").await;
    let left = ErrorLimit::Left {
        errors: 97,
        resets_in: 12,
    };
    assert_eq!(client.error_limit_of(orders), left);
    fetch(orders).await;
    assert_eq!(
        client.error_limit_of(orders),
        left,
        "kept by one without it"
    );
}

#[tokio::test]
async fn retries_are_as_many_as_configured() {
    let server = Server::start(|_| Reply::new(504, "{}")).await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        retries: 1,
        ..EsiConfig::default()
    }));
    let error = get(&client).await.unwrap_err();
    assert!(error.is_unanswered(), "{error}");
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn what_is_unanswered() {
    for status in [500, 502, 503, 504] {
        assert!(EsiError::Throttle { status }.is_unanswered(), "{status}");
    }
    let answered = [
        EsiError::Throttle { status: 420 },
        EsiError::Esi {
            status: 404,
            message: String::new(),
        },
        EsiError::Esi {
            status: 429,
            message: String::new(),
        },
        EsiError::RateLimit {
            remain: 0,
            reset: 1,
        },
        EsiError::UnexpectedNotModified,
        EsiError::Task("cancelled".to_string()),
    ];
    for error in answered {
        assert!(!error.is_unanswered(), "{error}");
    }
}

#[tokio::test]
async fn a_request_keeps_its_turn_through_its_retries() {
    for failure in [
        Reply::new(503, "{}"),
        Reply::hang_up(),
        Reply::new(420, "{}"),
    ] {
        let keeps = failure.status != 420;
        let server = Server::start(move |request| match request.index {
            0 => failure.clone(),
            _ => Reply::new(200, "[1]"),
        })
        .await;
        let client = Arc::new(EsiClient::new(EsiConfig {
            base_url: server.base.clone(),
            max_inflight: 1,
            ..EsiConfig::default()
        }));
        let (first, second) = tokio::join!(get(&client), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            client
                .get::<Vec<i32>>("things/2/", &[], Freshness::Cached)
                .await
        });
        assert!(first.is_ok() && second.is_ok());
        let targets: Vec<String> = server.requests().into_iter().map(|it| it.target).collect();
        let retried_first = targets[1] == "/things/1/";
        assert_eq!(retried_first, keeps, "{targets:?}");
    }
}

#[tokio::test]
async fn a_request_that_keeps_its_turn_still_waits_for_a_hold() {
    let server = Server::start(|request| match (request.target.as_str(), request.index) {
        (_, 0) => Reply::new(503, "{}"),
        (_, 1) => Reply::new(429, "{}").header("retry-after", 1),
        _ => Reply::new(200, "[1]"),
    })
    .await;
    let client = client(&server.base);
    let (first, second) = tokio::join!(get(&client), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        client
            .get::<Vec<i32>>("things/2/", &[], Freshness::Cached)
            .await
    });
    assert!(first.is_ok() && second.is_ok());
    let requests = server.requests();
    let again = requests.iter().skip(1).find(|it| it.target == "/things/1/");
    let waited = again.unwrap().arrived - requests[0].arrived;
    // The hold of the 429 is 2 s from 50 ms on. The backoff alone is under 0.7 s.
    assert!(waited >= Duration::from_millis(1900), "{waited:?}");
}

#[tokio::test]
async fn a_dropped_connection_is_unanswered() {
    let server = Server::start(|_| Reply::hang_up()).await;
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        retries: 0,
        ..EsiConfig::default()
    }));
    assert!(get(&client).await.unwrap_err().is_unanswered());
}

#[tokio::test]
async fn the_errors_left_are_known_until_their_window_ends() {
    let server = Server::start(|request| match request.page() {
        1 => Reply::new(200, "[1]")
            .header("x-pages", 2)
            .header("x-esi-error-limit-remain", 7)
            .header("x-esi-error-limit-reset", 1),
        _ => Reply::new(200, "[2]")
            .header("x-pages", 2)
            .header("x-esi-error-limit-remain", 6)
            .header("x-esi-error-limit-reset", 1),
    })
    .await;
    let client = client(&server.base);
    assert_eq!(client.errors_left_on("things/1/"), None, "nothing said yet");
    let _: Page<i32> = client
        .page("things/1/", &[], 1, Freshness::Cached)
        .await
        .unwrap();
    let (errors, ends) = client.errors_left_on("things/1/").expect("said");
    assert_eq!(errors, 7);
    assert!(ends > crate::rt::time::Instant::now());
    // The route is that of every such path, and the latest response says.
    let _: Page<i32> = client
        .page("things/2/", &[], 2, Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(
        client.errors_left_on("things/3/").map(|left| left.0),
        Some(6)
    );
    assert_eq!(client.errors_left_on("other/1/"), None);
    // Once the window has ended, what it said is no longer so.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(client.errors_left_on("things/1/"), None);
}

#[tokio::test]
async fn a_listing_stops_being_current_when_its_first_page_to_expire_does() {
    let server = Server::start(|request| {
        let expires = match request.page() {
            1 => "Mon, 02 Jan 2040 00:10:00 GMT",
            _ => "Mon, 02 Jan 2040 00:05:00 GMT",
        };
        Reply::new(200, "[1]")
            .header("x-pages", 2)
            .header("date", "Mon, 02 Jan 2040 00:00:00 GMT")
            .header("expires", expires)
    })
    .await;
    let store: cache::SharedStore = Arc::new(cache::MemoryStore::new());
    let client = stored_client(&server.base, &store);
    assert_eq!(client.cached_until("p/").await, None, "nothing cached");
    let _: Page<i32> = client.page("p/", &[], 1, Freshness::Cached).await.unwrap();
    assert_eq!(client.cached_until("p/").await, None, "page 2 is not");
    let _: Page<i32> = client.page("p/", &[], 2, Freshness::Cached).await.unwrap();
    // Expiry is the arrival time and the lifetime the server gave: 10 and 5 minutes.
    let now = unix_now();
    let until = client.cached_until("p/").await.unwrap();
    assert!((until - (now + 300)).abs() <= 2, "{until} against {now}");
}

/// A character's location and whether it is in game (ADR 0032): asked with the token, and kept in
/// memory only, never in the cache.
#[tokio::test]
async fn a_characters_location_and_online_status_are_asked_with_the_token_and_not_cached() {
    let server = Server::start(|request| {
        let at = |seconds: i64| {
            let time = chrono::Utc::now() + chrono::Duration::seconds(seconds);
            time.to_rfc2822().replace("+0000", "GMT")
        };
        let body = match request.target.as_str() {
            "/characters/7/location/" => r#"{"solar_system_id": 30000142, "station_id": 60003760}"#,
            "/characters/7/online/" => r#"{"online": false, "last_login": "2026-12-10T10:00:00Z"}"#,
            _ => return Reply::new(404, ""),
        };
        Reply::new(200, body)
            .header("date", at(0))
            .header("expires", at(60))
    })
    .await;
    let dir = scratch_dir("esi_character_not_cached");
    let client = cached_client(&server.base, &dir);
    let before = unix_now();
    let (location, _) = client.location(7, "the-token").await.unwrap();
    assert_eq!(location.solar_system_id, 30_000_142);
    assert_eq!(location.station_id, Some(60_003_760));
    let (online, expires) = client.online(7, "the-token").await.unwrap();
    assert!(!online.online);
    assert!(
        (before + 59..=unix_now() + 61).contains(&expires),
        "{expires} from Expires"
    );
    // Asked again: ESI is asked again, since nothing was kept.
    client.online(7, "the-token").await.unwrap();
    let requests = server.requests();
    assert_eq!(requests.len(), 3);
    for request in &requests {
        assert_eq!(request.method, "GET");
        assert_eq!(
            request.headers.get("authorization").map(String::as_str),
            Some("Bearer the-token")
        );
    }
    assert!(!dir.exists(), "nothing written to the cache");
}

/// S2 of P13-5's review: a request with an access token follows no redirect, so that the token
/// goes to ESI alone; the 3xx is an error.
#[tokio::test]
async fn a_request_with_a_token_follows_no_redirect() {
    let server = Server::start(|request| match request.target.starts_with("/elsewhere/") {
        true => Reply::new(200, r#"{"solar_system_id": 1}"#),
        false => Reply::new(302, "").header("location", "/elsewhere/"),
    })
    .await;
    let client = client(&server.base);
    let location = client.location(1, "the-token").await.unwrap_err();
    assert!(
        matches!(location, EsiError::Esi { status: 302, .. }),
        "{location}"
    );
    let waypoint = waypoint(&client).await.unwrap_err();
    assert!(
        matches!(waypoint, EsiError::Esi { status: 302, .. }),
        "{waypoint}"
    );
    assert_eq!(server.requests().len(), 2, "neither followed");
}

/// S2 of P13-5's review: a request with an access token goes over HTTPS alone, but to the local
/// stand-in that tests opt out for.
#[tokio::test]
async fn a_request_with_a_token_is_not_sent_over_http() {
    let server = Server::start(|_| Reply::new(204, "")).await;
    let client = EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        ..EsiConfig::default()
    });
    assert!(waypoint(&client).await.is_err());
    assert!(client.online(1, "the-token").await.is_err());
    assert!(server.requests().is_empty());
}
