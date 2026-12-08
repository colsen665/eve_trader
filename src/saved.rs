//! The settings the view was last used with, kept between runs.

use crate::options::{Field, Mistake, Options, Settings};
use crate::static_data::StaticData;
use crate::text_store::TextStore;
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

const FILE: &str = "settings.json";

/// The kept settings, and what could not be used of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    pub settings: Settings,
    pub note: Option<String>,
}

/// A field's name in the file: its option without the dashes.
fn key(field: Field) -> &'static str {
    field.option().trim_start_matches('-')
}

/// The settings kept in the file under `config`, as [`load_from`] reads them.
#[cfg(not(target_arch = "wasm32"))]
pub fn load(config: &Path, statics: &StaticData) -> Saved {
    load_from(&crate::text_store::FileStore::new(config), statics)
}

/// The settings kept in `store`. A text that cannot be read gives the defaults, and a setting that
/// cannot be used gives its default, each with a note. A key the text lacks, or has that is not
/// known, is neither: an older or a newer version may have written it. Where nothing is kept, the
/// result is [`Saved::default`], with no note.
pub fn load_from(store: &dyn TextStore, statics: &StaticData) -> Saved {
    let ignored = |reason: String| Saved {
        settings: Settings::default(),
        note: Some(format!("The saved settings are not used: {reason}")),
    };
    let text = match store.get(FILE) {
        Ok(Some(text)) => text,
        Ok(None) => return Saved::default(),
        Err(error) => return ignored(error.to_string()),
    };
    let values: serde_json::Map<String, serde_json::Value> = match serde_json::from_str(&text) {
        Ok(values) => values,
        Err(error) => return ignored(format!("{FILE} is damaged, {error}")),
    };
    let mut settings = Settings::default();
    let mut dropped = Vec::new();
    for field in Field::ALL {
        match (values.get(key(field)), field.is_flag()) {
            (None | Some(serde_json::Value::Null), _) => {}
            (Some(serde_json::Value::String(text)), false) => settings.set(field, Some(text)),
            (Some(serde_json::Value::Bool(on)), true) => settings.set_flag(field, *on),
            _ => dropped.push(format!("{} has the wrong type", key(field))),
        }
    }
    if let Err(mistakes) = Options::parse(&settings, statics, false) {
        for mistake in &mistakes {
            settings.set(mistake.field, None);
        }
        dropped.extend(mistakes.iter().map(Mistake::with_option));
    }
    let note =
        (!dropped.is_empty()).then(|| format!("Saved settings left out: {}", dropped.join(". ")));
    Saved { settings, note }
}

/// Keeps `settings` in the file under `config`, as [`save_to`] does. They are written to a
/// temporary file and renamed, so a stopped run never leaves half of one.
#[cfg(not(target_arch = "wasm32"))]
pub fn save(config: &Path, settings: &Settings) -> io::Result<()> {
    save_to(&crate::text_store::FileStore::new(config), settings)
}

/// Keeps `settings` in `store`, or says why it could not.
pub fn save_to(store: &dyn TextStore, settings: &Settings) -> io::Result<()> {
    let values: serde_json::Map<String, serde_json::Value> = Field::ALL
        .into_iter()
        .filter_map(|field| {
            let text = settings.get(field)?;
            let value = match field.is_flag() {
                true => true.into(),
                false => text.into(),
            };
            Some((key(field).to_string(), value))
        })
        .collect();
    store.set(FILE, &serde_json::to_string_pretty(&values)?)
}

// Native only: files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::esi::cache::scratch_dir;
    use crate::graph::tests::world;
    use crate::market::query::Place;
    use crate::text_store::MemoryTextStore;
    use std::path::PathBuf;

    fn path(config: &Path) -> PathBuf {
        config.join(FILE)
    }

    fn statics() -> StaticData {
        world(&[(1, 0.9, 1)], &[])
    }

    fn write(dir: &Path, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(path(dir), text).unwrap();
    }

    #[test]
    fn what_is_saved_reads_back() {
        let dir = scratch_dir("saved_round_trip");
        let values = [
            (Field::From, "S1"),
            (Field::To, "R1"),
            (Field::FromSecurity, "0.5..0.7"),
            (Field::ToSecurity, "any"),
            (Field::RouteSecurity, "0.4"),
            (Field::Cargo, "60k"),
            (Field::Budget, "2B"),
            (Field::Collateral, "3B"),
            (Field::MinProfit, "0"),
            (Field::MinRoi, "5%"),
            (Field::Sort, "roi"),
            (Field::Accounting, "5"),
            (Field::MinVolume, "100"),
            (Field::MaxSpread, "20"),
            (Field::MinImbalance, "-50"),
            (Field::MaxJumps, "9"),
            (Field::Depth, "30"),
            (Field::SkipBids, "1"),
            (Field::MinBids, "2"),
        ];
        let mut settings = Settings::default();
        for (field, text) in values {
            settings.set(field, Some(text));
        }
        settings.set_flag(Field::Structures, true);
        settings.set_flag(Field::HideFlagged, true);
        settings.set_flag(Field::IncludeNpcOrders, true);
        let missing = load(&dir, &statics());
        assert_eq!(missing, Saved::default(), "no file is not worth a note");
        save(&dir, &settings).unwrap();
        let read = load(&dir, &statics());
        assert_eq!((read.settings, read.note), (settings.clone(), None));
        // Saved again, a field that is no longer set is not kept.
        settings.set(Field::Budget, None);
        settings.set_flag(Field::Structures, false);
        save(&dir, &settings).unwrap();
        assert_eq!(load(&dir, &statics()).settings, settings);
        let files = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(files, 1, "no temporary file is left");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_file_gives_the_defaults_and_a_note() {
        let dir = scratch_dir("saved_damaged");
        for text in ["", "{", "[]", "4", "\"from\"", "{\"from\": \"S1\""] {
            write(&dir, text);
            let saved = load(&dir, &statics());
            assert_eq!(saved.settings, Settings::default(), "{text}");
            assert!(saved.note.unwrap().contains("not used"), "{text}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_setting_that_cannot_be_used_is_left_out_and_named() {
        let dir = scratch_dir("saved_unusable");
        write(
            &dir,
            r#"{"from": "Nowhere", "to": "S1", "cargo": 5, "structures": "yes", "depth": null}"#,
        );
        let saved = load(&dir, &statics());
        let mut expected = Settings::default();
        expected.set(Field::To, Some("S1"));
        assert_eq!(saved.settings, expected);
        let note = saved.note.unwrap();
        for part in ["Nowhere", "cargo", "structures"] {
            assert!(note.contains(part), "{part} in {note}");
        }
        assert!(!note.contains("depth"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_flag_that_is_off_is_off() {
        let dir = scratch_dir("saved_off");
        write(&dir, r#"{"structures": false, "hide-flagged": true}"#);
        let saved = load(&dir, &statics());
        assert!(!saved.settings.has(Field::Structures));
        assert!(saved.settings.has(Field::HideFlagged));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn npc_buy_orders_are_left_out_where_the_file_does_not_say() {
        let dir = scratch_dir("saved_npc");
        // A file from before the setting, a setting that is on, and one that is off.
        write(&dir, r#"{"structures": true, "to": "S1"}"#);
        let saved = load(&dir, &statics());
        assert!(!saved.settings.has(Field::IncludeNpcOrders));
        assert_eq!(saved.note, None);
        write(&dir, r#"{"include-npc-orders": true}"#);
        assert!(load(&dir, &statics()).settings.has(Field::IncludeNpcOrders));
        write(&dir, r#"{"include-npc-orders": false}"#);
        assert!(!load(&dir, &statics()).settings.has(Field::IncludeNpcOrders));
        write(&dir, r#"{"include-npc-orders": "yes"}"#);
        let saved = load(&dir, &statics());
        assert!(!saved.settings.has(Field::IncludeNpcOrders));
        assert!(saved.note.unwrap().contains("include-npc-orders"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_of_another_version_is_read_for_what_it_has() {
        let dir = scratch_dir("saved_version");
        write(&dir, r#"{"to": "S1", "ehp": "100k"}"#);
        let saved = load(&dir, &statics());
        assert_eq!(saved.settings.get(Field::To), Some("S1"));
        assert_eq!(saved.note, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_that_cannot_be_written_is_an_error() {
        let dir = scratch_dir("saved_unwritable");
        std::fs::create_dir_all(path(&dir)).unwrap();
        let mut settings = Settings::default();
        settings.set(Field::From, Some("S1"));
        assert!(
            save(&dir, &settings).is_err(),
            "a directory is in its place"
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert!(load(&dir, &statics()).note.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Every field set, so a field the file leaves out shows.
    fn full() -> Settings {
        let mut settings = Settings::default();
        for field in Field::ALL {
            match field.is_flag() {
                true => settings.set_flag(field, true),
                false => settings.set(field, Some("S1")),
            }
        }
        settings
    }

    #[test]
    fn settings_in_a_text_store_read_back_under_the_file_name() {
        let store = MemoryTextStore::default();
        assert_eq!(load_from(&store, &statics()), Saved::default());
        let mut settings = Settings::default();
        settings.set(Field::From, Some("S1"));
        settings.set(Field::Cargo, Some("60k"));
        settings.set_flag(Field::HideFlagged, true);
        settings.set_flag(Field::IncludeNpcOrders, true);
        save_to(&store, &settings).unwrap();
        let text = store.get("settings.json").unwrap().unwrap();
        assert!(text.contains("\"hide-flagged\": true"), "{text}");
        assert!(text.contains("\"include-npc-orders\": true"), "{text}");
        let read = load_from(&store, &statics());
        assert_eq!((read.settings, read.note), (settings.clone(), None));
        settings.set(Field::Cargo, None);
        save_to(&store, &settings).unwrap();
        assert_eq!(load_from(&store, &statics()).settings, settings);
    }

    #[test]
    fn a_damaged_text_in_a_store_gives_the_defaults_and_a_note() {
        let store = MemoryTextStore::default();
        for text in ["", "{", "[]", "4", "{\"from\": \"S1\""] {
            store.set("settings.json", text).unwrap();
            let saved = load_from(&store, &statics());
            assert_eq!(saved.settings, Settings::default(), "{text}");
            assert!(saved.note.unwrap().contains("not used"), "{text}");
        }
        store
            .set("settings.json", r#"{"from": "Nowhere", "to": "S1"}"#)
            .unwrap();
        let saved = load_from(&store, &statics());
        assert_eq!(saved.settings.get(Field::To), Some("S1"));
        assert!(saved.note.unwrap().contains("Nowhere"));
    }

    #[test]
    fn lists_of_places_read_back_and_a_wrong_one_is_left_out_and_named() {
        let store = MemoryTextStore::default();
        let mut settings = Settings::default();
        settings.set(Field::From, Some("S1, R1"));
        settings.set(Field::To, Some("R1,S1"));
        save_to(&store, &settings).unwrap();
        let read = load_from(&store, &statics());
        assert_eq!(
            (&read.settings, read.note),
            (&settings, None),
            "the text is kept"
        );
        let query = Options::parse(&read.settings, &statics(), false)
            .unwrap()
            .query;
        let both = [Place::Region(1), Place::System(1)];
        assert_eq!(
            (query.from.places(), query.to.places()),
            (&both[..], &both[..])
        );
        store
            .set(
                "settings.json",
                r#"{"from": "S1,,R1", "to": "S1, Nowhere"}"#,
            )
            .unwrap();
        let saved = load_from(&store, &statics());
        assert_eq!(saved.settings, Settings::default());
        let note = saved.note.unwrap();
        for part in [
            "--from: 'S1,,R1' has an empty place",
            "--to: there is no region or system 'Nowhere'",
        ] {
            assert!(note.contains(part), "{part} in {note}");
        }
    }

    #[test]
    fn a_store_that_refuses_the_write_is_an_error_and_keeps_what_it_had() {
        let mut settings = Settings::default();
        settings.set(Field::From, Some("S1"));
        let store = MemoryTextStore::with_quota(60);
        save_to(&store, &settings).unwrap();
        let error = save_to(&store, &full()).unwrap_err();
        assert!(error.to_string().contains("full"), "{error}");
        assert_eq!(load_from(&store, &statics()).settings, settings);
    }
}
