//! Station names. The static data export has none, so they come from ESI, and since an NPC station
//! keeps its name they are kept permanently.

use crate::deals::Spot;
use crate::esi::{EsiClient, EsiError};
use crate::static_data::StaticData;
use crate::text_store::SharedTextStore;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

const FILE: &str = "station_names.json";
const NAMES_PATH: &str = "universe/names/";

/// Fetches the names of the stations not known yet. The names are locked only to be read and added
/// to, so they can be used while ESI is asked.
pub async fn fetch(
    names: &Mutex<StationNames>,
    client: &EsiClient,
    statics: &StaticData,
    stations: impl IntoIterator<Item = i64>,
) -> Result<(), EsiError> {
    let missing = names.lock().unwrap().missing(statics, stations);
    let missing: Vec<i64> = missing.into_iter().collect();
    for batch in missing.chunks(BATCH) {
        let named: Vec<Named> = client.post(NAMES_PATH, &batch).await?;
        let mut names = names.lock().unwrap();
        names
            .names
            .extend(named.into_iter().map(|named| (named.id, named.name)));
        names.save();
    }
    Ok(())
}

/// The most IDs ESI takes in one request.
const BATCH: usize = 1000;

#[derive(Deserialize)]
struct Named {
    id: i64,
    name: String,
}

#[derive(Debug, Default)]
pub struct StationNames {
    store: Option<SharedTextStore>,
    names: BTreeMap<i64, String>,
}

impl StationNames {
    /// The names kept in the file under `data`, as [`load_from`](Self::load_from) reads them.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(data: &std::path::Path) -> Self {
        Self::load_from(std::sync::Arc::new(crate::text_store::FileStore::new(data)))
    }

    /// The names kept in `store`. A missing or damaged text is empty, and is fetched again.
    pub fn load_from(store: SharedTextStore) -> Self {
        let names = store
            .get(FILE)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            store: Some(store),
            names,
        }
    }

    /// The stations whose names are not known. Places that are not NPC stations are skipped: ESI
    /// refuses the whole batch when it does not know one of its IDs.
    pub fn missing(
        &self,
        statics: &StaticData,
        stations: impl IntoIterator<Item = i64>,
    ) -> BTreeSet<i64> {
        stations
            .into_iter()
            .filter(|id| !self.names.contains_key(id) && statics.station_system(*id).is_some())
            .collect()
    }

    /// A failure is ignored: the names are in memory, and the next run fetches them again.
    fn save(&self) {
        let Some(store) = &self.store else { return };
        let Ok(text) = serde_json::to_string(&self.names) else {
            return;
        };
        let _ = store.set(FILE, &text);
    }

    /// Whether the name of a place is known. That of a structure never is.
    pub fn knows(&self, location: i64) -> bool {
        self.names.contains_key(&location)
    }

    /// The name of a place, or its system and ID when the name is not known. Structures have no
    /// name without a login.
    pub fn label(&self, location: i64, system_id: i32, statics: &StaticData) -> String {
        if let Some(name) = self.names.get(&location) {
            return name.clone();
        }
        let system = statics.system(system_id).map_or_else(
            || format!("system {system_id}"),
            |system| system.name.clone(),
        );
        placeholder(location, &system)
    }

    /// The name of a place, or `None` where it is not known and [`label`](Self::label) would give
    /// its system and ID.
    pub fn known_label(&self, place: Spot, statics: &StaticData) -> Option<String> {
        self.knows(place.location)
            .then(|| self.label(place.location, place.system, statics))
    }
}

/// What a place is called where its name is not known: its system and ID.
pub fn placeholder(location: i64, system: &str) -> String {
    let kind = if location >= crate::esi::markets::FIRST_STRUCTURE_ID {
        "structure"
    } else {
        "station"
    };
    format!("{system} ({kind} {location})")
}

// Native only: tokio's runtime, the local test server, and files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::esi::EsiConfig;
    use crate::esi::cache::scratch_dir;
    use crate::esi::test_server::{Reply, Server};
    use std::path::Path;
    use std::sync::Arc;

    /// Jita with one station, read the way the program reads it.
    fn statics(dir: &Path) -> StaticData {
        std::fs::create_dir_all(dir).unwrap();
        let text = r#"{"version":4,"regions":[[10000002,"The Forge"]],
            "systems":[[30000142,"Jita",0.95,10000002]],"gates":[],
            "stations":[[60003760,30000142,1000035]],"types":[]}"#;
        std::fs::write(dir.join("static_data.json"), text).unwrap();
        StaticData::load(dir).unwrap()
    }

    fn client(base: &str) -> EsiClient {
        EsiClient::new(EsiConfig {
            base_url: base.to_string(),
            ..EsiConfig::default()
        })
    }

    #[tokio::test]
    async fn names_are_fetched_once_and_kept() {
        let dir = scratch_dir("names_kept");
        let statics = statics(&dir);
        let server = Server::start(|request| {
            assert_eq!(request.body, "[60003760]", "structures are not asked about");
            Reply::new(
                200,
                r#"[{"category":"station","id":60003760,"name":"Jita IV - Moon 4"}]"#,
            )
        })
        .await;
        let client = client(&server.base);
        let asked = [60003760, 1_035_466_617_946, 60003760];
        let names = Mutex::new(StationNames::load(&dir));
        fetch(&names, &client, &statics, asked).await.unwrap();
        // A later run.
        let names = Mutex::new(StationNames::load(&dir));
        fetch(&names, &client, &statics, asked).await.unwrap();
        assert_eq!(server.requests().len(), 1);
        assert_eq!(
            names.lock().unwrap().label(60003760, 30000142, &statics),
            "Jita IV - Moon 4"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_failed_fetch_falls_back_to_the_system() {
        let dir = scratch_dir("names_failed");
        let statics = statics(&dir);
        let server = Server::start(|_| Reply::new(400, "no")).await;
        let names = Mutex::new(StationNames::load(&dir));
        let client = client(&server.base);
        let fetched = fetch(&names, &client, &statics, [60003760]).await;
        assert!(fetched.is_err());
        let names = names.lock().unwrap();
        assert_eq!(
            names.label(60003760, 30000142, &statics),
            "Jita (station 60003760)"
        );
        assert_eq!(
            names.label(1_035_466_617_946, 30000142, &statics),
            "Jita (structure 1035466617946)"
        );
        assert_eq!(names.label(1, 5, &statics), "system 5 (station 1)");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn names_in_a_text_store_read_back_under_the_file_name() {
        use crate::text_store::{MemoryTextStore, TextStore};
        let store = Arc::new(MemoryTextStore::default());
        let mut names = StationNames::load_from(store.clone());
        assert!(!names.knows(60003760));
        names.names.insert(60003760, "Jita IV - Moon 4".to_string());
        names.save();
        let text = store.get("station_names.json").unwrap().unwrap();
        assert_eq!(text, r#"{"60003760":"Jita IV - Moon 4"}"#);
        assert!(StationNames::load_from(store.clone()).knows(60003760));
        // A damaged text is empty, and is fetched again.
        for text in ["", "{", "[]", r#"{"a": "b"}"#] {
            store.set("station_names.json", text).unwrap();
            assert!(
                !StationNames::load_from(store.clone()).knows(60003760),
                "{text}"
            );
        }
    }

    #[test]
    fn a_full_store_costs_the_names_a_save_and_nothing_else() {
        use crate::text_store::{MemoryTextStore, TextStore};
        let store = Arc::new(MemoryTextStore::with_quota(10));
        let mut names = StationNames::load_from(store.clone());
        names.names.insert(60003760, "Jita IV - Moon 4".to_string());
        names.save();
        assert_eq!(store.get("station_names.json").unwrap(), None);
        assert!(names.knows(60003760), "the names stay in memory");
    }
}
