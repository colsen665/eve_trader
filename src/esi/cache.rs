//! ESI responses on disk, one gzipped file per URL. A file is kept past its expiry so its ETag can
//! be sent back, and is replaced by the next response.

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// Responses not rewritten for this long are deleted at startup.
const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// What is kept about a response beside its body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub etag: Option<String>,
    /// `Last-Modified` in unix seconds, which is when ESI took the data.
    pub modified: Option<i64>,
    /// When the response stops being current, in unix seconds of this machine's clock.
    pub expires: i64,
    pub pages: Option<u32>,
}

/// A response's metadata and its body, not yet deserialized.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub meta: Meta,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Cache {
    dir: PathBuf,
}

static TEMP_COUNT: AtomicU64 = AtomicU64::new(0);

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.json.gz"))
    }

    /// The response stored for `key`, current or not. A file that does not read is a miss.
    pub async fn read(&self, key: &str) -> Option<Entry> {
        let path = self.path(key);
        tokio::task::spawn_blocking(move || decode(&std::fs::read(path).ok()?).ok())
            .await
            .ok()
            .flatten()
    }

    /// Stores a response, replacing what was there. It is written to a temporary file and renamed,
    /// so a reader never sees half of one.
    pub async fn write(&self, key: &str, entry: Entry) -> io::Result<()> {
        let path = self.path(key);
        let count = TEMP_COUNT.fetch_add(1, Ordering::Relaxed);
        let temp = self
            .dir
            .join(format!(".{key}.{}.{count}.tmp", std::process::id()));
        let dir = self.dir.clone();
        tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(dir)?;
            std::fs::write(&temp, encode(&entry)?)?;
            std::fs::rename(&temp, path)
        })
        .await
        .map_err(io::Error::other)?
    }

    /// Deletes responses that have not been rewritten for [`MAX_AGE`].
    pub fn prune(&self) {
        let Some(limit) = SystemTime::now().checked_sub(MAX_AGE) else {
            return;
        };
        for path in self.files() {
            let modified = path.metadata().and_then(|meta| meta.modified());
            if modified.is_ok_and(|time| time < limit) {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Deletes every stored response, and returns how many there were. Other files stay.
    pub fn clear(&self) -> io::Result<usize> {
        let files = self.files();
        for path in &files {
            std::fs::remove_file(path)?;
        }
        Ok(files.len())
    }

    /// The files this cache wrote, including temporary ones a stopped run left behind.
    fn files(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| is_ours(path))
            .collect()
    }
}

fn is_ours(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.ends_with(".json.gz") || (name.starts_with('.') && name.ends_with(".tmp"))
        })
}

/// The metadata as one line of JSON, then the body, gzipped together.
fn encode(entry: &Entry) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    serde_json::to_writer(&mut encoder, &entry.meta)?;
    encoder.write_all(b"\n")?;
    encoder.write_all(&entry.body)?;
    encoder.finish()
}

fn decode(bytes: &[u8]) -> io::Result<Entry> {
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

#[cfg(test)]
pub(crate) fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eve_trader_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(body: &str) -> Entry {
        Entry {
            meta: Meta {
                etag: Some("\"abc\"".to_string()),
                modified: Some(1_790_000_000),
                expires: 1_790_000_300,
                pages: Some(7),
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
        assert_eq!(cache.clear().unwrap(), 1);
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
