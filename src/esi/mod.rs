//! A client for EVE Online's ESI: caching, rate limits, retries, and parallel pages.

pub mod assets;
// The Cache API exists only in the browser; its URLs and times are also checked natively.
#[cfg(any(target_arch = "wasm32", test))]
mod browser_store;
pub mod cache;
pub mod contracts;
pub mod error;
mod limits;
pub mod markets;
pub mod retry;
// Native only: it serves the local test server's replies.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod test_market;
// Native only: a TCP listener on tokio's runtime.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod test_server;

#[cfg(target_arch = "wasm32")]
pub use browser_store::CacheApiStore;
pub use limits::{Budget, ErrorLimit, Spent};

use crate::rt::JoinSet;
use cache::{Cache, Entry, Meta, SharedStore};
pub use error::EsiError;
use limits::{Limits, route_of};
use reqwest::header::{
    ACCEPT, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, IF_NONE_MATCH,
    USER_AGENT as USER_AGENT_HEADER,
};
use reqwest::{Method, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Semaphore;

/// The route that sets an autopilot waypoint: recalled from ESI's documentation, not checked
/// (ADR 0032).
pub(crate) const WAYPOINT_PATH: &str = "ui/autopilot/waypoint/";

const DEFAULT_BASE_URL: &str = "https://esi.evetech.net";

/// The route of a character's location, which needs the scope `esi-location.read_location.v1`:
/// recalled from ESI's documentation, not checked (ADR 0032).
fn location_path(character: u64) -> String {
    format!("characters/{character}/location/")
}

/// The route of whether a character is in game, which needs the scope
/// `esi-location.read_online.v1`: recalled, not checked (ADR 0032).
fn online_path(character: u64) -> String {
    format!("characters/{character}/online/")
}

/// Where a character is, as ESI is recalled to answer: its system, and the station or structure
/// where it is docked. Unverified (ADR 0032).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Location {
    pub solar_system_id: i32,
    #[serde(default)]
    pub station_id: Option<i64>,
    #[serde(default)]
    pub structure_id: Option<i64>,
}

/// Whether a character is in game, as ESI is recalled to answer. The times of its last login and
/// logout are not read. Unverified (ADR 0032).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Online {
    pub online: bool,
}

/// How long a response without an `Expires` header counts as current.
const DEFAULT_LIFETIME: i64 = 60;

/// The longest a response is kept that does not change before a time the caller gives, as a
/// contract's items until the contract expires: a bound for a time from ESI that is far off, not a
/// rule of the game.
const LONGEST_KEPT: i64 = 90 * 24 * 3600;

/// The most pages a listing is believed to have; a page that says more is an error. The Forge's
/// orders were 419 pages in all, both sides together (ADR 0003), and its contracts 34 (P11-2), so
/// this is about 24 times the larger; it bounds the requests a wrong count would start.
pub const MOST_PAGES: u32 = 10_000;

/// What the program tells ESI and CCP's static data server it is: its name and version, and the
/// repository, which is where to reach the project (ADR 0017).
pub const USER_AGENT: &str = concat!(
    "eve_trader/",
    env!("CARGO_PKG_VERSION"),
    " (+",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

/// The header [`USER_AGENT`] is sent in. A browser does not let a page set `User-Agent`, so the
/// browser build sends it as `X-User-Agent` (ADR 0027).
fn user_agent_header(browser: bool) -> HeaderName {
    if browser {
        HeaderName::from_static("x-user-agent")
    } else {
        USER_AGENT_HEADER
    }
}

/// Counters of one client's requests.
#[derive(Debug, Clone, Default)]
pub struct ClientStats {
    pub in_flight: usize,
    pub waiting: usize,
    /// The rate-limit group with the least of its budget left.
    pub budget: Option<Budget>,
    /// Responses with a body, and answers that the cached one is still current.
    pub fetched: u64,
    pub not_modified: u64,
    pub cache_hits: u64,
    pub errors: u64,
    pub retries: u64,
    /// The sum of `X-Ratelimit-Used`.
    pub tokens: u64,
    /// Bytes of bodies, after decompression.
    pub bytes: u64,
}

/// Receives the client's log lines.
pub type LogSink = Arc<dyn Fn(String) + Send + Sync>;

/// Is shown every response ESI sends, before it is read: the URL's path, the status, and the
/// headers. A response from the cache is not shown.
pub type ResponseSink = Arc<dyn Fn(&str, u16, &HeaderMap) + Send + Sync>;

pub struct EsiConfig {
    pub base_url: String,
    pub timeout: Duration,
    /// Where responses are kept. Takes the place of `cache_dir` when both are set.
    pub cache_store: Option<SharedStore>,
    /// A directory to keep responses in, as gzipped files ([`cache::FileStore`]). Native only.
    #[cfg(not(target_arch = "wasm32"))]
    pub cache_dir: Option<PathBuf>,
    /// Asks ESI even when the cached response is current.
    pub expire: bool,
    /// How long past its expiry a cached response is still used without asking ESI.
    pub cache_grace: Duration,
    pub max_inflight: usize,
    /// How often a request is sent again after a server error or a dropped connection.
    pub retries: u32,
    pub log: Option<LogSink>,
    /// For a program that looks at the headers, such as `examples/count_contracts.rs`.
    pub on_response: Option<ResponseSink>,
    /// Whether a request with an access token goes over HTTPS alone, as it does but to the local
    /// stand-in in tests. Natively such a request follows no redirect either way.
    pub bearer_https_only: bool,
}

impl Default for EsiConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(30),
            cache_store: None,
            #[cfg(not(target_arch = "wasm32"))]
            cache_dir: None,
            expire: false,
            cache_grace: Duration::ZERO,
            max_inflight: 4,
            retries: retry::MAX_RETRIES,
            log: None,
            on_response: None,
            bearer_https_only: true,
        }
    }
}

/// Whether a cached response that is still current may answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Cached,
    /// Ask ESI, sending the cached response's ETag.
    Revalidate,
}

/// One page of a paginated endpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct Page<T> {
    pub number: u32,
    pub items: Vec<T>,
    /// How many pages the endpoint said it has. 0 when ESI says this page does not exist.
    pub pages: u32,
    /// `Last-Modified` in unix seconds. Pages that differ are from different snapshots.
    pub modified: Option<i64>,
}

/// What a request is sent with besides its method, address, and body.
#[derive(Clone, Copy)]
struct Sending<'a> {
    /// The ETag of the cached response, for `If-None-Match`.
    etag: Option<&'a str>,
    /// An access token, sent as `Authorization: Bearer` and marked sensitive.
    bearer: Option<&'a str>,
    /// Whether a request whose answer may have been lost is sent again: after a timeout, a
    /// dropped connection, a body cut off, or a server error, it may have been acted on. Off for
    /// a request that changes something, such as a waypoint (ADR 0032). A request ESI refused
    /// before acting, a 420 or a 429, is sent again after the usual hold either way.
    resend_lost: bool,
    /// Whether the answer's status is wanted rather than its body, which is not read: for a
    /// request that changes something, whose status the log shows.
    status_only: bool,
}

impl Default for Sending<'_> {
    fn default() -> Self {
        Self {
            etag: None,
            bearer: None,
            resend_lost: true,
            status_only: false,
        }
    }
}

/// A response: a body, the status alone where [`Sending::status_only`] asked for it, or that the
/// cached one is still current.
enum Answer {
    Body(Entry),
    Status(StatusCode),
    NotModified(Meta),
}

impl Answer {
    /// The body of an answer to a request that sent no ETag and wanted the body.
    fn body(self) -> Result<Entry, EsiError> {
        match self {
            Answer::Body(entry) => Ok(entry),
            Answer::Status(_) | Answer::NotModified(_) => Err(EsiError::UnexpectedNotModified),
        }
    }
}

pub struct EsiClient {
    http: reqwest::Client,
    /// The client of requests that carry an access token: natively it follows no redirect, so
    /// that the token goes to ESI alone, and goes over HTTPS alone where the configuration says.
    bearer_http: reqwest::Client,
    config: EsiConfig,
    cache: Option<Cache>,
    stats: Arc<Mutex<ClientStats>>,
    permits: Semaphore,
    limits: Limits,
    /// Answers about a character that may be used again ([`page_authorized`](Self::page_authorized)),
    /// by their URL, whose path names the character: in memory only, never in [`cache`](Self::cache)
    /// (ADR 0032, ADR 0037).
    character_answers: Mutex<std::collections::HashMap<String, Entry>>,
}

/// Adds one to a counter of the stats until dropped.
struct Counted(Arc<Mutex<ClientStats>>, fn(&mut ClientStats) -> &mut usize);

impl Counted {
    fn new(stats: &Arc<Mutex<ClientStats>>, field: fn(&mut ClientStats) -> &mut usize) -> Self {
        *field(&mut stats.lock().unwrap()) += 1;
        Self(stats.clone(), field)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        *(self.1)(&mut self.0.lock().unwrap()) -= 1;
    }
}

/// The cache a client's configuration asks for: its store, or else its directory.
fn cache_of(config: &EsiConfig) -> Option<Cache> {
    if let Some(store) = &config.cache_store {
        return Some(Cache::with_store(store.clone()));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = &config.cache_dir {
        return Some(Cache::new(dir));
    }
    None
}

pub fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

impl EsiClient {
    pub fn new(config: EsiConfig) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(
            user_agent_header(cfg!(target_arch = "wasm32")),
            HeaderValue::from_static(USER_AGENT),
        );
        // The timeout is set on each request, since the browser's client has none of its own.
        let http = reqwest::Client::builder()
            .default_headers(headers.clone())
            .build()
            .expect("failed to build the HTTP client");
        let bearer_http = reqwest::Client::builder().default_headers(headers);
        #[cfg(not(target_arch = "wasm32"))]
        let bearer_http = bearer_http
            .redirect(reqwest::redirect::Policy::none())
            .https_only(config.bearer_https_only);
        let bearer_http = bearer_http
            .build()
            .expect("failed to build the HTTP client");
        Self {
            http,
            bearer_http,
            cache: cache_of(&config),
            permits: Semaphore::new(config.max_inflight.max(1)),
            stats: Arc::default(),
            limits: Limits::default(),
            character_answers: Mutex::default(),
            config,
        }
    }

    pub fn stats(&self) -> ClientStats {
        let mut stats = self.stats.lock().unwrap().clone();
        stats.budget = self.limits.tightest();
        stats
    }

    /// What is left of the rate-limit group that GET requests of `path` belong to.
    pub fn budget_of(&self, path: &str) -> Option<Budget> {
        self.limits.of_route(&route_of("GET", path))
    }

    /// What the responses to GET requests on `path`'s route said they cost so far.
    pub fn spent_on(&self, path: &str) -> Spent {
        self.limits.spent(&route_of("GET", path))
    }

    /// What the responses to GET requests on `path`'s route said of ESI's older error limit.
    pub fn error_limit_of(&self, path: &str) -> ErrorLimit {
        self.limits.error_limit(&route_of("GET", path))
    }

    /// The errors that the last response on `path`'s route said are left in ESI's error window,
    /// and when the window ends, while it has not ended. `None` when no response said, or the
    /// window it said has ended: what it said is then no longer so.
    pub fn errors_left_on(&self, path: &str) -> Option<(u32, crate::rt::time::Instant)> {
        self.limits.errors_left(&route_of("GET", path))
    }

    fn log(&self, line: String) {
        if let Some(sink) = &self.config.log {
            sink(line);
        }
    }

    fn count(&self, change: impl FnOnce(&mut ClientStats)) {
        change(&mut self.stats.lock().unwrap());
    }

    fn url(&self, path: &str, query: &[(&str, String)]) -> Result<url::Url, EsiError> {
        let mut url = url::Url::parse(&format!("{}/{}", self.config.base_url, path))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    /// GET a single document.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        freshness: Freshness,
    ) -> Result<T, EsiError> {
        let entry = self.entry(&self.url(path, query)?, freshness, None).await?;
        Ok(serde_json::from_slice(&entry.body)?)
    }

    /// POST a document and read the answer. Neither is cached.
    pub async fn post<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, EsiError> {
        let body = serde_json::to_vec(body)?;
        let url = self.url(path, &[])?;
        let answer = self
            .send(Method::POST, &url, Some(body), Sending::default())
            .await?;
        Ok(serde_json::from_slice(&answer.body()?.body)?)
    }

    /// GET a document as the character whose access token `token` is, with the token as
    /// `Authorization: Bearer`, marked sensitive and not logged. The answer and when it stops being
    /// current, in unix seconds of this machine's clock from its `Expires`, are kept in memory
    /// only: an answer about a character is not written to the cache (ADR 0032).
    pub async fn get_authorized<T: DeserializeOwned>(
        &self,
        path: &str,
        token: &str,
    ) -> Result<(T, i64), EsiError> {
        let url = self.url(path, &[])?;
        let sending = Sending {
            bearer: Some(token),
            ..Sending::default()
        };
        let entry = self.send(Method::GET, &url, None, sending).await?.body()?;
        Ok((serde_json::from_slice(&entry.body)?, entry.meta.expires))
    }

    /// Where the character `character` is, with the access token `token` of its login, and when
    /// ESI's answer stops being current (ADR 0032).
    pub async fn location(&self, character: u64, token: &str) -> Result<(Location, i64), EsiError> {
        self.get_authorized(&location_path(character), token).await
    }

    /// Whether the character `character` is in game, with the access token `token` of its login,
    /// and when ESI's answer stops being current (ADR 0032).
    pub async fn online(&self, character: u64, token: &str) -> Result<(Online, i64), EsiError> {
        self.get_authorized(&online_path(character), token).await
    }

    /// Sets `destination`, a station, as a waypoint of the character `token` is for: the only
    /// one, other waypoints cleared, where `first`, else added at the end (ADR 0032). Returns the
    /// HTTP status of ESI's answer, which the view logs.
    pub async fn set_waypoint(
        &self,
        destination: i64,
        first: bool,
        token: &str,
    ) -> Result<u16, EsiError> {
        let query = [
            ("add_to_beginning", "false".to_string()),
            ("clear_other_waypoints", first.to_string()),
            ("destination_id", destination.to_string()),
        ];
        self.post_authorized(WAYPOINT_PATH, &query, token).await
    }

    /// POST to `path` with `query` and no body, as the character whose access token `token` is,
    /// and read no answer but its status: the one route that needs it sets an autopilot waypoint and answers 204
    /// with nothing (recalled, unverified; ADR 0032). The token goes in the `Authorization`
    /// header, marked sensitive, and is not logged. Nothing is cached. A request whose answer may
    /// have been lost, after a timeout, a dropped connection, a body cut off, or a server error,
    /// is not sent again, since it may have been acted on; a 420 or a 429 is, after the hold
    /// ([`Sending::resend_lost`]).
    pub(crate) async fn post_authorized(
        &self,
        path: &str,
        query: &[(&str, String)],
        token: &str,
    ) -> Result<u16, EsiError> {
        let url = self.url(path, query)?;
        let sending = Sending {
            bearer: Some(token),
            resend_lost: false,
            status_only: true,
            ..Sending::default()
        };
        match self.send(Method::POST, &url, None, sending).await? {
            Answer::Status(status) => Ok(status.as_u16()),
            Answer::Body(_) | Answer::NotModified(_) => Err(EsiError::UnexpectedNotModified),
        }
    }

    /// GET one page. ESI answers 404 past the last page, which is an empty page with a count of 0
    /// for page 2 and later. For page 1 it is an error: the endpoint itself is missing. An empty
    /// body does not read, and is an error as any body that does not.
    pub async fn page<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        number: u32,
        freshness: Freshness,
    ) -> Result<Page<T>, EsiError> {
        self.page_kept(path, query, number, freshness, None).await
    }

    /// [`page`](Self::page) for a response that does not change before `until`, in unix seconds
    /// of ESI's clock, as a contract's items until the contract expires (ADR 0030). The response
    /// is stored with that time ([`Meta::keep_until`]), at most 90 days from now: until then it
    /// answers from the cache whatever the freshness and `--expire` say, and is not pruned. A body
    /// that does not deserialize is not kept so, and is asked for again once ESI's own expiry has
    /// passed. Here an empty body, as a 204's, is an empty page with a count of 0, which for a
    /// contract's items says the contract is gone, and a 404 on a later page is an error, not the
    /// end of the pages.
    pub(crate) async fn page_until<T: DeserializeOwned>(
        &self,
        path: &str,
        number: u32,
        until: i64,
    ) -> Result<Page<T>, EsiError> {
        self.page_kept(path, &[], number, Freshness::Cached, Some(until))
            .await
    }

    /// GET page `number` of `path` as the character whose access token `token` is, with the token
    /// as `Authorization: Bearer`, marked sensitive and not logged. The answer is kept in memory
    /// only, never in the cache, as a character's location is (ADR 0032, ADR 0037): until its
    /// `Expires` it answers again without a request, as the cache would with `freshness`, and
    /// after it is asked for with its ETag. Unlike [`page`](Self::page), a 404 on a later page is
    /// an error, not the end of the pages. Returns the page and when it stops being current, in
    /// unix seconds of this machine's clock from its `Expires`.
    pub(crate) async fn page_authorized<T: DeserializeOwned>(
        &self,
        path: &str,
        number: u32,
        token: &str,
        freshness: Freshness,
    ) -> Result<(Page<T>, i64), EsiError> {
        let url = self.url(path, &[("page", number.to_string())])?;
        let key = url.as_str().to_string();
        let kept = self.character_answers.lock().unwrap().get(&key).cloned();
        let entry = match kept {
            // Until its own `Expires`, without the cache's grace.
            Some(kept)
                if freshness == Freshness::Cached
                    && !self.config.expire
                    && unix_now() < kept.meta.expires =>
            {
                self.count(|stats| stats.cache_hits += 1);
                kept
            }
            kept => {
                let sending = Sending {
                    etag: kept.as_ref().and_then(|kept| kept.meta.etag.as_deref()),
                    bearer: Some(token),
                    ..Sending::default()
                };
                let entry = match (self.send(Method::GET, &url, None, sending).await?, kept) {
                    (Answer::Body(entry), _) => entry,
                    (Answer::NotModified(meta), Some(kept)) => Entry {
                        meta: Meta {
                            etag: meta.etag.or(kept.meta.etag),
                            modified: meta.modified.or(kept.meta.modified),
                            pages: meta.pages.or(kept.meta.pages),
                            expires: meta.expires,
                            keep_until: None,
                        },
                        body: kept.body,
                    },
                    (Answer::NotModified(_) | Answer::Status(_), _) => {
                        return Err(EsiError::UnexpectedNotModified);
                    }
                };
                let mut answers = self.character_answers.lock().unwrap();
                answers.insert(key, entry.clone());
                entry
            }
        };
        let expires = entry.meta.expires;
        Ok((self.page_of(&url, entry, number, false).await?, expires))
    }

    /// The page of [`page_until`](Self::page_until) from the cache alone, while it is kept there:
    /// `None` when it would have to be asked for, or does not read. Nothing is asked of ESI.
    pub(crate) async fn kept_page<T: DeserializeOwned>(
        &self,
        path: &str,
        number: u32,
    ) -> Option<Page<T>> {
        let url = self.url(path, &[("page", number.to_string())]).ok()?;
        let entry = self.cache.as_ref()?.read(&cache::key_of(&url)).await?;
        let now = unix_now();
        if !entry.meta.keep_until.is_some_and(|until| now < until) {
            return None;
        }
        let page = self.page_of(&url, entry, number, true).await.ok()?;
        self.count(|stats| stats.cache_hits += 1);
        Some(page)
    }

    async fn page_kept<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        number: u32,
        freshness: Freshness,
        until: Option<i64>,
    ) -> Result<Page<T>, EsiError> {
        let mut query = query.to_vec();
        query.push(("page", number.to_string()));
        let url = self.url(path, &query)?;
        let entry = match self.entry(&url, freshness, until).await {
            Ok(entry) => entry,
            Err(error) if error.is_not_found() && number > 1 && until.is_none() => {
                return Ok(Page {
                    number,
                    items: Vec::new(),
                    pages: 0,
                    modified: None,
                });
            }
            Err(error) => return Err(error),
        };
        self.page_of(&url, entry, number, until.is_some()).await
    }

    /// The page a response holds. For one `kept` until a later time an empty body, as a 204's, is
    /// an empty page with a count of 0. A count over [`MOST_PAGES`] or a body that does not read
    /// is an error, and a response kept until a later time is then kept no longer.
    async fn page_of<T: DeserializeOwned>(
        &self,
        url: &url::Url,
        entry: Entry,
        number: u32,
        kept: bool,
    ) -> Result<Page<T>, EsiError> {
        if kept && entry.body.is_empty() {
            return Ok(Page {
                number,
                items: Vec::new(),
                pages: 0,
                modified: entry.meta.modified,
            });
        }
        let pages = entry.meta.pages.unwrap_or(1);
        let read = match pages > MOST_PAGES {
            true => Err(EsiError::TooManyPages {
                pages: pages.into(),
            }),
            false => serde_json::from_slice(&entry.body).map_err(EsiError::from),
        };
        match read {
            Ok(items) => Ok(Page {
                number,
                items,
                pages,
                modified: entry.meta.modified,
            }),
            Err(error) => {
                if entry.meta.keep_until.is_some() {
                    self.unkeep(url, entry).await;
                }
                Err(error)
            }
        }
    }

    /// Stores a response kept until a later time again without that time, so that its own
    /// expiry governs it.
    async fn unkeep(&self, url: &url::Url, mut entry: Entry) {
        let Some(cache) = &self.cache else {
            return;
        };
        entry.meta.keep_until = None;
        if let Err(error) = cache.write(&cache::key_of(url), entry).await {
            self.log(format!("[CACHE WRITE FAILED] {}: {error}", url.path()));
        }
    }

    /// Pages 1 to `last` of `path`, stored by [`page_until`](Self::page_until), kept no longer:
    /// they answer as any response until ESI's own expiry and are then asked for again.
    pub(crate) async fn unkeep_pages(&self, path: &str, last: u32) {
        let Some(cache) = &self.cache else {
            return;
        };
        for number in 1..=last {
            let Ok(url) = self.url(path, &[("page", number.to_string())]) else {
                continue;
            };
            let entry = cache.read(&cache::key_of(&url)).await;
            if let Some(entry) = entry.filter(|entry| entry.meta.keep_until.is_some()) {
                self.unkeep(&url, entry).await;
            }
        }
    }

    /// How many pages the cached first page of an endpoint said there are, current or not. Nothing
    /// is asked of ESI.
    pub async fn cached_pages(&self, path: &str, query: &[(&str, String)]) -> Option<u32> {
        let mut query = query.to_vec();
        query.push(("page", "1".to_string()));
        let key = cache::key_of(&self.url(path, &query).ok()?);
        let entry = self.cache.as_ref()?.read(&key).await?;
        entry.meta.pages
    }

    /// When the cached pages of a listing stop being current, in unix seconds: the earliest of
    /// them, with the client's grace. `None` when its first page, or any page that the first
    /// announced, is not cached. Nothing is asked of ESI.
    pub async fn cached_until(&self, path: &str) -> Option<i64> {
        let cache = self.cache.as_ref()?;
        let grace = self.config.cache_grace.as_secs() as i64;
        let read = |number: u32| async move {
            let url = self.url(path, &[("page", number.to_string())]).ok()?;
            cache.read(&cache::key_of(&url)).await
        };
        let first = read(1).await?;
        let mut until = first.meta.expires;
        for number in 2..=first.meta.pages.unwrap_or(1) {
            until = until.min(read(number).await?.meta.expires);
        }
        Some(until + grace)
    }

    /// GET several pages of one endpoint in parallel, each reported as it arrives. The client's own
    /// limit decides how many are in flight. Returns them in page order.
    pub async fn pages<T: DeserializeOwned + Send + 'static>(
        self: &Arc<Self>,
        path: &str,
        query: &[(&str, String)],
        numbers: impl IntoIterator<Item = u32>,
        freshness: Freshness,
        mut on_page: impl FnMut(),
    ) -> Vec<(u32, Result<Page<T>, EsiError>)> {
        let query: Vec<(String, String)> = query
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect();
        let mut tasks = JoinSet::new();
        let mut number_of = std::collections::HashMap::new();
        for number in numbers {
            let (client, path, query) = (self.clone(), path.to_string(), query.clone());
            let task = tasks.spawn(async move {
                let query: Vec<(&str, String)> = query
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.clone()))
                    .collect();
                client.page(&path, &query, number, freshness).await
            });
            number_of.insert(task.id(), number);
        }
        let mut results = Vec::with_capacity(number_of.len());
        while let Some(joined) = tasks.join_next_with_id().await {
            on_page();
            match joined {
                Ok((id, result)) => results.push((number_of[&id], result)),
                Err(failure) => results.push((
                    number_of[&failure.id()],
                    Err(EsiError::Task(failure.to_string())),
                )),
            }
        }
        results.sort_by_key(|(number, _)| *number);
        results
    }

    /// Whether a cached response answers without asking ESI: one kept until a later time does
    /// until then, whatever `freshness` and `--expire` say.
    fn answers_from_cache(&self, meta: &Meta, freshness: Freshness) -> bool {
        let now = unix_now();
        if meta.keep_until.is_some_and(|until| now < until) {
            return true;
        }
        freshness == Freshness::Cached
            && !self.config.expire
            && now < meta.expires + self.config.cache_grace.as_secs() as i64
    }

    /// The response for a URL, from the cache when it answers, else from ESI. With `until`, a new
    /// response is stored as kept until then ([`page_until`](Self::page_until)).
    async fn entry(
        &self,
        url: &url::Url,
        freshness: Freshness,
        until: Option<i64>,
    ) -> Result<Entry, EsiError> {
        let key = cache::key_of(url);
        let cached = match &self.cache {
            Some(cache) => cache.read(&key).await,
            None => None,
        };
        if let Some(entry) = &cached
            && self.answers_from_cache(&entry.meta, freshness)
        {
            self.count(|stats| stats.cache_hits += 1);
            return Ok(cached.expect("checked above"));
        }

        let etag = cached.as_ref().and_then(|entry| entry.meta.etag.clone());
        let sending = Sending {
            etag: etag.as_deref(),
            ..Sending::default()
        };
        let answer = self.send(Method::GET, url, None, sending).await;
        let mut entry = match (answer, cached) {
            (Ok(Answer::Body(entry)), _) => entry,
            // The body is the cached one. Headers the 304 left out keep their cached value.
            (Ok(Answer::NotModified(meta)), Some(cached)) => Entry {
                meta: Meta {
                    etag: meta.etag.or(cached.meta.etag),
                    modified: meta.modified.or(cached.meta.modified),
                    pages: meta.pages.or(cached.meta.pages),
                    expires: meta.expires,
                    keep_until: None,
                },
                body: cached.body,
            },
            (Ok(Answer::NotModified(_) | Answer::Status(_)), _) => {
                return Err(EsiError::UnexpectedNotModified);
            }
            (Err(error), _) => return Err(error),
        };
        let now = unix_now();
        entry.meta.keep_until = until
            .map(|until| until.min(now + LONGEST_KEPT))
            .filter(|&until| until > now);
        // The body is in hand, so a cache that cannot take it costs the next run a fetch rather
        // than costing this one the result.
        if let Some(cache) = &self.cache
            && let Err(error) = cache.write(&key, entry.clone()).await
        {
            self.log(format!("[CACHE WRITE FAILED] {}: {error}", url.path()));
        }
        Ok(entry)
    }

    /// Sends a request until it is answered, retrying what can be retried, and counts the outcome.
    async fn send(
        &self,
        method: Method,
        url: &url::Url,
        body: Option<Vec<u8>>,
        sending: Sending<'_>,
    ) -> Result<Answer, EsiError> {
        let answer = self.send_uncounted(method, url, body, sending).await;
        self.count(|stats| match &answer {
            Ok(Answer::Body(entry)) => {
                stats.fetched += 1;
                stats.bytes += entry.body.len() as u64;
            }
            Ok(Answer::Status(_)) => stats.fetched += 1,
            Ok(Answer::NotModified(_)) => stats.not_modified += 1,
            Err(_) => stats.errors += 1,
        });
        answer
    }

    async fn send_uncounted(
        &self,
        method: Method,
        url: &url::Url,
        body: Option<Vec<u8>>,
        sending: Sending<'_>,
    ) -> Result<Answer, EsiError> {
        let Sending {
            etag,
            bearer,
            resend_lost,
            status_only,
        } = sending;
        let route = route_of(method.as_str(), url.path());
        let mut attempt = 0u32;
        let mut refused = 0u32;
        // The turn of a request that is sent again after a server error or a dropped connection.
        let mut kept = None;
        loop {
            let (permit, gate) = match kept.take() {
                Some(turn) => {
                    self.limits.wait_for_hold().await;
                    turn
                }
                None => {
                    let waiting = Counted::new(&self.stats, |stats| &mut stats.waiting);
                    let turn = self.turn(&route).await;
                    drop(waiting);
                    turn
                }
            };
            let in_flight = Counted::new(&self.stats, |stats| &mut stats.in_flight);

            let http = match bearer {
                Some(_) => &self.bearer_http,
                None => &self.http,
            };
            let mut request = http
                .request(method.clone(), url.clone())
                .timeout(self.config.timeout)
                .header(ACCEPT, "application/json");
            if let Some(etag) = etag {
                request = request.header(IF_NONE_MATCH, etag);
            }
            if let Some(token) = bearer {
                // Marked sensitive, so that no debug output of the request shows it.
                request = request.bearer_auth(token);
            }
            // The browser's HTTP cache is left out: an answer from it would carry the
            // `X-Ratelimit-Used` of an older response, counted as tokens spent now. The client's
            // own store keeps responses and sends their ETags.
            #[cfg(target_arch = "wasm32")]
            {
                request = request.fetch_cache_no_store();
            }
            if let Some(body) = &body {
                request = request
                    .header(CONTENT_TYPE, "application/json")
                    .body(body.clone());
            }
            let response = match request.send().await {
                Ok(response) => response,
                // Nothing arrived: a timeout, a reset, or no connection. The request keeps its
                // turn while it waits, as for a server error.
                Err(error) if !resend_lost => return Err(EsiError::Http(error)),
                Err(error) => {
                    drop(in_flight);
                    self.back_off(&mut attempt, EsiError::Http(error)).await?;
                    kept = Some((permit, gate));
                    continue;
                }
            };
            let status = response.status();
            let headers = response.headers().clone();
            if let Some(sink) = &self.config.on_response {
                sink(url.path(), status.as_u16(), &headers);
            }
            self.limits.record(&route, &headers);
            self.limits.count(&route, &headers);
            if let Some(used) = number(&headers, "x-ratelimit-used") {
                self.count(|stats| stats.tokens += used);
            }
            let errors_left = number(&headers, "x-esi-error-limit-remain");
            let resets_in = number(&headers, "x-esi-error-limit-reset");
            if let (Some(remain), Some(reset)) = (errors_left, resets_in) {
                // With no errors left, ESI answers everything with 420 until the window resets.
                // What would be retried, a 420, a 429, or a server error, is the limit; any other
                // response is the answer it is, as a body that succeeded or a 404.
                if remain == 0 {
                    if self.limits.hold(reset) {
                        self.log(format!(
                            "[ERROR LIMIT] no errors left in ESI's window; holding requests for {}s",
                            reset + 1
                        ));
                    }
                    let limited = status.as_u16() == 420
                        || status == StatusCode::TOO_MANY_REQUESTS
                        || (status.is_server_error() && resend_lost);
                    if limited {
                        return Err(EsiError::RateLimit {
                            remain: 0,
                            reset: reset as u32,
                        });
                    }
                }
            }

            if status == StatusCode::NOT_MODIFIED {
                return Ok(Answer::NotModified(meta(&headers)));
            }
            if status.is_success() && status_only {
                return Ok(Answer::Status(status));
            }
            if status.is_success() {
                match response.bytes().await {
                    Ok(body) => {
                        let entry = Entry {
                            meta: meta(&headers),
                            body: body.to_vec(),
                        };
                        return Ok(Answer::Body(entry));
                    }
                    // The connection broke partway through the body.
                    Err(error) if !resend_lost => return Err(EsiError::Http(error)),
                    Err(error) => {
                        drop(in_flight);
                        self.back_off(&mut attempt, EsiError::Http(error)).await?;
                        kept = Some((permit, gate));
                        continue;
                    }
                }
            }

            // The group's budget is spent. ESI says when enough of it is back in Retry-After, so
            // everything not yet sent waits that long. A 429 without the header comes from deeper
            // in the game server, and only this request backs off.
            if status == StatusCode::TOO_MANY_REQUESTS {
                if refused >= retry::MAX_RATE_LIMIT_RETRIES {
                    let message = response.text().await.unwrap_or_default();
                    return Err(EsiError::Esi {
                        status: 429,
                        message,
                    });
                }
                drop((in_flight, permit));
                self.count(|stats| stats.retries += 1);
                match number(&headers, "retry-after") {
                    Some(seconds) => {
                        if self.limits.hold(seconds) {
                            self.log(format!(
                                "[RATE LIMIT] ESI answered 429 on {}; holding requests for {}s",
                                url.path(),
                                seconds + 1
                            ));
                        }
                    }
                    None => crate::rt::time::sleep(retry::backoff_delay(refused)).await,
                }
                refused += 1;
                continue;
            }

            // A server error may have come after the request was acted on: it is the answer.
            if status.is_server_error() && !resend_lost {
                let message = response.text().await.unwrap_or_default();
                return Err(EsiError::Esi {
                    status: status.as_u16(),
                    message,
                });
            }

            if status.as_u16() == 420 || status.is_server_error() {
                drop(in_flight);
                // A server error keeps the request's turn while it waits, so it runs through its
                // retries before requests that wait for a turn are sent, rather than after all of
                // them. When ESI is down, a job then learns it from its first requests (ADR 0026).
                // A 420 is the error limit, which the hold answers.
                let keep = status.is_server_error().then_some((permit, gate));
                let error = EsiError::Throttle {
                    status: status.as_u16(),
                };
                self.back_off(&mut attempt, error).await?;
                kept = keep;
                continue;
            }

            let message = response.text().await.unwrap_or_default();
            return Err(EsiError::Esi {
                status: status.as_u16(),
                message,
            });
        }
    }

    /// Waits out the backoff of one more attempt, or returns `error` when there are none left.
    async fn back_off(&self, attempt: &mut u32, error: EsiError) -> Result<(), EsiError> {
        if *attempt >= self.config.retries {
            return Err(error);
        }
        self.count(|stats| stats.retries += 1);
        crate::rt::time::sleep(retry::backoff_delay(*attempt)).await;
        *attempt += 1;
        Ok(())
    }

    /// Waits until a request on `route` may be sent.
    ///
    /// While the route's group is low on budget its requests go one at a time: each holds the
    /// group's gate until its answer is in, so when a hold ends one request finds out whether the
    /// budget is back, instead of every waiting one at once. The hold is checked again with the
    /// gate and a permit in hand, since another response may have started one meanwhile.
    async fn turn(
        &self,
        route: &str,
    ) -> (
        tokio::sync::SemaphorePermit<'_>,
        Option<tokio::sync::OwnedMutexGuard<()>>,
    ) {
        loop {
            self.limits.wait_for_hold().await;
            let gate = match self.limits.low_gate(route) {
                Some(gate) => Some(gate.lock_owned().await),
                None => None,
            };
            if self.limits.held_until().is_some() {
                continue;
            }
            // A request that waited for the gate may find the budget back, and then is not paced.
            if let Some(line) = self.limits.pace(route).await {
                self.log(line);
            }
            let permit = self
                .permits
                .acquire()
                .await
                .expect("the semaphore is never closed");
            if self.limits.held_until().is_some() {
                continue;
            }
            // The budget can turn low while this request waits for a permit. Without a gate it
            // goes round again to take one, rather than adding to the requests in flight.
            if gate.is_none() && self.limits.low_gate(route).is_some() {
                continue;
            }
            return (permit, gate);
        }
    }
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn number(headers: &HeaderMap, name: &str) -> Option<u64> {
    text(headers, name)?.trim().parse().ok()
}

/// An HTTP date in unix seconds.
fn date(headers: &HeaderMap, name: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc2822(text(headers, name)?)
        .ok()
        .map(|time| time.timestamp())
}

fn meta(headers: &HeaderMap) -> Meta {
    // The lifetime is taken between two of the server's times, so a local clock that is off does
    // not make responses look current or expired.
    let now = unix_now();
    let lifetime = date(headers, "expires")
        .map_or(DEFAULT_LIFETIME, |expires| {
            expires - date(headers, "date").unwrap_or(now)
        })
        .max(0);
    Meta {
        etag: text(headers, "etag").map(str::to_string),
        modified: date(headers, "last-modified"),
        expires: now + lifetime,
        pages: number(headers, "x-pages").map(|pages| u32::try_from(pages).unwrap_or(u32::MAX)),
        keep_until: None,
    }
}

// Native only: tokio's runtime, the local test server, and files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
