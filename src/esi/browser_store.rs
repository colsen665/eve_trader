//! The response store of the browser build: the Cache API (ADR 0027), which a page reaches without
//! a service worker and which holds far more than `localStorage`'s few megabytes.
//!
//! The Cache API keeps request and response pairs. Each entry is a response whose body is the bytes
//! [`encode`](super::cache::encode) wrote, filed under a request whose URL names the key
//! ([`entry_url`]). The time of writing, which [`CacheStore::prune`](super::cache::CacheStore::prune)
//! goes by, is a header of that response ([`WRITTEN`]), so a write is one `put` that replaces the
//! entry under the same URL. The URLs are never fetched.

#[cfg(target_arch = "wasm32")]
pub use store::CacheApiStore;

use crate::rt::clock::{SystemTime, UNIX_EPOCH};
use std::time::Duration;

/// What every entry URL starts with. An absolute URL rather than a path under the page, so the
/// entries do not depend on where the page is served from. The `.invalid` domain is reserved
/// (RFC 2606) and never resolves, which says the URL names an entry and is not a place to fetch.
const ENTRY_PREFIX: &str = "https://cache.invalid/eve_trader/esi";

/// The response header that holds when an entry counts as written for pruning, in unix
/// milliseconds: the time the cache gives with the write, later than the write for an entry it
/// keeps longer.
#[cfg(target_arch = "wasm32")]
const WRITTEN: &str = "x-written";

/// The URL the entry `key` is filed under. The key goes in the query, form-encoded, rather than in
/// the path, since the browser resolves a path segment such as `..` away when it parses the URL,
/// and keeps the query as written.
fn entry_url(key: &str) -> String {
    url::Url::parse_with_params(ENTRY_PREFIX, &[("key", key)])
        .expect("the prefix is a valid URL")
        .into()
}

/// The key a URL names, or `None` for a URL [`entry_url`] did not write, so that what else a cache
/// of the same name holds is left alone.
fn parse_entry_url(text: &str) -> Option<String> {
    let url = url::Url::parse(text).ok()?;
    if &url[..url::Position::AfterPath] != ENTRY_PREFIX {
        return None;
    }
    let mut pairs = url.query_pairs();
    match (pairs.next(), pairs.next()) {
        (Some((name, key)), None) if name == "key" => Some(key.into_owned()),
        _ => None,
    }
}

/// The value of [`WRITTEN`] for `time`. A time before 1970 is written as 1970.
fn written_value(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    since.as_millis().to_string()
}

/// The time a [`WRITTEN`] value holds, or `None` for a value [`written_value`] did not write.
fn parse_written(value: &str) -> Option<SystemTime> {
    let millis = value.parse().ok()?;
    UNIX_EPOCH.checked_add(Duration::from_millis(millis))
}

#[cfg(target_arch = "wasm32")]
mod store {
    use super::{WRITTEN, entry_url, parse_entry_url, parse_written, written_value};
    use crate::esi::cache::{CacheStore, StoreFuture};
    use crate::rt::clock::SystemTime;
    use std::io;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Cache, CacheStorage, Headers, Request, Response, ResponseInit};

    /// Entries in one named cache of the Cache API, kept between visits until the browser evicts
    /// them or the page deletes the cache. Every operation goes through a promise; a rejected one
    /// is an error carrying the browser's message, which the response cache takes as a miss or a
    /// write not kept, so a store that stops working costs requests rather than the run.
    #[derive(Debug, Clone)]
    pub struct CacheApiStore {
        cache: Cache,
    }

    impl CacheApiStore {
        /// Opens the cache `name`, creating it when there is none.
        ///
        /// Fails with [`io::ErrorKind::Unsupported`] where the page has no Cache API, which is a
        /// page that is not a secure context: one served over plain HTTP from anywhere but
        /// `localhost`. Fails with [`io::ErrorKind::Other`] where the browser refuses to open the
        /// cache, as some do in private windows. Either way the page can fall back to a
        /// [`MemoryStore`](crate::esi::cache::MemoryStore), which keeps the responses for the
        /// visit only.
        pub async fn open(name: &str) -> io::Result<Self> {
            let caches = cache_storage()?;
            let cache = settle(caches.open(name), "open the response cache").await?;
            let cache = cache
                .dyn_into::<Cache>()
                .map_err(|value| js_error("open the response cache", &value))?;
            Ok(Self { cache })
        }

        /// The requests this store's entries are filed under. Other requests in the same cache
        /// are left out.
        async fn entries(&self, doing: &str) -> io::Result<Vec<Request>> {
            let requests = settle(self.cache.keys(), doing).await?;
            let requests = requests
                .dyn_into::<js_sys::Array>()
                .map_err(|value| js_error(doing, &value))?;
            Ok(requests
                .iter()
                .filter_map(|request| request.dyn_into::<Request>().ok())
                .filter(|request| parse_entry_url(&request.url()).is_some())
                .collect())
        }

        /// Deletes the entry of `request`; `false` when it was already gone.
        async fn delete(&self, request: &Request, doing: &str) -> io::Result<bool> {
            let deleted = settle(self.cache.delete_with_request(request), doing).await?;
            Ok(deleted.as_bool() == Some(true))
        }
    }

    impl CacheStore for CacheApiStore {
        fn read<'a>(&'a self, key: &'a str) -> StoreFuture<'a, io::Result<Option<Vec<u8>>>> {
            Box::pin(async move {
                const DOING: &str = "read a cached response";
                let found = settle(self.cache.match_with_str(&entry_url(key)), DOING).await?;
                // `match` resolves to `undefined` when the cache holds no such request.
                if found.is_undefined() {
                    return Ok(None);
                }
                let response = found
                    .dyn_into::<Response>()
                    .map_err(|value| js_error(DOING, &value))?;
                let body = response
                    .array_buffer()
                    .map_err(|value| js_error(DOING, &value))?;
                let body = settle(body, DOING).await?;
                Ok(Some(js_sys::Uint8Array::new(&body).to_vec()))
            })
        }

        /// `put` adds the entry once it has read the whole body, replacing the one under the same
        /// URL in the same step, so a `match` running meanwhile finds the old entry or the new one,
        /// never a part of either. That is the Cache API's specification; it is not observed here.
        fn write<'a>(
            &'a self,
            key: &'a str,
            bytes: Vec<u8>,
            written: SystemTime,
        ) -> StoreFuture<'a, io::Result<()>> {
            Box::pin(async move {
                const DOING: &str = "write a cached response";
                let headers = Headers::new().map_err(|value| js_error(DOING, &value))?;
                headers
                    .set(WRITTEN, &written_value(written))
                    .map_err(|value| js_error(DOING, &value))?;
                let init = ResponseInit::new();
                init.set_headers_headers(&headers);
                let body = js_sys::Uint8Array::from(bytes.as_slice());
                let response = Response::new_with_opt_buffer_source_and_init(Some(&body), &init)
                    .map_err(|value| js_error(DOING, &value))?;
                settle(self.cache.put_with_str(&entry_url(key), &response), DOING)
                    .await
                    .map(drop)
            })
        }

        /// Reads each entry's [`WRITTEN`] header, one `match` per entry. An entry without a time
        /// that reads, or that does not read at all, is passed over, as is one that cannot be
        /// deleted.
        fn prune(&self, limit: SystemTime) -> StoreFuture<'_, io::Result<usize>> {
            Box::pin(async move {
                const DOING: &str = "prune the response cache";
                let mut deleted = 0;
                for request in self.entries(DOING).await? {
                    let Ok(found) = settle(self.cache.match_with_request(&request), DOING).await
                    else {
                        continue;
                    };
                    let written = found
                        .dyn_into::<Response>()
                        .ok()
                        .and_then(|response| response.headers().get(WRITTEN).ok().flatten())
                        .and_then(|value| parse_written(&value));
                    if written.is_some_and(|time| time < limit)
                        && self.delete(&request, DOING).await.unwrap_or(false)
                    {
                        deleted += 1;
                    }
                }
                Ok(deleted)
            })
        }

        /// Other requests in the same cache stay.
        fn clear(&self) -> StoreFuture<'_, io::Result<usize>> {
            Box::pin(async move {
                const DOING: &str = "clear the response cache";
                let mut deleted = 0;
                for request in self.entries(DOING).await? {
                    if self.delete(&request, DOING).await? {
                        deleted += 1;
                    }
                }
                Ok(deleted)
            })
        }
    }

    /// The page's (or a worker's) `caches`. Read from the global object rather than through
    /// `Window`, so it serves a worker too, and checked for `undefined`, which is what a context
    /// that is not secure gives: the property is defined only where the Cache API is.
    fn cache_storage() -> io::Result<CacheStorage> {
        let caches = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("caches"))
            .map_err(|value| js_error("reach the Cache API", &value))?;
        if caches.is_undefined() || caches.is_null() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the Cache API is not available: it needs a page served over HTTPS or from \
                 localhost",
            ));
        }
        caches
            .dyn_into::<CacheStorage>()
            .map_err(|value| js_error("reach the Cache API", &value))
    }

    /// Waits for `promise`, with a rejection turned into an error that says what was being done.
    async fn settle(promise: js_sys::Promise, doing: &str) -> io::Result<JsValue> {
        JsFuture::from(promise)
            .await
            .map_err(|value| js_error(doing, &value))
    }

    fn js_error(doing: &str, value: &JsValue) -> io::Error {
        io::Error::other(format!("could not {doing}: {}", js_message(value)))
    }

    /// A readable message for a thrown value. Browsers reject with a `DOMException`, such as a
    /// `QuotaExceededError` when the origin's storage is full, which has a name and a message but
    /// is not a JavaScript `Error` in every browser, so both are read as plain properties.
    fn js_message(value: &JsValue) -> String {
        if let Some(text) = value.as_string() {
            return text;
        }
        let property = |name: &str| {
            js_sys::Reflect::get(value, &JsValue::from_str(name))
                .ok()
                .and_then(|property| property.as_string())
                .filter(|text| !text.is_empty())
        };
        match (property("name"), property("message")) {
            (Some(name), Some(message)) => format!("{name}: {message}"),
            (Some(text), None) | (None, Some(text)) => text,
            (None, None) => format!("{value:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_url_names_its_key() {
        assert_eq!(
            entry_url("markets_10000002_orders_order_type_sell_page_1"),
            "https://cache.invalid/eve_trader/esi?key=markets_10000002_orders_order_type_sell_page_1"
        );
    }

    #[test]
    fn every_key_reads_back_from_its_url() {
        // `key_of` gives letters, digits, `_`, and `-`; the store takes any text.
        for key in [
            "markets_10000002_orders_order_type_sell_page_1",
            "universe_names",
            "a-b",
            "..",
            ".",
            "a&key=b",
            "a=b c+d%20e/f?g#h",
            "Amarr_ö_日本",
            "",
        ] {
            let url = entry_url(key);
            assert_eq!(parse_entry_url(&url), Some(key.to_string()), "{url}");
            // What the browser gives back from `keys()` is the URL as its parser serializes it,
            // which follows the same standard as the `url` crate.
            assert_eq!(url::Url::parse(&url).unwrap().as_str(), url, "{key}");
        }
    }

    #[test]
    fn a_url_this_store_did_not_write_names_no_entry() {
        for url in [
            "https://cache.invalid/eve_trader/esi/other?key=a",
            "https://cache.invalid/eve_lpstore/esi?key=a",
            "https://example.com/eve_trader/esi?key=a",
            "https://cache.invalid/eve_trader/esi",
            "https://cache.invalid/eve_trader/esi?other=a",
            "https://cache.invalid/eve_trader/esi?key=a&key=b",
            "https://cache.invalid/eve_trader/esi?key=a&expiry=1",
            "not a url",
        ] {
            assert_eq!(parse_entry_url(url), None, "{url}");
        }
    }

    #[test]
    fn the_time_of_writing_reads_back_to_the_millisecond() {
        let time = UNIX_EPOCH + Duration::from_millis(1_790_000_000_123);
        assert_eq!(written_value(time), "1790000000123");
        assert_eq!(parse_written("1790000000123"), Some(time));
        let now = SystemTime::now();
        let read = parse_written(&written_value(now)).unwrap();
        assert!(read <= now && now.duration_since(read).unwrap() < Duration::from_millis(1));
        for value in ["", "soon", "-1", "1.5", " 1"] {
            assert_eq!(parse_written(value), None, "{value:?}");
        }
    }
}
