//! EVE Online's static data: regions, systems, stargates, NPC stations, and what can be hauled.

mod error;
mod file;
// The browser does not download the archive: the page fetches the extracted file (ADR 0027).
#[cfg(not(target_arch = "wasm32"))]
mod sde;
mod security;

pub use error::StaticDataError;
pub use file::ItemKind;
pub use security::{SecurityFilter, displayed_security};

use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroI32;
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
    pub kind: ItemKind,
}

/// An NPC station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Station {
    system: i32,
    /// The owning corporation, if the export names one.
    owner: Option<NonZeroI32>,
}

/// The types an NPC corporation sells (supply, matched to NPC sell orders) and buys (demand,
/// matched to NPC buy orders), each sorted for a binary search (ADR 0029).
#[derive(Debug, Clone, Default)]
struct Trades {
    supply: Vec<i32>,
    demand: Vec<i32>,
}

/// The default is empty: every lookup misses.
#[derive(Debug, Clone, Default)]
pub struct StaticData {
    regions: HashMap<i32, String>,
    systems: HashMap<i32, System>,
    stations: HashMap<i64, Station>,
    /// By corporation, for those that trade.
    trades: HashMap<i32, Trades>,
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
        for (station, system, _) in &file.stations {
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
            stations: file
                .stations
                .into_iter()
                .map(|(id, system, owner)| {
                    let owner = NonZeroI32::new(owner);
                    (id, Station { system, owner })
                })
                .collect(),
            trades: file
                .trades
                .into_iter()
                .map(|(corporation, mut supply, mut demand)| {
                    supply.sort_unstable();
                    demand.sort_unstable();
                    (corporation, Trades { supply, demand })
                })
                .collect(),
            items: file
                .types
                .into_iter()
                .map(|row| {
                    let item = Item {
                        name: row.name,
                        volume: row.volume,
                        kind: row.kind,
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

    /// Every region's ID and name, in no particular order.
    pub fn regions(&self) -> impl Iterator<Item = (i32, &str)> {
        self.regions.iter().map(|(id, name)| (*id, name.as_str()))
    }

    pub fn region_names(&self) -> impl Iterator<Item = &str> {
        self.regions.values().map(String::as_str)
    }

    pub fn station_system(&self, station: i64) -> Option<i32> {
        self.stations.get(&station).map(|station| station.system)
    }

    /// Whether the corporation that owns this NPC station lists the type the way an NPC order of
    /// that side is matched: as demand for a buy order (`buy`), as supply for a sell order. False
    /// for a structure, an unknown station, a station whose owner is not named, an owner that
    /// lists nothing, and a type it lists on the other side or not at all (ADR 0029).
    pub fn trades_as_npc(&self, station: i64, type_id: i32, buy: bool) -> bool {
        let Some(owner) = self
            .stations
            .get(&station)
            .and_then(|station| station.owner)
        else {
            return false;
        };
        self.trades.get(&owner.get()).is_some_and(|trades| {
            let types = if buy { &trades.demand } else { &trades.supply };
            types.binary_search(&type_id).is_ok()
        })
    }

    pub fn item(&self, type_id: i32) -> Option<&Item> {
        self.items.get(&type_id)
    }

    /// What the type is, `Other` for one the static data does not know (ADR 0030).
    pub fn kind(&self, type_id: i32) -> ItemKind {
        self.item(type_id).map_or(ItemKind::Other, |item| item.kind)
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
            stations: self.stations.len(),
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
        assert_eq!(jita.stations, [60003760, 60003762]);
        assert_eq!(data.system_by_name("jITA"), Some(30000142));
        assert_eq!(data.region_by_name("the forge"), Some(10000002));
        assert_eq!(data.station_system(60003760), Some(30000142));
        assert_eq!(data.item(34).unwrap().volume, 0.01);
        assert_eq!(data.item(35), None);
    }

    #[test]
    fn a_station_owner_supplies_or_demands_what_it_trades() {
        let data = StaticData::from_file(sample());
        // The owner of 60003760 sells 3587 and buys 3643; 34 is listed as 0, which is neither.
        assert!(
            data.trades_as_npc(60003760, 3587, false),
            "supply, a sell order"
        );
        assert!(
            !data.trades_as_npc(60003760, 3587, true),
            "supply, a buy order"
        );
        assert!(
            data.trades_as_npc(60003760, 3643, true),
            "demand, a buy order"
        );
        assert!(
            !data.trades_as_npc(60003760, 3643, false),
            "demand, a sell order"
        );
        for buy in [false, true] {
            assert!(!data.trades_as_npc(60003760, 34, buy), "a trade of 0");
            assert!(
                !data.trades_as_npc(60003760, 35, buy),
                "a type it does not trade"
            );
            assert!(
                !data.trades_as_npc(1_000_000_000_001, 3587, buy),
                "a structure"
            );
            assert!(!StaticData::default().trades_as_npc(60003760, 3587, buy));
        }
        // Another station's owner trades the type 3587 as supply only.
        assert!(data.trades_as_npc(60003761, 3587, false));
        assert!(
            !data.trades_as_npc(60003761, 3643, true),
            "its owner's, not another's"
        );
    }

    #[test]
    fn the_types_are_found_wherever_they_stand_in_the_list() {
        let mut file = sample();
        file.trades = vec![(1000035, vec![9, 3, 7, 1], vec![8, 2])];
        let data = StaticData::from_file(file);
        for id in [1, 3, 7, 9] {
            assert!(data.trades_as_npc(60003760, id, false), "{id}");
        }
        for id in [2, 8] {
            assert!(data.trades_as_npc(60003760, id, true), "{id}");
        }
        assert!(!data.trades_as_npc(60003760, 5, false) && !data.trades_as_npc(60003760, 5, true));
    }

    #[test]
    fn a_station_whose_owner_lists_nothing_or_is_not_named_has_no_trade() {
        let mut file = sample();
        file.stations.push((60003763, 30000142, 1000005));
        let data = StaticData::from_file(file);
        // 1000005 is in the export without trades; 60003762 has no `ownerID` in the archive.
        for buy in [false, true] {
            assert!(
                !data.trades_as_npc(60003763, 3587, buy),
                "an owner with no trades"
            );
            assert!(!data.trades_as_npc(60003762, 3587, buy), "no owner named");
        }
    }

    #[test]
    fn the_file_keeps_the_sign_and_not_the_number() {
        let text = serde_json::to_string(&sample()).unwrap();
        assert!(text.contains(r#""trades":[[1000035,[3587],[3643]],[1000004,[3587],[]]]"#));
        assert!(!text.contains("0.25") && !text.contains("0.5379"), "{text}");
    }

    #[test]
    fn a_kept_file_without_kinds_is_refused_so_that_it_is_downloaded_again() {
        // What the last build wrote: the same layout, with no kind on any type, which would read as
        // `Other` for the ships and the rigs. It is refused, so `main` downloads the export again.
        let before = r#"{"version":3,"regions":[],"systems":[],"gates":[],
            "stations":[[60003760,30000142,1000035]],
            "types":[{"id":587,"name":"Rifter","volume":2500.0}],"trades":[]}"#;
        assert!(matches!(
            StaticData::from_text(before),
            Err(StaticDataError::Version {
                found: 3,
                expected: 4
            })
        ));
        let dir = scratch_dir("static_version_3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file::path(&dir), before).unwrap();
        assert!(StaticData::load(&dir).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_kinds_are_written_and_read_back() {
        let types = r#"{"_key":587,"groupID":25,"name":{"en":"Rifter"},"published":true,"volume":1.0}
{"_key":26082,"groupID":77,"name":{"en":"Small Hull Rig"},"published":true,"volume":1.0}
{"_key":34,"groupID":5,"name":{"en":"Tritanium"},"published":true,"volume":0.01}"#;
        let dir = scratch_dir("static_kinds");
        file::write(&dir, &sde::extract(&sde::tests::archive(types)).unwrap()).unwrap();
        let data = StaticData::load(&dir).unwrap();
        assert_eq!(data.item(587).unwrap().kind, ItemKind::Ship);
        assert_eq!(data.item(26082).unwrap().kind, ItemKind::Rig);
        assert_eq!(data.item(34).unwrap().kind, ItemKind::Other);
        assert!(data.item(587).unwrap().kind.is_ship());
        assert!(!data.item(26082).unwrap().kind.is_ship());
        assert!(ItemKind::StrategicCruiser.is_ship() && !ItemKind::Other.is_ship());
        let _ = std::fs::remove_dir_all(dir);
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
        assert_eq!(from_text.stations, loaded.stations);
        assert_eq!(from_text.trades.len(), loaded.trades.len());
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
        // The case `older` and the test below miss: a real kept file of version 2 has stations of
        // two elements, so it fails to parse before the version is read. It is not read either way,
        // which makes the program download the export (`main` does when `load` gives `None`).
        let version_2 = r#"{"version":2,"regions":[],"systems":[],"gates":[],
            "stations":[[60003760,30000142]],"types":[]}"#;
        assert!(StaticData::from_text(version_2).is_err());
        let dir = scratch_dir("static_version_2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file::path(&dir), version_2).unwrap();
        assert!(StaticData::load(&dir).is_none());
        let _ = std::fs::remove_dir_all(dir);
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
