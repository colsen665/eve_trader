//! Downloading whole region books (ADR 0003).

use super::outage::Watch;
use super::snapshot::RegionBook;
use crate::esi::markets::{MarketOrder, Side, orders_path};
use crate::esi::{Budget, EsiClient, EsiError, Freshness, Page};
use crate::rt::JoinSet;
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::mpsc;

/// What a 200 costs of the market-order budget.
const TOKENS_PER_PAGE: u64 = 2;

/// How a scan is going.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// Reading the first page of each book, which says how many pages it has.
    Counting {
        done: usize,
        total: usize,
    },
    /// The first pages are in. `pages` are still to come and cost at most `tokens`: one that is
    /// still current on disk costs nothing.
    Planned {
        pages: u64,
        tokens: u64,
        budget: Option<Budget>,
    },
    Fetching {
        done: u64,
        total: u64,
    },
    /// A book's pages are from different snapshots, and the older ones are fetched again.
    Again {
        region: i32,
        side: Side,
        pages: usize,
    },
}

impl Progress {
    /// Whether the plan costs more than ESI says is left, so part of it has to wait.
    pub fn exceeds_budget(&self) -> bool {
        matches!(self, Self::Planned { tokens, budget: Some(budget), .. }
            if *tokens > u64::from(budget.remaining))
    }
}

/// What is said of a book's `pages` from an older snapshot, which are fetched again.
pub fn older_pages(pages: usize) -> String {
    match pages {
        1 => "1 page is from an older snapshot, fetching it again".to_string(),
        pages => format!("{pages} pages are from an older snapshot, fetching them again"),
    }
}

type Fetched = BTreeMap<u32, Result<Page<MarketOrder>, EsiError>>;

/// Orders that ESI lists together: one side of a region, or of one type there.
#[derive(Debug, Clone, Copy)]
struct Listing {
    region: i32,
    side: Side,
    type_id: Option<i32>,
}

impl Listing {
    fn query(self) -> Vec<(&'static str, String)> {
        let mut query = vec![("order_type", self.side.as_str().to_string())];
        query.extend(self.type_id.map(|id| ("type_id", id.to_string())));
        query
    }
}

/// Downloads `books`, each a region and a side, and reports on the way. A book that could not be
/// fetched, whole or in part, is returned with what failed. `watch` is told how each first page
/// ended.
pub async fn scan(
    client: &Arc<EsiClient>,
    books: &[(i32, Side)],
    freshness: Freshness,
    watch: &Arc<Watch>,
    mut on: impl FnMut(Progress),
) -> Vec<RegionBook> {
    // Every first page before the rest, so the cost of the whole scan is known.
    let mut tasks = JoinSet::new();
    for &(region, side) in books {
        let (client, watch) = (client.clone(), watch.clone());
        let listing = Listing {
            region,
            side,
            type_id: None,
        };
        tasks.spawn(async move {
            let first = first_page(&client, listing, freshness, &watch).await;
            (region, side, first)
        });
    }
    let mut firsts = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        firsts.push(joined.expect("fetching a page does not panic"));
        on(Progress::Counting {
            done: firsts.len(),
            total: books.len(),
        });
    }
    firsts.sort_by_key(|(region, side, _)| (*region, *side));

    let total: u64 = firsts
        .iter()
        .map(|(_, _, first)| u64::from(rest(first)))
        .sum();
    on(Progress::Planned {
        pages: total,
        tokens: total * TOKENS_PER_PAGE,
        budget: books
            .first()
            .and_then(|(region, _)| client.budget_of(&orders_path(*region))),
    });

    let (sender, mut receiver) = mpsc::unbounded_channel();
    let mut tasks = JoinSet::new();
    for (region, side, first) in firsts {
        let (client, sender) = (client.clone(), sender.clone());
        let last = rest(&first) + 1;
        tasks.spawn(async move {
            let listing = Listing {
                region,
                side,
                type_id: None,
            };
            fetch_book(&client, listing, first, last, freshness, sender).await
        });
    }
    drop(sender);
    let mut done = 0;
    while let Some(event) = receiver.recv().await {
        match event {
            None => {
                done += 1;
                on(Progress::Fetching { done, total });
            }
            Some(again) => on(again),
        }
    }
    let mut fetched = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        fetched.push(joined.expect("fetching a book does not panic"));
    }
    fetched.sort_by_key(|book| (book.region, book.side));
    fetched
}

/// Downloads the orders of one type on one side of a region. `watch` is told how its first page
/// ended.
pub async fn type_orders(
    client: &Arc<EsiClient>,
    region: i32,
    side: Side,
    type_id: i32,
    freshness: Freshness,
    watch: &Watch,
) -> RegionBook {
    let listing = Listing {
        region,
        side,
        type_id: Some(type_id),
    };
    let first = first_page(client, listing, freshness, watch).await;
    let last = rest(&first) + 1;
    let (sender, _) = mpsc::unbounded_channel();
    fetch_book(client, listing, first, last, freshness, sender).await
}

async fn first_page(
    client: &EsiClient,
    listing: Listing,
    freshness: Freshness,
    watch: &Watch,
) -> Result<Page<MarketOrder>, EsiError> {
    let path = orders_path(listing.region);
    let first = client.page(&path, &listing.query(), 1, freshness).await;
    watch.note(&first);
    first
}

/// How many pages come after the first.
fn rest(first: &Result<Page<MarketOrder>, EsiError>) -> u32 {
    first
        .as_ref()
        .map_or(0, |page| page.pages.saturating_sub(1))
}

/// Fetches the pages after the first, and again those from an older snapshot. `events` gets `None`
/// for every page and the `Again` report.
async fn fetch_book(
    client: &Arc<EsiClient>,
    listing: Listing,
    first: Result<Page<MarketOrder>, EsiError>,
    last: u32,
    freshness: Freshness,
    events: mpsc::UnboundedSender<Option<Progress>>,
) -> RegionBook {
    let Listing { region, side, .. } = listing;
    let path = orders_path(region);
    let query = listing.query();
    let mut pages: Fetched = BTreeMap::from([(1, first)]);
    let more = client
        .pages(&path, &query, 2..=last, freshness, || {
            let _ = events.send(None);
        })
        .await;
    pages.extend(more);

    let older = outdated(&pages);
    if !older.is_empty() {
        let _ = events.send(Some(Progress::Again {
            region,
            side,
            pages: older.len(),
        }));
        let again = client
            .pages(&path, &query, older, Freshness::Revalidate, || ())
            .await;
        for (number, page) in again {
            // A page that fails now still has its older data.
            if page.is_ok() || !pages.get(&number).is_some_and(Result::is_ok) {
                pages.insert(number, page);
            }
        }
    }
    assemble(region, side, pages)
}

/// The pages to fetch again: those older than the newest, and those the newest page count adds.
fn outdated(pages: &Fetched) -> Vec<u32> {
    let ok = || pages.values().flatten();
    let Some(newest) = ok().filter_map(|page| page.modified).max() else {
        return Vec::new();
    };
    let last = ok()
        .filter(|page| page.modified == Some(newest))
        .map(|page| page.pages)
        .max()
        .unwrap_or(0);
    let older = pages.iter().filter_map(|(number, page)| {
        let old = page
            .as_ref()
            .is_ok_and(|page| page.modified.is_some_and(|at| at < newest));
        // A page past the new end has nothing to fetch. It is dropped by `assemble`.
        (old && *number <= last).then_some(*number)
    });
    let added = (1..=last).filter(|number| !pages.contains_key(number));
    let mut numbers: Vec<u32> = older.chain(added).collect();
    numbers.sort_unstable();
    numbers
}

fn assemble(region: i32, side: Side, pages: Fetched) -> RegionBook {
    let newest = pages
        .values()
        .flatten()
        .filter_map(|page| page.modified)
        .max();
    let last = pages
        .values()
        .flatten()
        .filter(|page| page.modified == newest)
        .map(|page| page.pages)
        .max()
        .unwrap_or(1);
    let mut book = RegionBook {
        region,
        side,
        orders: Vec::new(),
        as_of: None,
        pages: last,
        failed: Vec::new(),
        mixed: false,
    };
    // The newest pages first, so an order that moved between pages keeps its newest state when
    // duplicates are dropped.
    let mut good = Vec::new();
    for (number, page) in pages {
        match page {
            // The snapshot got shorter: what this page held has moved to an earlier one.
            Ok(page) if number > last || page.pages == 0 => drop(page),
            Ok(page) => good.push(page),
            Err(error) if number <= last => book.failed.push((number, error.to_string())),
            Err(_) => {}
        }
    }
    good.sort_by_key(|page| (std::cmp::Reverse(page.modified), page.number));
    let times = || good.iter().filter_map(|page| page.modified);
    book.as_of = times().min();
    book.mixed = times().min() != times().max();
    let mut seen = std::collections::HashSet::new();
    for page in &good {
        let fresh = page
            .items
            .iter()
            .filter(|order| seen.insert(order.order_id));
        book.orders.extend(fresh);
    }
    book
}

// Native only: tokio's runtime and the local test server.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::esi::EsiConfig;
    use crate::esi::test_server::{Reply, Request, Server};

    const OLD: &str = "Mon, 30 Nov 2026 22:00:00 GMT";
    const NEW: &str = "Mon, 30 Nov 2026 22:05:00 GMT";

    fn order_json(id: i64, price: f64) -> String {
        format!(
            r#"{{"order_id":{id},"location_id":60000001,"price":{price},"type_id":1,"system_id":1,
            "issued":"2026-11-07T13:20:40Z","volume_remain":5,"min_volume":1,"range":"region",
            "is_buy_order":true,"duration":90,"volume_total":5}}"#
        )
    }

    /// A page whose one order has the page's number as its ID.
    fn page_of(request: &Request, pages: u32, modified: &str) -> Reply {
        let id = i64::from(request.page());
        Reply::new(200, format!("[{}]", order_json(id, 1.0)))
            .header("x-pages", pages)
            .header("last-modified", modified)
    }

    async fn run(server: &Server, books: &[(i32, Side)]) -> (Vec<RegionBook>, Vec<Progress>) {
        let client = Arc::new(EsiClient::new(EsiConfig {
            base_url: server.base.clone(),
            ..EsiConfig::default()
        }));
        let mut events = Vec::new();
        let books = scan(&client, books, Freshness::Cached, &Watch::new(0), |event| {
            events.push(event)
        })
        .await;
        (books, events)
    }

    fn ids(book: &RegionBook) -> Vec<i64> {
        let mut ids: Vec<i64> = book.orders.iter().map(|order| order.order_id).collect();
        ids.sort_unstable();
        ids
    }

    #[tokio::test]
    async fn every_page_of_every_book_is_fetched_once() {
        let server = Server::start(|request| {
            let pages = if request.target.contains("/10/") {
                3
            } else {
                2
            };
            page_of(request, pages, OLD).budget("12000/15m", 11000)
        })
        .await;
        let (books, events) = run(&server, &[(20, Side::Buy), (10, Side::Sell)]).await;
        let keys: Vec<_> = books.iter().map(|book| (book.region, book.side)).collect();
        assert_eq!(keys, [(10, Side::Sell), (20, Side::Buy)]);
        assert_eq!(
            (ids(&books[0]), ids(&books[1])),
            (vec![1, 2, 3], vec![1, 2])
        );
        assert_eq!(server.requests().len(), 5);
        assert!(
            books
                .iter()
                .all(|book| !book.mixed && book.failed.is_empty())
        );
        let sides: Vec<_> = server
            .requests()
            .iter()
            .map(|r| r.query("order_type"))
            .collect();
        assert!(sides.contains(&Some("sell".into())) && sides.contains(&Some("buy".into())));
        assert!(matches!(
            events
                .iter()
                .find(|event| matches!(event, Progress::Planned { .. })),
            Some(Progress::Planned {
                pages: 3,
                tokens: 6,
                budget: Some(_)
            })
        ));
        assert_eq!(
            events.last(),
            Some(&Progress::Fetching { done: 3, total: 3 })
        );
    }

    #[tokio::test]
    async fn a_book_that_says_it_has_too_many_pages_fails_without_asking_for_them() {
        let server = Server::start(|request| {
            let pages = match request.target.contains("/10/") {
                true => crate::esi::MOST_PAGES + 1,
                false => 2,
            };
            page_of(request, pages, OLD)
        })
        .await;
        let (books, _) = run(&server, &[(10, Side::Sell), (20, Side::Sell)]).await;
        assert_eq!(
            server.requests().len(),
            3,
            "the first page of each, and 20's second"
        );
        assert!(
            books[0].failed[0].1.contains("pages"),
            "{:?}",
            books[0].failed
        );
        assert!(books[0].orders.is_empty());
        assert_eq!(ids(&books[1]), [1, 2]);
    }

    #[tokio::test]
    async fn every_first_page_comes_before_any_second() {
        let server = Server::start(|request| page_of(request, 3, OLD)).await;
        run(
            &server,
            &[(1, Side::Sell), (2, Side::Sell), (3, Side::Sell)],
        )
        .await;
        let pages: Vec<u32> = server.requests().iter().map(Request::page).collect();
        assert_eq!(pages[..3], [1, 1, 1]);
        assert!(pages[3..].iter().all(|page| *page > 1));
    }

    #[test]
    fn a_plan_is_compared_with_what_is_left() {
        let plan = |tokens, remaining| Progress::Planned {
            pages: 1,
            tokens,
            budget: Some(Budget {
                group: "g".into(),
                remaining,
                limit: 12000,
                window: "15m".into(),
            }),
        };
        assert!(plan(101, 100).exceeds_budget());
        assert!(!plan(100, 100).exceeds_budget());
    }

    #[tokio::test]
    async fn pages_of_an_older_snapshot_are_fetched_again() {
        // The data changes after the first two requests, and then holds still.
        let server =
            Server::start(|request| page_of(request, 3, if request.index < 2 { OLD } else { NEW }))
                .await;
        let (books, events) = run(&server, &[(1, Side::Sell)]).await;
        assert_eq!(ids(&books[0]), [1, 2, 3]);
        assert!(!books[0].mixed);
        assert!(events.contains(&Progress::Again {
            region: 1,
            side: Side::Sell,
            pages: 2
        }));
        assert_eq!(server.requests().len(), 5);
    }

    #[tokio::test]
    async fn pages_that_still_differ_mark_the_book() {
        // Page 1 is always older.
        let server = Server::start(|request| {
            page_of(request, 2, if request.page() == 1 { OLD } else { NEW })
        })
        .await;
        let (books, _) = run(&server, &[(1, Side::Sell)]).await;
        assert!(books[0].mixed);
        assert_eq!(ids(&books[0]), [1, 2]);
        assert_eq!(books[0].as_of, Some(1_796_076_000), "the oldest");
        assert_eq!(
            server.requests().len(),
            3,
            "fetched again once, not for ever"
        );
    }

    #[tokio::test]
    async fn a_page_the_new_snapshot_adds_is_fetched() {
        let server = Server::start(|request| match (request.page(), request.index) {
            (1, 0) => page_of(request, 2, OLD),
            _ => page_of(request, 3, NEW),
        })
        .await;
        let (books, _) = run(&server, &[(1, Side::Sell)]).await;
        assert_eq!(ids(&books[0]), [1, 2, 3]);
        assert_eq!(books[0].pages, 3);
    }

    #[tokio::test]
    async fn a_page_the_new_snapshot_dropped_is_not_a_failure() {
        let server = Server::start(|request| match (request.page(), request.index) {
            (1, 0) => page_of(request, 3, OLD),
            (3, _) => Reply::new(404, "Requested page does not exist!"),
            _ => page_of(request, 2, NEW),
        })
        .await;
        let (books, _) = run(&server, &[(1, Side::Sell)]).await;
        assert_eq!(ids(&books[0]), [1, 2]);
        assert!(books[0].failed.is_empty() && !books[0].mixed);
    }

    #[tokio::test]
    async fn a_failed_page_is_named_and_the_rest_kept() {
        let server = Server::start(|request| match request.page() {
            2 => Reply::new(400, "broken"),
            _ => page_of(request, 3, OLD),
        })
        .await;
        let (books, _) = run(&server, &[(1, Side::Sell)]).await;
        assert_eq!(ids(&books[0]), [1, 3]);
        assert_eq!(books[0].failed.len(), 1);
        assert_eq!(books[0].failed[0].0, 2);
        assert!(books[0].failed[0].1.contains("broken"));
    }

    #[tokio::test]
    async fn an_empty_body_is_a_failed_page_not_an_empty_one() {
        let server = Server::start(|request| {
            let empty = match request.target.contains("/1/") {
                true => request.page() == 1,
                false => request.page() == 2,
            };
            match empty {
                true => Reply::new(200, "").header("x-pages", 3),
                false => page_of(request, 3, OLD),
            }
        })
        .await;
        let (books, _) = run(&server, &[(1, Side::Sell), (2, Side::Sell)]).await;
        let failed = |book: &RegionBook| -> Vec<u32> {
            book.failed.iter().map(|(number, _)| *number).collect()
        };
        assert_eq!(failed(&books[0]), [1], "a book whose first page is empty");
        assert!(books[0].orders.is_empty());
        assert_eq!(failed(&books[1]), [2]);
        assert_eq!(ids(&books[1]), [1, 3]);
    }

    #[tokio::test]
    async fn a_failed_first_page_is_a_failed_book_and_the_others_go_on() {
        let server = Server::start(|request| {
            if request.target.contains("/1/") {
                Reply::new(404, "Region not found!")
            } else {
                page_of(request, 2, OLD)
            }
        })
        .await;
        let (books, _) = run(&server, &[(1, Side::Sell), (2, Side::Sell)]).await;
        assert_eq!(books[0].failed.len(), 1);
        assert!(books[0].orders.is_empty() && books[0].as_of.is_none());
        assert_eq!(ids(&books[1]), [1, 2]);
    }

    #[tokio::test]
    async fn the_orders_of_one_type_are_asked_for_by_it_on_every_page() {
        let server = Server::start(|request| page_of(request, 2, OLD)).await;
        let client = Arc::new(EsiClient::new(EsiConfig {
            base_url: server.base.clone(),
            ..EsiConfig::default()
        }));
        let book = type_orders(&client, 7, Side::Buy, 34, Freshness::Cached, &Watch::new(1)).await;
        assert_eq!((book.region, book.side), (7, Side::Buy));
        assert_eq!(ids(&book), [1, 2]);
        for request in server.requests() {
            assert!(request.target.starts_with("/markets/7/orders/"));
            assert_eq!(request.query("type_id"), Some("34".into()));
            assert_eq!(request.query("order_type"), Some("buy".into()));
        }
    }

    #[tokio::test]
    async fn a_plan_is_compared_with_the_budget_of_order_requests() {
        // Another group has less left, and has nothing to do with the plan.
        let server = Server::start(|request| match request.target.contains("orders") {
            true => page_of(request, 2, OLD).budget("12000/15m", 11000),
            false => Reply::new(200, "[]")
                .header("x-ratelimit-group", "other")
                .header("x-ratelimit-limit", "100/15m")
                .header("x-ratelimit-remaining", 50),
        })
        .await;
        let client = Arc::new(EsiClient::new(EsiConfig {
            base_url: server.base.clone(),
            ..EsiConfig::default()
        }));
        let prices: Vec<i32> = client
            .get("markets/prices/", &[], Freshness::Cached)
            .await
            .unwrap();
        assert!(prices.is_empty());
        let mut remaining = None;
        scan(
            &client,
            &[(1, Side::Sell)],
            Freshness::Cached,
            &Watch::new(1),
            |event| {
                if let Progress::Planned { budget, .. } = event {
                    remaining = budget.map(|budget| budget.remaining);
                }
            },
        )
        .await;
        assert_eq!(remaining, Some(11000));
        assert_eq!(client.stats().budget.unwrap().remaining, 50);
    }

    #[test]
    fn an_order_on_two_pages_keeps_its_newest_state() {
        let page = |number, modified, price| {
            let mut order: MarketOrder = serde_json::from_str(&order_json(7, 1.0)).unwrap();
            order.price = price;
            Page {
                number,
                items: vec![order],
                pages: 2,
                modified: Some(modified),
            }
        };
        let pages = BTreeMap::from([(1, Ok(page(1, 10, 5.0))), (2, Ok(page(2, 20, 6.0)))]);
        let book = assemble(1, Side::Sell, pages);
        assert_eq!(book.orders.len(), 1);
        assert_eq!(book.orders[0].price, 6.0);
    }
}
