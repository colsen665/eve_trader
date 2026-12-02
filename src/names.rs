//! Station names. The static data export has none, so they come from ESI, and since an NPC station
//! keeps its name they are kept permanently.

use crate::esi::{EsiClient, EsiError};
use crate::static_data::StaticData;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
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
    path: Option<PathBuf>,
    names: BTreeMap<i64, String>,
}

impl StationNames {
    /// The names kept under `data`. A missing or damaged file is empty, and is fetched again.
    pub fn load(data: &Path) -> Self {
        let path = data.join(FILE);
        let names = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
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
        let Some(path) = &self.path else { return };
        let Ok(text) = serde_json::to_string(&self.names) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::write(&temp, text).is_ok() {
            let _ = std::fs::rename(temp, path);
        }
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
        let kind = if location >= crate::esi::markets::FIRST_STRUCTURE_ID {
            "structure"
        } else {
            "station"
        };
        format!("{system} ({kind} {location})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::EsiConfig;
    use crate::esi::cache::scratch_dir;
    use crate::esi::test_server::{Reply, Server};

    /// Jita with one station, read the way the program reads it.
    fn statics(dir: &Path) -> StaticData {
        std::fs::create_dir_all(dir).unwrap();
        let text = r#"{"version":2,"regions":[[10000002,"The Forge"]],
            "systems":[[30000142,"Jita",0.95,10000002]],"gates":[],
            "stations":[[60003760,30000142]],"types":[]}"#;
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
}
