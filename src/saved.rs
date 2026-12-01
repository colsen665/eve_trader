//! The settings the view was last used with, kept between runs.

use crate::options::{Field, Mistake, Options, Settings};
use crate::static_data::StaticData;
use std::io;
use std::path::{Path, PathBuf};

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

fn path(config: &Path) -> PathBuf {
    config.join(FILE)
}

/// The settings kept under `config`. A file that cannot be read gives the defaults, and a setting
/// that cannot be used gives its default, each with a note. A key the file lacks, or has that is
/// not known, is neither: an older or a newer version may have written it.
pub fn load(config: &Path, statics: &StaticData) -> Saved {
    let path = path(config);
    let ignored = |reason: String| Saved {
        settings: Settings::default(),
        note: Some(format!("The saved settings are not used: {reason}")),
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Saved::default(),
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

/// Keeps `settings` under `config`. They are written to a temporary file and renamed, so a stopped
/// run never leaves half of one.
pub fn save(config: &Path, settings: &Settings) -> io::Result<()> {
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
    let path = path(config);
    std::fs::create_dir_all(config)?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, serde_json::to_string_pretty(&values)?)?;
    std::fs::rename(&temp, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::cache::scratch_dir;
    use crate::graph::tests::world;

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
}
