//! The ESI response cache: what is kept about a response, the bytes it is kept as, and when it is
//! pruned. Where the entries are kept is a [`CacheStore`]: a directory of gzipped files natively
//! ([`FileStore`]), memory in the tests and in a page without lasting storage ([`MemoryStore`]),
//! and the browser's Cache API in the page (ADR 0027). An entry is kept past its expiry so its
//! ETag can be sent back, and is replaced by the next response. One not rewritten for [`MAX_AGE`]
//! is pruned, except one that does not change before a later time, such as a contract's items
//! until the contract expires (ADR 0030), which is kept until then ([`Meta::keep_until`]).

use crate::rt::clock::{SystemTime, UNIX_EPOCH};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::io::{self, Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::pin::Pin;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Responses not rewritten for this long are deleted at startup, unless they are kept longer
/// ([`Meta::keep_until`]).
pub const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// What is kept about a response beside its body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub etag: Option<String>,
    /// `Last-Modified` in unix seconds, which is when ESI took the data.
    pub modified: Option<i64>,
    /// When the response stops being current, in unix seconds of this machine's clock.
    pub expires: i64,
    pub pages: Option<u32>,
    /// Until when the response does not change, in unix seconds of this machine's clock, when the
    /// request said so, as for a contract's items. It answers from the cache until then, and is
    /// not pruned before. Left out of the stored metadata when there is none, so entries written
    /// before it existed read the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_until: Option<i64>,
}

/// A response's metadata and its body, not yet deserialized.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub meta: Meta,
    pub body: Vec<u8>,
}

/// What a [`CacheStore`] operation returns. `Send` natively, where the client's requests run on
/// tokio's worker threads; not in the browser, whose storage futures are not `Send`.
#[cfg(not(target_arch = "wasm32"))]
pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What a [`CacheStore`] operation returns. `Send` natively, where the client's requests run on
/// tokio's worker threads; not in the browser, whose storage futures are not `Send`.
#[cfg(target_arch = "wasm32")]
pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// A store as the cache holds it. Natively the client is shared between tokio's threads, so its
/// store is too; the browser has one thread, and its storage handles are neither `Send` nor `Sync`.
#[cfg(not(target_arch = "wasm32"))]
pub type SharedStore = Arc<dyn CacheStore + Send + Sync>;

/// A store as the cache holds it. Natively the client is shared between tokio's threads, so its
/// store is too; the browser has one thread, and its storage handles are neither `Send` nor `Sync`.
#[cfg(target_arch = "wasm32")]
pub type SharedStore = Arc<dyn CacheStore>;

/// Where the cache keeps its entries. A store keeps bytes under a key, with the time they were
/// written; [`Cache`] decides what the bytes hold ([`encode`]) and when an entry is old enough to
/// delete ([`MAX_AGE`]).
///
/// A key is what [`key_of`] gives: ASCII letters, digits, `_`, and `-`.
///
/// The operations return boxed futures rather than being `async fn`, so the client can hold any
/// store as a trait object.
pub trait CacheStore: fmt::Debug {
    /// The bytes last written under `key`, or `None` when there are none. The cache takes an
    /// error, such as a file that does not read, as a miss.
    fn read<'a>(&'a self, key: &'a str) -> StoreFuture<'a, io::Result<Option<Vec<u8>>>>;

    /// Keeps `bytes` under `key`, replacing what was there, and notes `written` as its time of
    /// writing for [`prune`](Self::prune). The cache gives the time of the call, or a later one
    /// for an entry it keeps longer ([`Meta::keep_until`]), so a store prunes by that one time and
    /// never reads an entry to prune it. A read sees all of the old bytes or all of the new ones,
    /// never a part, since another request can read the key while it is written.
    fn write<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        written: SystemTime,
    ) -> StoreFuture<'a, io::Result<()>>;

    /// Deletes the entries last written before `limit`, and returns how many it deleted. An entry
    /// that cannot be deleted is passed over.
    fn prune(&self, limit: SystemTime) -> StoreFuture<'_, io::Result<usize>>;

    /// Deletes every entry, and returns how many there were. What the store holds besides its
    /// entries stays.
    fn clear(&self) -> StoreFuture<'_, io::Result<usize>>;
}

/// The response cache over a [`CacheStore`]. A clone shares the store.
#[derive(Debug, Clone)]
pub struct Cache {
    store: SharedStore,
}

impl Cache {
    /// A cache in the directory `dir`, one gzipped file per URL ([`FileStore`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self::with_store(Arc::new(FileStore::new(dir)))
    }

    pub fn with_store(store: SharedStore) -> Self {
        Self { store }
    }

    /// The response stored for `key`, current or not. An entry that does not read or decode is a
    /// miss.
    pub async fn read(&self, key: &str) -> Option<Entry> {
        let bytes = self.store.read(key).await.ok()??;
        crate::rt::spawn_blocking(move || decode(&bytes).ok())
            .await
            .ok()
            .flatten()
    }

    /// Stores a response, replacing what was there.
    pub async fn write(&self, key: &str, entry: Entry) -> io::Result<()> {
        let written = written_for_prune(SystemTime::now(), entry.meta.keep_until);
        let bytes = crate::rt::spawn_blocking(move || encode(&entry))
            .await
            .map_err(io::Error::other)??;
        self.store.write(key, bytes, written).await
    }

    /// Deletes responses that have not been rewritten for [`MAX_AGE`], and returns how many.
    pub async fn prune(&self) -> io::Result<usize> {
        self.prune_at(SystemTime::now()).await
    }

    /// What [`prune`](Self::prune) does when the clock reads `now`.
    pub async fn prune_at(&self, now: SystemTime) -> io::Result<usize> {
        match now.checked_sub(MAX_AGE) {
            Some(limit) => self.store.prune(limit).await,
            None => Ok(0),
        }
    }

    /// Deletes every stored response, and returns how many there were. Other files stay.
    pub async fn clear(&self) -> io::Result<usize> {
        self.store.clear().await
    }
}

/// The time an entry written `now` counts as written for pruning: `now`, or for an entry kept until
/// a later time, that time less [`MAX_AGE`] when it is later, so that pruning, which deletes what
/// was written over [`MAX_AGE`] ago, keeps it until then.
fn written_for_prune(now: SystemTime, keep_until: Option<i64>) -> SystemTime {
    keep_until
        .and_then(|until| UNIX_EPOCH.checked_add(Duration::from_secs(until.max(0) as u64)))
        .and_then(|until| until.checked_sub(MAX_AGE))
        .map_or(now, |kept| kept.max(now))
}

/// Entries as gzipped files in one directory, `{key}.json.gz`, which the first write creates.
/// Native only: the browser has no file system, and `std::process::id()`, which names the
/// temporary files, panics there.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct FileStore {
    dir: PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
static TEMP_COUNT: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
impl FileStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.json.gz"))
    }
}

/// Runs file work on a blocking thread, with a failed thread as an error.
#[cfg(not(target_arch = "wasm32"))]
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    crate::rt::spawn_blocking(work)
        .await
        .map_err(io::Error::other)?
}

#[cfg(not(target_arch = "wasm32"))]
impl CacheStore for FileStore {
    /// A missing file is `None`; one that cannot be read is an error.
    fn read<'a>(&'a self, key: &'a str) -> StoreFuture<'a, io::Result<Option<Vec<u8>>>> {
        let path = self.path(key);
        Box::pin(blocking(move || match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }))
    }

    /// The bytes are written to a temporary file and renamed, so a reader never sees half of them.
    /// `written` becomes the file's modification time, which may be in the future.
    fn write<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        written: SystemTime,
    ) -> StoreFuture<'a, io::Result<()>> {
        let path = self.path(key);
        let count = TEMP_COUNT.fetch_add(1, Ordering::Relaxed);
        let temp = self
            .dir
            .join(format!(".{key}.{}.{count}.tmp", std::process::id()));
        let dir = self.dir.clone();
        Box::pin(blocking(move || {
            std::fs::create_dir_all(dir)?;
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(&bytes)?;
            file.set_modified(written)?;
            drop(file);
            std::fs::rename(&temp, path)
        }))
    }

    /// By the files' modification times, which a write sets. Temporary files a stopped run left
    /// behind go the same way.
    fn prune(&self, limit: SystemTime) -> StoreFuture<'_, io::Result<usize>> {
        let dir = self.dir.clone();
        Box::pin(blocking(move || {
            let mut deleted = 0;
            for path in files(&dir) {
                let modified = path.metadata().and_then(|meta| meta.modified());
                if modified.is_ok_and(|time| time < limit) && std::fs::remove_file(path).is_ok() {
                    deleted += 1;
                }
            }
            Ok(deleted)
        }))
    }

    /// Other files in the directory stay.
    fn clear(&self) -> StoreFuture<'_, io::Result<usize>> {
        let dir = self.dir.clone();
        Box::pin(blocking(move || {
            let files = files(&dir);
            for path in &files {
                std::fs::remove_file(path)?;
            }
            Ok(files.len())
        }))
    }
}

/// The files a [`FileStore`] in `dir` wrote, including temporary ones a stopped run left behind.
#[cfg(not(target_arch = "wasm32"))]
fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_ours(path))
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn is_ours(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.ends_with(".json.gz") || (name.starts_with('.') && name.ends_with(".tmp"))
        })
}

/// Entries in memory, gone when the store is dropped. It builds for every target: the tests run
/// the same checks against it as against the other stores, and a page without lasting storage can
/// still share responses between the scans of one visit.
#[derive(Debug, Default)]
pub struct MemoryStore {
    entries: Mutex<HashMap<String, (Vec<u8>, SystemTime)>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CacheStore for MemoryStore {
    fn read<'a>(&'a self, key: &'a str) -> StoreFuture<'a, io::Result<Option<Vec<u8>>>> {
        let entries = self.entries.lock().unwrap();
        let bytes = entries.get(key).map(|(bytes, _)| bytes.clone());
        Box::pin(std::future::ready(Ok(bytes)))
    }

    fn write<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        written: SystemTime,
    ) -> StoreFuture<'a, io::Result<()>> {
        let mut entries = self.entries.lock().unwrap();
        entries.insert(key.to_string(), (bytes, written));
        Box::pin(std::future::ready(Ok(())))
    }

    fn prune(&self, limit: SystemTime) -> StoreFuture<'_, io::Result<usize>> {
        let mut entries = self.entries.lock().unwrap();
        let before = entries.len();
        entries.retain(|_, (_, written)| *written >= limit);
        let deleted = before - entries.len();
        Box::pin(std::future::ready(Ok(deleted)))
    }

    fn clear(&self) -> StoreFuture<'_, io::Result<usize>> {
        let mut entries = self.entries.lock().unwrap();
        let count = entries.len();
        entries.clear();
        Box::pin(std::future::ready(Ok(count)))
    }
}

/// The bytes every store keeps for an entry: the metadata as one line of JSON, then the body,
/// gzipped together.
pub fn encode(entry: &Entry) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    serde_json::to_writer(&mut encoder, &entry.meta)?;
    encoder.write_all(b"\n")?;
    encoder.write_all(&entry.body)?;
    encoder.finish()
}

/// The entry [`encode`] wrote, or an error for bytes it did not write or that were cut short.
pub fn decode(bytes: &[u8]) -> io::Result<Entry> {
    let mut text = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut text)?;
    let line = text
        .iter()
        .position(|&byte| byte == b'\n')
        .ok_or(io::ErrorKind::InvalidData)?;
    let body = text.split_off(line + 1);
    Ok(Entry {
        meta: serde_json::from_slice(&text)?,
        body,
    })
}

/// The file name a URL's response is stored under, from its path and query.
pub fn key_of(url: &url::Url) -> String {
    let mut key: String = url
        .path_segments()
        .into_iter()
        .flatten()
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    for (name, value) in url.query_pairs() {
        key.push_str(&format!("_{name}_{value}"));
    }
    key.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

// Native only: `std::process::id()` panics in the browser, which has no files either.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("eve_trader_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[cfg(test)]
pub(crate) mod store_tests;

// The file store's own tests, which the browser build has no file store for.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn entry(body: &str) -> Entry {
        Entry {
            meta: Meta {
                etag: Some("\"abc\"".to_string()),
                modified: Some(1_790_000_000),
                expires: 1_790_000_300,
                pages: Some(7),
                keep_until: None,
            },
            body: body.as_bytes().to_vec(),
        }
    }

    #[tokio::test]
    async fn a_response_reads_back_as_written() {
        let dir = scratch_dir("cache_round_trip");
        let cache = Cache::new(&dir);
        assert_eq!(cache.read("k").await, None, "no directory yet");
        cache.write("k", entry("[1,\n2]")).await.unwrap();
        assert_eq!(cache.read("k").await, Some(entry("[1,\n2]")));
        cache.write("k", entry("[3]")).await.unwrap();
        assert_eq!(cache.read("k").await, Some(entry("[3]")), "replaced");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_damaged_file_is_a_miss() {
        let dir = scratch_dir("cache_damaged");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("k.json.gz"), b"not gzip").unwrap();
        let cut = encode(&entry("[1]")).unwrap();
        std::fs::write(dir.join("cut.json.gz"), &cut[..cut.len() / 2]).unwrap();
        let cache = Cache::new(&dir);
        assert_eq!(cache.read("k").await, None);
        assert_eq!(cache.read("cut").await, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn clearing_leaves_other_files() {
        let dir = scratch_dir("cache_clear");
        let cache = Cache::new(&dir);
        cache.write("k", entry("[]")).await.unwrap();
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();
        assert_eq!(cache.clear().await.unwrap(), 1);
        assert!(dir.join("notes.txt").exists());
        assert_eq!(cache.read("k").await, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_page_and_query_has_its_own_key() {
        let key = |text: &str| key_of(&url::Url::parse(text).unwrap());
        let one = key("https://h/markets/1/orders/?order_type=sell&page=1");
        assert_eq!(one, "markets_1_orders_order_type_sell_page_1");
        assert_ne!(
            one,
            key("https://h/markets/1/orders/?order_type=sell&page=2")
        );
        assert_ne!(
            one,
            key("https://h/markets/1/orders/?order_type=buy&page=1")
        );
        assert!(!key("https://h/a/?x=../../y").contains(['/', '.']));
    }
}
