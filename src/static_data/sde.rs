//! CCP's static data export: its record shapes, and extracting what this program keeps of it.

use super::StaticDataError;
use super::file::{DataFile, TypeRow, VERSION};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::io::{BufRead, BufReader, Cursor};

const ARCHIVE_URL: &str =
    "https://developers.eveonline.com/static-data/eve-online-static-data-latest-jsonl.zip";

const REGIONS: &str = "mapRegions.jsonl";
const SYSTEMS: &str = "mapSolarSystems.jsonl";
const STARGATES: &str = "mapStargates.jsonl";
const STATIONS: &str = "npcStations.jsonl";
const TYPES: &str = "types.jsonl";

#[derive(Deserialize)]
struct Name {
    en: String,
}

#[derive(Deserialize)]
struct Region {
    #[serde(rename = "_key")]
    id: i32,
    name: Name,
}

#[derive(Deserialize)]
struct System {
    #[serde(rename = "_key")]
    id: i32,
    #[serde(rename = "securityStatus")]
    security: f64,
    #[serde(rename = "regionID")]
    region: i32,
    name: Name,
}

/// One record per direction, so every connection appears twice.
#[derive(Deserialize)]
struct Stargate {
    #[serde(rename = "solarSystemID")]
    system: i32,
    destination: Destination,
}

#[derive(Deserialize)]
struct Destination {
    #[serde(rename = "solarSystemID")]
    system: i32,
}

#[derive(Deserialize)]
struct Station {
    #[serde(rename = "_key")]
    id: i64,
    #[serde(rename = "solarSystemID")]
    system: i32,
}

#[derive(Deserialize)]
struct Type {
    #[serde(rename = "_key")]
    id: i32,
    name: Name,
    #[serde(default)]
    published: bool,
    #[serde(rename = "marketGroupID")]
    market_group: Option<i32>,
    volume: Option<f64>,
    #[serde(rename = "packagedVolume")]
    packaged_volume: Option<f64>,
}

/// Downloads the whole archive, about 100 MB, and extracts what is kept.
pub(super) async fn download() -> Result<DataFile, StaticDataError> {
    let bytes = reqwest::Client::builder()
        .user_agent(crate::esi::USER_AGENT)
        .build()?
        .get(ARCHIVE_URL)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    tokio::task::spawn_blocking(move || extract(&bytes))
        .await
        .expect("extracting does not panic")
}

pub(super) fn extract(archive: &[u8]) -> Result<DataFile, StaticDataError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut data = DataFile {
        version: VERSION,
        ..DataFile::default()
    };
    records(&mut archive, REGIONS, |region: Region| {
        data.regions.push((region.id, region.name.en))
    })?;
    records(&mut archive, SYSTEMS, |system: System| {
        data.systems
            .push((system.id, system.name.en, system.security, system.region));
    })?;
    records(&mut archive, STARGATES, |gate: Stargate| {
        data.gates.push((gate.system, gate.destination.system));
    })?;
    records(&mut archive, STATIONS, |station: Station| {
        data.stations.push((station.id, station.system));
    })?;
    // Only what can be on the market, and takes up space in a hold. The packaged volume is the one
    // that is hauled: a Rifter is 27,289 m³ assembled and 2,500 m³ packaged.
    records(&mut archive, TYPES, |item: Type| {
        let volume = item
            .packaged_volume
            .or(item.volume)
            .filter(|volume| *volume > 0.0);
        if let (true, Some(_), Some(volume)) = (item.published, item.market_group, volume) {
            data.types.push(TypeRow {
                id: item.id,
                name: item.name.en,
                volume,
            });
        }
    })?;
    Ok(data)
}

/// Calls `take` with every record of one JSONL file. The file is read line by line, since the
/// largest is about 156 MB.
fn records<T: DeserializeOwned>(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    file: &'static str,
    mut take: impl FnMut(T),
) -> Result<(), StaticDataError> {
    let entry = archive
        .by_name(file)
        .map_err(|source| StaticDataError::ArchiveFile { file, source })?;
    for (index, line) in BufReader::new(entry).lines().enumerate() {
        let line = line.map_err(|source| StaticDataError::ArchiveFile {
            file,
            source: source.into(),
        })?;
        if line.trim().is_empty() {
            continue;
        }
        take(
            serde_json::from_str(&line).map_err(|source| StaticDataError::Record {
                file,
                line: index + 1,
                source,
            })?,
        );
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::io::Write;

    /// An archive in the export's layout, with the fields and shapes it had on 2026-11-30.
    pub(crate) fn archive(types: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let files = [
            (
                REGIONS,
                r#"{"_key":10000002,"name":{"en":"The Forge","de":"The Forge"}}"#,
            ),
            (
                SYSTEMS,
                r#"{"_key":30000142,"securityStatus":0.9459,"regionID":10000002,"constellationID":20000020,"name":{"en":"Jita"}}
{"_key":30000144,"securityStatus":0.9,"regionID":10000002,"name":{"en":"Perimeter"}}
"#,
            ),
            (
                STARGATES,
                r#"{"_key":1,"destination":{"solarSystemID":30000144,"stargateID":2},"solarSystemID":30000142,"typeID":29633}
{"_key":2,"destination":{"solarSystemID":30000142,"stargateID":1},"solarSystemID":30000144}"#,
            ),
            (
                STATIONS,
                r#"{"_key":60003760,"solarSystemID":30000142,"ownerID":1000035}"#,
            ),
            (TYPES, types),
        ];
        for (name, text) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn the_packaged_volume_is_the_one_kept() {
        let data = extract(&archive(
            r#"{"_key":587,"marketGroupID":64,"name":{"en":"Rifter"},"packagedVolume":2500.0,"published":true,"volume":27289.0}
{"_key":34,"marketGroupID":1857,"name":{"en":"Tritanium"},"published":true,"volume":0.01}"#,
        ))
        .unwrap();
        let volumes: Vec<(i32, f64)> = data.types.iter().map(|t| (t.id, t.volume)).collect();
        assert_eq!(
            volumes,
            [(587, 2500.0), (34, 0.01)],
            "or the plain volume without one"
        );
    }

    #[test]
    fn what_cannot_be_hauled_from_the_market_is_left_out() {
        let data = extract(&archive(
            r#"{"_key":1,"marketGroupID":64,"name":{"en":"unpublished"},"published":false,"volume":1.0}
{"_key":2,"name":{"en":"no market group"},"published":true,"volume":1.0}
{"_key":3,"marketGroupID":64,"name":{"en":"no volume"},"published":true}
{"_key":4,"marketGroupID":64,"name":{"en":"zero volume"},"published":true,"volume":0.0}"#,
        ))
        .unwrap();
        assert!(data.types.is_empty());
    }

    #[test]
    fn a_bad_record_names_its_file_and_line() {
        let error = extract(&archive("{}")).unwrap_err().to_string();
        assert!(
            error.contains("types.jsonl") && error.contains("line 1"),
            "{error}"
        );
    }
}
