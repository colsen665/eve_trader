use super::cache::scratch_dir;
use super::test_server::{Reply, Request, Server};
use super::*;

fn client(base: &str) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        ..EsiConfig::default()
    }))
}

fn cached_client(base: &str, dir: &std::path::Path) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        cache_dir: Some(dir.to_path_buf()),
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
async fn the_user_agent_names_the_program_and_no_one() {
    let server = Server::start(|_| Reply::new(200, "[1]")).await;
    get(&client(&server.base)).await.unwrap();
    let agent = &server.requests()[0].headers["user-agent"];
    assert_eq!(agent, &format!("eve_trader/{}", env!("CARGO_PKG_VERSION")));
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
    assert_eq!(client.stats().errors_left, Some((0, 1)));
}

#[tokio::test]
async fn an_error_at_the_error_limit_is_reported_as_the_limit() {
    let server = Server::start(|_| {
        Reply::new(404, "{}")
            .header("x-esi-error-limit-remain", 0)
            .header("x-esi-error-limit-reset", 1)
    })
    .await;
    let error = get(&client(&server.base)).await.unwrap_err();
    assert!(matches!(error, EsiError::RateLimit { .. }), "{error}");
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
