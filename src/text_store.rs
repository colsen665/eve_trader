//! Where the program keeps its small saved texts: the settings, the items of interest, the station
//! names (ADR 0021), and the favorites (ADR 0031).
//!
//! Each is a JSON text under a name. Natively the name is a file in a directory ([`FileStore`]); in
//! the browser it is a key in `localStorage` ([`LocalStorage`], ADR 0027). [`TextStore`] is the
//! part of either that they need, so reading and writing them is written once over it, and tested
//! against [`MemoryTextStore`] without a browser. The names are the same on both: `settings.json`,
//! `interest.json`, `station_names.json`, and `favorites.json`. The presets (ADR 0033), in
//! `presets.json`, are kept natively only; the page has none.

use std::collections::HashMap;
use std::fmt::Debug;
use std::io;
use std::sync::{Arc, Mutex};

/// A place that keeps a text under a name.
pub trait TextStore: Debug + Send + Sync {
    /// The text under `name`, or `None` when nothing is kept there.
    fn get(&self, name: &str) -> io::Result<Option<String>>;

    /// Replaces the text under `name`, or says why it could not. A write that fails leaves the
    /// text that was there.
    fn set(&self, name: &str, text: &str) -> io::Result<()>;
}

/// The JSON object kept under `name`, for a file that is read key by key. `Ok(None)` where nothing
/// is kept. `Err` has the reason a kept text cannot be used, for the caller to put in its own note:
/// the store's error, or that the text is damaged.
pub fn read_object(
    store: &dyn TextStore,
    name: &str,
) -> Result<Option<serde_json::Map<String, serde_json::Value>>, String> {
    let Some(text) = store.get(name).map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    match serde_json::from_str(&text) {
        Ok(values) => Ok(Some(values)),
        Err(error) => Err(format!("{name} is damaged, {error}")),
    }
}

/// The entries of the list under `key` in the object kept under `name`, for a file that is a list
/// of entries. No entries where nothing is kept, or `key` is missing or null. `Err` has the reason
/// the kept text cannot be used, for [`not_used`]: that of [`read_object`], or that `key` is not a
/// list.
pub fn read_list(
    store: &dyn TextStore,
    name: &str,
    key: &str,
) -> Result<Vec<serde_json::Value>, String> {
    let Some(mut values) = read_object(store, name)? else {
        return Ok(Vec::new());
    };
    match values.remove(key) {
        None | Some(serde_json::Value::Null) => Ok(Vec::new()),
        Some(serde_json::Value::Array(entries)) => Ok(entries),
        Some(_) => Err(format!("{name} is damaged, {key} is not a list")),
    }
}

/// What to say of saved `what`, such as "favorites", that cannot be used, for `reason`.
pub fn not_used(what: &str, reason: &str) -> String {
    format!("The saved {what} are not used: {reason}")
}

/// What to say of saved `what` of which part was left out: each of `counts` that is not zero, as
/// its number and its words, and then `others`. `None` where nothing was left out.
pub fn left_out(what: &str, counts: &[(usize, &str)], others: Vec<String>) -> Option<String> {
    let counted = counts
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, words)| format!("{count} {words}"));
    let parts: Vec<String> = counted.chain(others).collect();
    (!parts.is_empty()).then(|| format!("Saved {what} left out: {}", parts.join(", ")))
}

/// A store that can be given to the engine and the session.
pub type SharedTextStore = Arc<dyn TextStore>;

/// A [`TextStore`] in memory. It stands in for `localStorage` in tests, and keeps the texts for the
/// visit when the browser's storage cannot be used.
#[derive(Debug, Default)]
pub struct MemoryTextStore {
    texts: Mutex<HashMap<String, String>>,
    /// The most bytes one text may have. A longer one is refused, as a full `localStorage` does.
    quota: Option<usize>,
}

impl MemoryTextStore {
    /// A store that refuses a text of more than `quota` bytes.
    pub fn with_quota(quota: usize) -> Self {
        Self {
            quota: Some(quota),
            ..Self::default()
        }
    }
}

impl TextStore for MemoryTextStore {
    fn get(&self, name: &str) -> io::Result<Option<String>> {
        Ok(self.texts.lock().unwrap().get(name).cloned())
    }

    fn set(&self, name: &str, text: &str) -> io::Result<()> {
        if self.quota.is_some_and(|quota| text.len() > quota) {
            return Err(io::Error::other("the storage is full"));
        }
        self.texts
            .lock()
            .unwrap()
            .insert(name.to_string(), text.to_string());
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use files::FileStore;

#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::TextStore;
    use std::io;
    use std::path::PathBuf;

    /// The texts as files in a directory, which is made when the first is written. A text is
    /// written to a temporary file and renamed, so a stopped run never leaves half of one.
    #[derive(Debug, Clone)]
    pub struct FileStore {
        dir: PathBuf,
    }

    impl FileStore {
        pub fn new(dir: impl Into<PathBuf>) -> Self {
            Self { dir: dir.into() }
        }
    }

    impl TextStore for FileStore {
        fn get(&self, name: &str) -> io::Result<Option<String>> {
            match std::fs::read_to_string(self.dir.join(name)) {
                Ok(text) => Ok(Some(text)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            }
        }

        fn set(&self, name: &str, text: &str) -> io::Result<()> {
            let path = self.dir.join(name);
            std::fs::create_dir_all(&self.dir)?;
            let temp = path.with_extension(format!("{}.tmp", crate::rt::process_id()));
            std::fs::write(&temp, text)?;
            std::fs::rename(&temp, &path).inspect_err(|_| {
                let _ = std::fs::remove_file(&temp);
            })
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use browser::LocalStorage;

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::TextStore;
    use std::io;
    use wasm_bindgen::JsValue;
    use web_sys::Storage;

    /// The page's `localStorage`: one value per name, kept between visits for the page's origin.
    /// It holds no handle, so it is looked up for each call.
    #[derive(Debug, Clone, Copy)]
    pub struct LocalStorage;

    impl LocalStorage {
        /// The storage, or why the page has none: [`io::ErrorKind::Unsupported`] where the
        /// browser offers none, [`io::ErrorKind::Other`] where it refuses access, as it does when
        /// the page's cookies and site data are blocked. The page can fall back to a
        /// [`MemoryTextStore`](super::MemoryTextStore).
        pub fn open() -> io::Result<Self> {
            storage().map(|_| Self)
        }
    }

    fn storage() -> io::Result<Storage> {
        let window = web_sys::window()
            .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "there is no window"))?;
        match window.local_storage() {
            Ok(Some(storage)) => Ok(storage),
            Ok(None) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the browser has no localStorage",
            )),
            Err(value) => Err(js_error("open localStorage", &value)),
        }
    }

    /// The browser's message for a thrown value, such as a `QuotaExceededError`.
    fn js_error(doing: &str, value: &JsValue) -> io::Error {
        let message = js_sys::Reflect::get(value, &"message".into())
            .ok()
            .and_then(|message| message.as_string())
            .or_else(|| value.as_string())
            .unwrap_or_else(|| format!("{value:?}"));
        io::Error::other(format!("could not {doing}: {message}"))
    }

    impl TextStore for LocalStorage {
        fn get(&self, name: &str) -> io::Result<Option<String>> {
            storage()?
                .get_item(name)
                .map_err(|value| js_error("read localStorage", &value))
        }

        fn set(&self, name: &str, text: &str) -> io::Result<()> {
            storage()?
                .set_item(name, text)
                .map_err(|value| js_error("write localStorage", &value))
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::esi::cache::scratch_dir;

    #[test]
    fn a_memory_store_gives_back_what_was_set_by_name() {
        let store = MemoryTextStore::default();
        assert_eq!(store.get("a.json").unwrap(), None);
        store.set("a.json", "1").unwrap();
        store.set("b.json", "2").unwrap();
        store.set("a.json", "3").unwrap();
        assert_eq!(store.get("a.json").unwrap().as_deref(), Some("3"));
        assert_eq!(store.get("b.json").unwrap().as_deref(), Some("2"));
    }

    #[test]
    fn a_text_over_the_quota_is_refused_and_the_old_one_stays() {
        let store = MemoryTextStore::with_quota(4);
        store.set("a.json", "1234").unwrap();
        let error = store.set("a.json", "12345").unwrap_err();
        assert!(error.to_string().contains("full"), "{error}");
        assert_eq!(store.get("a.json").unwrap().as_deref(), Some("1234"));
    }

    #[test]
    fn files_are_written_whole_and_a_missing_one_is_none() {
        let dir = scratch_dir("text_store_files");
        let store = FileStore::new(dir.join("nested"));
        assert_eq!(store.get("a.json").unwrap(), None);
        store.set("a.json", "{}").unwrap();
        assert_eq!(store.get("a.json").unwrap().as_deref(), Some("{}"));
        let files = std::fs::read_dir(dir.join("nested")).unwrap().count();
        assert_eq!(files, 1, "no temporary file is left");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_list_in_an_object_is_read_and_what_is_wrong_with_it_is_said() {
        let store = MemoryTextStore::default();
        let list = |store: &MemoryTextStore| read_list(store, "a.json", "items");
        assert_eq!(list(&store), Ok(Vec::new()), "nothing kept");
        for (text, entries) in [
            (r#"{"items": [1, "b"]}"#, 2),
            (r#"{"items": []}"#, 0),
            (r#"{"items": null}"#, 0),
            (r#"{"other": 1}"#, 0),
        ] {
            store.set("a.json", text).unwrap();
            assert_eq!(list(&store).unwrap().len(), entries, "{text}");
        }
        for text in ["", "[]", r#"{"items": 3}"#, r#"{"items": {}}"#] {
            store.set("a.json", text).unwrap();
            let reason = list(&store).unwrap_err();
            assert!(reason.contains("a.json is damaged"), "{text}: {reason}");
        }
        assert_eq!(
            not_used("things", "it is damaged"),
            "The saved things are not used: it is damaged"
        );
    }

    #[test]
    fn what_is_left_out_is_counted_and_listed_and_nothing_is_not_said() {
        assert_eq!(left_out("things", &[(0, "a"), (0, "b")], Vec::new()), None);
        let others = vec!["x is wrong".to_string()];
        let said = left_out(
            "things",
            &[(2, "could not be read"), (0, "repeated")],
            others,
        );
        assert_eq!(
            said.as_deref(),
            Some("Saved things left out: 2 could not be read, x is wrong")
        );
    }
}
