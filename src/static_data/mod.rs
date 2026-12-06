//! EVE Online's static data: regions, systems, stargates, NPC stations, and what can be hauled.

mod error;
mod file;
// The browser does not download the archive: the page fetches the extracted file (ADR 0027).
#[cfg(not(target_arch = "wasm32"))]
mod sde;
mod security;

pub use error::StaticDataError;
pub use security::{SecurityFilter, displayed_security};

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct System {
    pub id: i32,
    pub name: String,
    /// Displayed security in tenths, which is what filters and routes compare.
    pub security: i32,
    pub region: i32,
    /// The systems one stargate away, in id order.
    pub neighbours: Vec<i32>,
    /// The NPC stations here, in id order.
    pub stations: Vec<i64>,
}

/// Something that can be bought on the market and hauled.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    /// Packaged, in m³.
    pub volume: f64,
}

/// The default is empty: every lookup misses.
#[derive(Debug, Clone, Default)]
pub struct StaticData {
    regions: HashMap<i32, String>,
    systems: HashMap<i32, System>,
    station_systems: HashMap<i64, i32>,
    items: HashMap<i32, Item>,
}

impl StaticData {
    /// The static data kept under `data`, or `None` when it has to be downloaded.
    pub fn load(data: &Path) -> Option<Self> {
        file::read(data).map(Self::from_file)
    }

    /// Static data from the text of the kept file, as `load` reads it. A damaged text and one from
    /// a build with another layout are refused.
    pub fn from_text(text: &str) -> Result<Self, StaticDataError> {
        file::parse(text).map(Self::from_file)
    }

    /// Downloads the export, about 100 MB, and keeps what is used of it under `data`.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn download(data: &Path) -> Result<Self, StaticDataError> {
        let file = sde::download().await?;
        file::write(data, &file)?;
        Ok(Self::from_file(file))
    }

    /// Downloads the export, about 100 MB, and writes what is used of it under `dir` as the plain
    /// JSON text that `from_text` reads, without building the static data. Returns the path of the
    /// file.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn extract_to(dir: &Path) -> Result<std::path::PathBuf, StaticDataError> {
        let file = sde::download().await?;
        file::write(dir, &file)?;
        Ok(file::path(dir))
    }

    /// Static data in the layout of the kept file, for tests.
    #[cfg(test)]
    pub(crate) fn from_json(json: &serde_json::Value) -> Self {
        Self::from_file(serde_json::from_value(json.clone()).expect("the kept file's layout"))
    }

    fn from_file(file: file::DataFile) -> Self {
        let mut neighbours: HashMap<i32, BTreeSet<i32>> = HashMap::new();
        for (from, to) in file.gates {
            neighbours.entry(from).or_default().insert(to);
        }
        let mut stations: HashMap<i32, BTreeSet<i64>> = HashMap::new();
        for (station, system) in &file.stations {
            stations.entry(*system).or_default().insert(*station);
        }
        let systems = file
            .systems
            .into_iter()
            .map(|(id, name, true_sec, region)| {
                let system = System {
                    id,
                    name,
                    security: displayed_security(true_sec),
                    region,
                    neighbours: neighbours
                        .remove(&id)
                        .unwrap_or_default()
                        .into_iter()
                        .collect(),
                    stations: stations
                        .remove(&id)
                        .unwrap_or_default()
                        .into_iter()
                        .collect(),
                };
                (id, system)
            })
            .collect();
        Self {
            regions: file.regions.into_iter().collect(),
            systems,
            station_systems: file.stations.into_iter().collect(),
            items: file
                .types
                .into_iter()
                .map(|row| {
                    let item = Item {
                        name: row.name,
                        volume: row.volume,
                    };
                    (row.id, item)
                })
                .collect(),
        }
    }

    pub fn region_name(&self, id: i32) -> Option<&str> {
        self.regions.get(&id).map(String::as_str)
    }

    pub fn system(&self, id: i32) -> Option<&System> {
        self.systems.get(&id)
    }

    /// Every system, in no particular order.
    pub fn systems(&self) -> impl Iterator<Item = &System> {
        self.systems.values()
    }

    /// The region with this name, ignoring case.
    pub fn region_by_name(&self, name: &str) -> Option<i32> {
        self.regions
            .iter()
            .filter(|(_, region)| region.eq_ignore_ascii_case(name))
            .map(|(id, _)| *id)
            .min()
    }

    /// The system with this name, ignoring case.
    pub fn system_by_name(&self, name: &str) -> Option<i32> {
        self.systems
            .values()
            .filter(|system| system.name.eq_ignore_ascii_case(name))
            .map(|system| system.id)
            .min()
    }

    pub fn region_names(&self) -> impl Iterator<Item = &str> {
        self.regions.values().map(String::as_str)
    }

    pub fn station_system(&self, station: i64) -> Option<i32> {
        self.station_systems.get(&station).copied()
    }

    pub fn item(&self, type_id: i32) -> Option<&Item> {
        self.items.get(&type_id)
    }

    pub fn counts(&self) -> Counts {
        Counts {
            regions: self.regions.len(),
            systems: self.systems.len(),
            gates: self
                .systems
                .values()
                .map(|system| system.neighbours.len())
                .sum(),
            stations: self.station_systems.len(),
            items: self.items.len(),
        }
    }
}

/// How much of each kind the static data holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub regions: usize,
    pub systems: usize,
    /// Both directions counted.
    pub gates: usize,
    pub stations: usize,
    pub items: usize,
}

// Native only: files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::esi::cache::scratch_dir;

    const TRITANIUM: &str = r#"{"_key":34,"marketGroupID":1857,"name":{"en":"Tritanium"},"published":true,"volume":0.01}"#;

    fn sample() -> file::DataFile {
        sde::extract(&sde::tests::archive(TRITANIUM)).unwrap()
    }

    #[test]
    fn lookups_answer_from_the_export() {
        let data = StaticData::from_file(sample());
        let jita = data.system(30000142).unwrap();
        assert_eq!(jita.security, 9, "0.9459 is displayed as 0.9");
        assert_eq!(jita.neighbours, [30000144]);
        assert_eq!(jita.stations, [60003760]);
        assert_eq!(data.system_by_name("jITA"), Some(30000142));
        assert_eq!(data.region_by_name("the forge"), Some(10000002));
        assert_eq!(data.station_system(60003760), Some(30000142));
        assert_eq!(data.item(34).unwrap().volume, 0.01);
        assert_eq!(data.item(35), None);
    }

    #[test]
    fn what_is_written_reads_back() {
        let dir = scratch_dir("static_round_trip");
        file::write(&dir, &sample()).unwrap();
        assert_eq!(file::read(&dir), Some(sample()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_text_gives_the_static_data_that_load_gives() {
        let dir = scratch_dir("static_from_text");
        file::write(&dir, &sample()).unwrap();
        let text = std::fs::read_to_string(file::path(&dir)).unwrap();
        let loaded = StaticData::load(&dir).unwrap();
        let from_text = StaticData::from_text(&text).unwrap();
        assert_eq!(from_text.regions, loaded.regions);
        assert_eq!(from_text.systems, loaded.systems);
        assert_eq!(from_text.station_systems, loaded.station_systems);
        assert_eq!(from_text.items, loaded.items);
        assert!(!from_text.items.is_empty() && !from_text.systems.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_text_and_another_version_are_refused() {
        assert!(matches!(
            StaticData::from_text("{"),
            Err(StaticDataError::Text(_))
        ));
        assert!(matches!(
            StaticData::from_text(""),
            Err(StaticDataError::Text(_))
        ));
        let older = file::DataFile {
            version: file::VERSION - 1,
            ..sample()
        };
        let text = serde_json::to_string(&older).unwrap();
        let error = StaticData::from_text(&text).unwrap_err();
        assert!(
            matches!(error, StaticDataError::Version { found, expected }
                if found == file::VERSION - 1 && expected == file::VERSION),
            "{error}"
        );
    }

    #[test]
    fn what_is_extracted_to_a_directory_loads_through_the_text() {
        let dir = scratch_dir("static_extract");
        let extracted = sde::extract(&sde::tests::archive(TRITANIUM)).unwrap();
        file::write(&dir, &extracted).unwrap();
        let path = file::path(&dir);
        assert_eq!(path.file_name().unwrap(), "static_data.json");
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, serde_json::to_string(&extracted).unwrap());
        let data = StaticData::from_text(&text).unwrap();
        assert_eq!(data.system_by_name("Jita"), Some(30000142));
        assert_eq!(data.item(34).unwrap().volume, 0.01);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_damaged_or_older_file_has_to_be_downloaded() {
        let dir = scratch_dir("static_older");
        assert!(StaticData::load(&dir).is_none(), "missing");
        let older = file::DataFile {
            version: 0,
            ..sample()
        };
        file::write(&dir, &older).unwrap();
        assert!(StaticData::load(&dir).is_none(), "older");
        std::fs::write(file::path(&dir), "{").unwrap();
        assert!(StaticData::load(&dir).is_none(), "damaged");
        let _ = std::fs::remove_dir_all(dir);
    }
}
