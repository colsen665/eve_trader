//! Checks every [`CacheStore`] passes, each an `async fn` given an empty store. Natively they run
//! against a [`FileStore`] in a scratch directory and a [`MemoryStore`]; in a browser, under
//! `wasm-bindgen-test`, against the Cache API store and a [`MemoryStore`].

use super::*;

fn entry(body: &[u8]) -> Entry {
    Entry {
        meta: Meta {
            etag: Some("\"abc\"".to_string()),
            modified: Some(1_790_000_000),
            expires: 1_790_000_300,
            pages: Some(7),
            keep_until: None,
        },
        body: body.to_vec(),
    }
}

/// A response reads back as written, a second write replaces it, and keys do not share entries.
pub(crate) async fn a_response_reads_back_as_written(store: SharedStore) {
    let cache = Cache::with_store(store);
    assert_eq!(cache.read("k").await, None, "nothing written yet");
    cache.write("k", entry(b"[1,\n2]")).await.unwrap();
    assert_eq!(cache.read("k").await, Some(entry(b"[1,\n2]")));
    cache.write("k", entry(b"[3]")).await.unwrap();
    assert_eq!(cache.read("k").await, Some(entry(b"[3]")), "replaced");
    assert_eq!(cache.read("other").await, None);
    cache.write("other", entry(b"[4]")).await.unwrap();
    assert_eq!(cache.read("k").await, Some(entry(b"[3]")), "kept apart");
}

/// The ETag, `Last-Modified`, the expiry, the page count, and the time the entry is kept until
/// read back, each with or without a value, and so does a body that is empty or not text.
pub(crate) async fn the_metadata_reads_back(store: SharedStore) {
    let cache = Cache::with_store(store);
    let full = Entry {
        meta: Meta {
            etag: Some("W/\"0123abcd\"".to_string()),
            modified: Some(1_790_000_000),
            expires: 1_790_000_300,
            pages: Some(412),
            keep_until: Some(1_790_100_000),
        },
        body: b"\n\xff\x00[]\n".to_vec(),
    };
    let bare = Entry {
        meta: Meta {
            etag: None,
            modified: None,
            expires: -1,
            pages: None,
            keep_until: None,
        },
        body: Vec::new(),
    };
    for (key, entry) in [("full", &full), ("bare", &bare)] {
        cache.write(key, entry.clone()).await.unwrap();
        assert_eq!(cache.read(key).await.as_ref(), Some(entry), "{key}");
    }
}

/// Bytes that are not gzip, are cut short, have no metadata line, or have metadata that does not
/// parse, are a miss rather than an error.
pub(crate) async fn a_damaged_entry_is_a_miss(store: SharedStore) {
    let gzip = |text: &[u8]| {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(text).unwrap();
        encoder.finish().unwrap()
    };
    let whole = encode(&entry(b"[1]")).unwrap();
    let damaged = [
        ("not_gzip", b"not gzip".to_vec()),
        ("cut", whole[..whole.len() / 2].to_vec()),
        ("no_line", gzip(b"{\"expires\":1}")),
        ("not_meta", gzip(b"[1]\n[1]")),
    ];
    for (key, bytes) in damaged {
        store.write(key, bytes, SystemTime::now()).await.unwrap();
    }
    let cache = Cache::with_store(store);
    for key in ["not_gzip", "cut", "no_line", "not_meta"] {
        assert_eq!(cache.read(key).await, None, "{key}");
    }
}

/// Pruning deletes a response not rewritten for 7 days, and nothing younger.
pub(crate) async fn a_response_is_pruned_after_seven_days(store: SharedStore) {
    let cache = Cache::with_store(store);
    let minute = Duration::from_secs(60);
    assert_eq!(cache.prune().await.unwrap(), 0, "nothing written yet");
    let before = SystemTime::now();
    cache.write("k", entry(b"[1]")).await.unwrap();
    let after = SystemTime::now();
    assert_eq!(cache.prune().await.unwrap(), 0);
    assert_eq!(cache.prune_at(before + MAX_AGE - minute).await.unwrap(), 0);
    assert_eq!(cache.read("k").await, Some(entry(b"[1]")), "under 7 days");
    assert_eq!(cache.prune_at(after + MAX_AGE + minute).await.unwrap(), 1);
    assert_eq!(cache.read("k").await, None, "over 7 days");
}

/// Pruning keeps a response not rewritten for 7 days while it is kept longer, as a contract's
/// items are until the contract expires, and deletes it after that.
pub(crate) async fn a_response_kept_longer_is_not_pruned_before(store: SharedStore) {
    let cache = Cache::with_store(store);
    let day = Duration::from_secs(24 * 3600);
    let now = SystemTime::now();
    let unix = |time: SystemTime| time.duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    let mut kept = entry(b"[1]");
    kept.meta.keep_until = Some(unix(now + 30 * day));
    let mut soon = entry(b"[3]");
    soon.meta.keep_until = Some(unix(now + day));
    cache.write("kept", kept.clone()).await.unwrap();
    cache.write("soon", soon).await.unwrap();
    cache.write("plain", entry(b"[2]")).await.unwrap();
    assert_eq!(cache.prune_at(now + 8 * day).await.unwrap(), 2);
    assert_eq!(cache.read("plain").await, None);
    assert_eq!(
        cache.read("soon").await,
        None,
        "kept a day, then 7 like any"
    );
    assert_eq!(cache.read("kept").await, Some(kept), "kept until day 30");
    assert_eq!(cache.prune_at(now + 29 * day).await.unwrap(), 0);
    assert_eq!(cache.prune_at(now + 31 * day).await.unwrap(), 1);
    assert_eq!(cache.read("kept").await, None, "pruned after day 30");
}

/// Clearing deletes every response and counts them.
pub(crate) async fn clearing_deletes_every_response(store: SharedStore) {
    let cache = Cache::with_store(store);
    assert_eq!(cache.clear().await.unwrap(), 0, "nothing written yet");
    cache.write("a", entry(b"[1]")).await.unwrap();
    cache.write("b", entry(b"[2]")).await.unwrap();
    cache.write("b", entry(b"[3]")).await.unwrap();
    assert_eq!(cache.clear().await.unwrap(), 2);
    assert_eq!(cache.read("a").await, None);
    assert_eq!(cache.read("b").await, None);
    assert_eq!(cache.clear().await.unwrap(), 0);
}

/// Runs each named check against a file store in a scratch directory and against a memory store.
#[cfg(not(target_arch = "wasm32"))]
macro_rules! against_each_store {
    ($($check:ident),* $(,)?) => {
        mod file {
            $(
                #[tokio::test]
                async fn $check() {
                    let dir = crate::esi::cache::scratch_dir(concat!("store_", stringify!($check)));
                    let store = std::sync::Arc::new(crate::esi::cache::FileStore::new(&dir));
                    super::$check(store).await;
                    let _ = std::fs::remove_dir_all(dir);
                }
            )*
        }

        mod memory {
            $(
                #[tokio::test]
                async fn $check() {
                    super::$check(std::sync::Arc::new(crate::esi::cache::MemoryStore::new())).await;
                }
            )*
        }
    };
}

#[cfg(not(target_arch = "wasm32"))]
against_each_store!(
    a_response_reads_back_as_written,
    the_metadata_reads_back,
    a_damaged_entry_is_a_miss,
    a_response_is_pruned_after_seven_days,
    a_response_kept_longer_is_not_pruned_before,
    clearing_deletes_every_response,
);

/// Runs each named check in a browser, under `wasm-bindgen-test`, against the Cache API store and
/// a memory store. A browser keeps its caches between runs in the same profile, so each check has
/// a cache of its own, emptied first. They need a browser and a WebDriver (README.md, "Checks").
#[cfg(target_arch = "wasm32")]
macro_rules! against_each_browser_store {
    ($($check:ident),* $(,)?) => {
        wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

        mod cache_api {
            use crate::esi::cache::CacheStore;

            $(
                #[wasm_bindgen_test::wasm_bindgen_test]
                async fn $check() {
                    let name = concat!("eve_trader_test_", stringify!($check));
                    let store = crate::esi::CacheApiStore::open(name).await.unwrap();
                    store.clear().await.unwrap();
                    super::$check(std::sync::Arc::new(store)).await;
                }
            )*
        }

        mod memory {
            $(
                #[wasm_bindgen_test::wasm_bindgen_test]
                async fn $check() {
                    super::$check(std::sync::Arc::new(crate::esi::cache::MemoryStore::new())).await;
                }
            )*
        }
    };
}

#[cfg(target_arch = "wasm32")]
against_each_browser_store!(
    a_response_reads_back_as_written,
    the_metadata_reads_back,
    a_damaged_entry_is_a_miss,
    a_response_is_pruned_after_seven_days,
    a_response_kept_longer_is_not_pruned_before,
    clearing_deletes_every_response,
);
