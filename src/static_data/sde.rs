//! CCP's static data export: its record shapes, and extracting what this program keeps of it.
//! Native only: the page fetches the file that `examples/extract_static_data.rs` writes.

use super::StaticDataError;
use super::file::{DataFile, ItemKind, TypeRow, VERSION};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Read};
use std::time::Duration;

const ARCHIVE_URL: &str =
    "https://developers.eveonline.com/static-data/eve-online-static-data-latest-jsonl.zip";

/// Bounds on the download and on what is read from the archive. Each is several times what the
/// export had, so they stop a server or an archive that is not the export as it was, not an export
/// that has grown.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// To make the connection.
    connect: Duration,
    /// With no byte arriving. This is reqwest's read timeout: it starts again at every read of the
    /// body, so a slow link still finishes the archive however long that takes, and it bounds the
    /// wait from the request to the response's headers (read in reqwest 0.12.28's source).
    stall: Duration,
    /// The archive, which is held in memory whole.
    body: u64,
    /// One file of the archive, unpacked.
    entry: u64,
    /// One line of a file, its line ending included.
    line: u64,
}

pub(super) const LIMITS: Limits = Limits {
    connect: Duration::from_secs(30),
    stall: Duration::from_secs(60),
    // CCP gives the archive as about 100 MB, so about five times that.
    body: 512 << 20,
    // The largest file was about 156 MB unpacked, so about six times that.
    entry: 1 << 30,
    // No line length was measured. A line is one record, and the largest records, types with their
    // names and descriptions in each language, are inferred to be well under 1 MB. A corporation's
    // record holds its trades, 17,874 over 184 corporations on 2026-12-07, so at most that many
    // entries of about 40 bytes, again under 1 MB.
    line: 16 << 20,
};

const REGIONS: &str = "mapRegions.jsonl";
const SYSTEMS: &str = "mapSolarSystems.jsonl";
const STARGATES: &str = "mapStargates.jsonl";
const STATIONS: &str = "npcStations.jsonl";
const CORPORATIONS: &str = "npcCorporations.jsonl";
const GROUPS: &str = "groups.jsonl";
const TYPES: &str = "types.jsonl";

/// The category Ship, and the group of the T3 cruisers.
const SHIP_CATEGORY: i32 = 6;
const STRATEGIC_CRUISER: &str = "Strategic Cruiser";
/// The category Module, whose groups named "Rig ..." are the rigs.
const MODULE_CATEGORY: i32 = 7;
const RIG_PREFIX: &str = "Rig ";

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
    /// A corporation ID. Kept as 0 where missing (`file::DataFile::stations`).
    #[serde(rename = "ownerID", default)]
    owner: Option<i32>,
}

/// An NPC corporation. Most have no trades.
#[derive(Deserialize)]
struct Corporation {
    #[serde(rename = "_key")]
    id: i32,
    #[serde(rename = "corporationTrades", default)]
    trades: Vec<TradeRow>,
}

/// What a corporation trades in one type. A positive number is supply (the corporation sells it,
/// matched to NPC sell orders) and a negative one demand (it buys it, matched to NPC buy orders),
/// as the game's Market Activity shows (ADR 0029).
#[derive(Deserialize)]
struct TradeRow {
    #[serde(rename = "_key")]
    type_id: i32,
    #[serde(rename = "_value")]
    amount: f64,
}

/// A group of types. Its record is read leniently: a group that lacks a field is `Other`.
#[derive(Deserialize)]
struct Group {
    #[serde(rename = "_key")]
    id: i32,
    #[serde(rename = "categoryID", default)]
    category: i32,
    name: Option<Name>,
}

impl Group {
    /// The kind of its types (ADR 0030).
    fn kind(&self) -> ItemKind {
        let name = self.name.as_ref().map_or("", |name| name.en.as_str());
        match self.category {
            SHIP_CATEGORY if name == STRATEGIC_CRUISER => ItemKind::StrategicCruiser,
            SHIP_CATEGORY => ItemKind::Ship,
            MODULE_CATEGORY if name.starts_with(RIG_PREFIX) => ItemKind::Rig,
            _ => ItemKind::Other,
        }
    }
}

#[derive(Deserialize)]
struct Type {
    #[serde(rename = "_key")]
    id: i32,
    #[serde(rename = "groupID")]
    group: Option<i32>,
    name: Name,
    #[serde(default)]
    published: bool,
    volume: Option<f64>,
    #[serde(rename = "packagedVolume")]
    packaged_volume: Option<f64>,
}

/// Downloads the whole archive, about 100 MB, and extracts what is kept.
pub(super) async fn download() -> Result<DataFile, StaticDataError> {
    let bytes = fetch(&client(&LIMITS, true)?, ARCHIVE_URL, &LIMITS).await?;
    crate::rt::spawn_blocking(move || extract(&bytes))
        .await
        .expect("extracting does not panic")
}

/// The client for the download. `https_only` refuses a plain `http://` address, the first one or
/// one that a redirect leads to (read in reqwest 0.12.28's redirect policy). Only tests turn it
/// off, since the local test server has no TLS.
fn client(limits: &Limits, https_only: bool) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(crate::esi::USER_AGENT)
        .https_only(https_only)
        .connect_timeout(limits.connect)
        .read_timeout(limits.stall)
        .build()
}

/// The body at `url`, refused once it is over `limits.body`: at once when its `Content-Length`
/// says so, and otherwise as it arrives.
async fn fetch(
    client: &reqwest::Client,
    url: &str,
    limits: &Limits,
) -> Result<Vec<u8>, StaticDataError> {
    const WHAT: &str = "the static data archive";
    let mut response = client.get(url).send().await?.error_for_status()?;
    let length = response.content_length();
    if let Some(length) = length
        && length > limits.body
    {
        return Err(StaticDataError::TooLarge {
            what: format!("{WHAT}, {length} bytes by its Content-Length,"),
            limit: limits.body,
        });
    }
    let mut body = Vec::with_capacity(length.unwrap_or(0) as usize);
    while let Some(chunk) = response.chunk().await? {
        if (body.len() + chunk.len()) as u64 > limits.body {
            return Err(StaticDataError::TooLarge {
                what: WHAT.to_string(),
                limit: limits.body,
            });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

pub(super) fn extract(archive: &[u8]) -> Result<DataFile, StaticDataError> {
    extract_within(archive, &LIMITS)
}

fn extract_within(archive: &[u8], limits: &Limits) -> Result<DataFile, StaticDataError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut data = DataFile {
        version: VERSION,
        ..DataFile::default()
    };
    records(&mut archive, limits, REGIONS, |region: Region| {
        data.regions.push((region.id, region.name.en))
    })?;
    records(&mut archive, limits, SYSTEMS, |system: System| {
        data.systems
            .push((system.id, system.name.en, system.security, system.region));
    })?;
    records(&mut archive, limits, STARGATES, |gate: Stargate| {
        data.gates.push((gate.system, gate.destination.system));
    })?;
    records(&mut archive, limits, STATIONS, |station: Station| {
        data.stations
            .push((station.id, station.system, station.owner.unwrap_or(0)));
    })?;
    // A trade of 0 is neither, and none was seen.
    records(
        &mut archive,
        limits,
        CORPORATIONS,
        |corporation: Corporation| {
            let (mut supply, mut demand) = (Vec::new(), Vec::new());
            for trade in corporation.trades {
                if trade.amount > 0.0 {
                    supply.push(trade.type_id);
                } else if trade.amount < 0.0 {
                    demand.push(trade.type_id);
                }
            }
            if !supply.is_empty() || !demand.is_empty() {
                data.trades.push((corporation.id, supply, demand));
            }
        },
    )?;
    // Only the groups that are not `Other` are kept, to give each type its kind.
    let mut kinds: HashMap<i32, ItemKind> = HashMap::new();
    records(&mut archive, limits, GROUPS, |group: Group| {
        match group.kind() {
            ItemKind::Other => {}
            kind => {
                kinds.insert(group.id, kind);
            }
        }
    })?;
    // The packaged volume is the one that is hauled: a Rifter is 27,289 m³ assembled and 2,500 m³
    // packaged. The export leaves the volume out when it is 0, as it is for some crates. Types
    // without a market group are kept, since some of them have orders (ADR 0018).
    records(&mut archive, limits, TYPES, |item: Type| {
        if item.published {
            data.types.push(TypeRow {
                id: item.id,
                name: item.name.en,
                volume: item.packaged_volume.or(item.volume).unwrap_or(0.0).max(0.0),
                kind: item
                    .group
                    .and_then(|group| kinds.get(&group))
                    .copied()
                    .unwrap_or_default(),
            });
        }
    })?;
    Ok(data)
}

/// Calls `take` with every record of one JSONL file of the archive. A file whose unpacked size, as
/// the archive's directory gives it, is over `limits.entry` is refused before it is read.
fn records<T: DeserializeOwned>(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    limits: &Limits,
    file: &'static str,
    take: impl FnMut(T),
) -> Result<(), StaticDataError> {
    let entry = archive
        .by_name(file)
        .map_err(|source| StaticDataError::ArchiveFile { file, source })?;
    if entry.size() > limits.entry {
        return Err(StaticDataError::TooLarge {
            what: format!(
                "{file} in the static data archive, {} bytes unpacked by its directory,",
                entry.size()
            ),
            limit: limits.entry,
        });
    }
    lines(entry, limits, file, take)
}

/// Calls `take` with every record of `text`, one per line. The text is read line by line, since
/// the largest file is about 156 MB, and the bytes are counted as they are read, since the size in
/// the archive's directory need not be the one that unpacks.
fn lines<T: DeserializeOwned>(
    text: impl Read,
    limits: &Limits,
    file: &'static str,
    mut take: impl FnMut(T),
) -> Result<(), StaticDataError> {
    let too_large = |what: String, limit| StaticDataError::TooLarge { what, limit };
    // One byte over each limit is read, so that what is over it is seen rather than cut.
    let mut text = BufReader::new(text.take(limits.entry + 1));
    let (mut line, mut number, mut read) = (Vec::new(), 0, 0);
    loop {
        line.clear();
        let count = (&mut text)
            .take(limits.line + 1)
            .read_until(b'\n', &mut line)
            .map_err(|source| StaticDataError::ArchiveFile {
                file,
                source: source.into(),
            })? as u64;
        if count == 0 {
            return Ok(());
        }
        number += 1;
        read += count;
        if read > limits.entry {
            let what = format!("{file} in the static data archive");
            return Err(too_large(what, limits.entry));
        }
        if count > limits.line {
            let what = format!("line {number} of {file} in the static data archive");
            return Err(too_large(what, limits.line));
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        take(
            serde_json::from_slice(&line).map_err(|source| StaticDataError::Record {
                file,
                line: number,
                source,
            })?,
        );
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::io::Write;

    /// Three corporations in the export's shape: one with supply and demand, one with supply only,
    /// and one with no trades. The file is under 250 bytes, as the test of a file's size needs.
    const CORPORATION_LINES: &str = r#"{"_key":1000035,"corporationTrades":[{"_key":3587,"_value":0.25},{"_key":3643,"_value":-0.5379809832199121},{"_key":34,"_value":0}]}
{"_key":1000004,"corporationTrades":[{"_key":3587,"_value":0.25}]}
{"_key":1000005}"#;

    /// Four groups: frigates and T3 cruisers, of the category Ship, a rig group and one whose name
    /// only begins like it, of the category Module. Not longer than the corporations' lines, as the
    /// test of a file's size needs, and under 250 bytes.
    const GROUP_LINES: &str = r#"{"_key":25,"categoryID":6,"name":{"en":"Frigate"}}
{"_key":963,"categoryID":6,"name":{"en":"Strategic Cruiser"}}
{"_key":77,"categoryID":7,"name":{"en":"Rig Hull"}}
{"_key":5,"categoryID":7,"name":{"en":"Rigid"}}"#;

    /// An archive in the export's layout, with the fields and shapes it had on 2026-11-30. The
    /// owners and the corporations' trades are in the shape P10-2 saw on 2026-12-08.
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
                r#"{"_key":60003760,"solarSystemID":30000142,"ownerID":1000035}
{"_key":60003761,"solarSystemID":30000144,"ownerID":1000004}
{"_key":60003762,"solarSystemID":30000142}"#,
            ),
            (CORPORATIONS, CORPORATION_LINES),
            (GROUPS, GROUP_LINES),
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
    fn unpublished_types_are_left_out_and_a_missing_volume_is_zero() {
        let data = extract(&archive(
            r#"{"_key":1,"marketGroupID":64,"name":{"en":"unpublished"},"published":false,"volume":1.0}
{"_key":2,"name":{"en":"no market group"},"published":true,"volume":1.0}
{"_key":3,"marketGroupID":64,"name":{"en":"no volume"},"published":true}"#,
        ))
        .unwrap();
        let volumes: Vec<(i32, f64)> = data.types.iter().map(|t| (t.id, t.volume)).collect();
        assert_eq!(volumes, [(2, 1.0), (3, 0.0)]);
    }

    #[test]
    fn stations_keep_their_owner_and_corporations_their_trades_by_sign() {
        let data = extract(&archive("")).unwrap();
        assert_eq!(
            data.stations,
            [
                (60003760, 30000142, 1000035),
                (60003761, 30000144, 1000004),
                (60003762, 30000142, 0),
            ],
            "the last has no ownerID in the archive"
        );
        // Positive is supply and negative demand; 0 and a corporation without trades are left
        // out, and the numbers themselves are not kept.
        assert_eq!(
            data.trades,
            [
                (1000035, vec![3587], vec![3643]),
                (1000004, vec![3587], vec![])
            ]
        );
    }

    const KINDS: &str = r#"{"_key":587,"groupID":25,"name":{"en":"Rifter"},"published":true,"volume":1.0}
{"_key":29984,"groupID":963,"name":{"en":"Tengu"},"published":true,"volume":1.0}
{"_key":26082,"groupID":77,"name":{"en":"Small Hull Rig"},"published":true,"volume":1.0}
{"_key":2,"groupID":5,"name":{"en":"Rigid Thing"},"published":true,"volume":1.0}
{"_key":3,"groupID":99,"name":{"en":"Of an unknown group"},"published":true,"volume":1.0}
{"_key":4,"name":{"en":"Without a group"},"published":true,"volume":1.0}"#;

    #[test]
    fn a_types_group_gives_its_kind_and_the_file_keeps_it_only_where_it_is_not_other() {
        let data = extract(&archive(KINDS)).unwrap();
        let kinds: Vec<(i32, ItemKind)> = data.types.iter().map(|t| (t.id, t.kind)).collect();
        assert_eq!(
            kinds,
            [
                (587, ItemKind::Ship),
                (29984, ItemKind::StrategicCruiser),
                (26082, ItemKind::Rig),
                (2, ItemKind::Other),
                (3, ItemKind::Other),
                (4, ItemKind::Other),
            ]
        );
        let text = serde_json::to_string(&data.types).unwrap();
        assert_eq!(text.matches("kind").count(), 3, "{text}");
        assert!(text.contains(r#""kind":"strategic_cruiser""#), "{text}");
    }

    #[test]
    fn a_group_is_a_ship_by_its_category_and_a_rig_by_its_category_and_name() {
        let kind = |line: &str| serde_json::from_str::<Group>(line).unwrap().kind();
        let group = |category: i32, name: &str| {
            kind(&format!(
                r#"{{"_key":1,"categoryID":{category},"name":{{"en":"{name}"}}}}"#
            ))
        };
        assert_eq!(group(6, "Battleship"), ItemKind::Ship);
        assert_eq!(group(6, "Strategic Cruiser"), ItemKind::StrategicCruiser);
        assert_eq!(
            group(6, "strategic cruiser"),
            ItemKind::Ship,
            "the name as given"
        );
        assert_eq!(group(7, "Rig Shield"), ItemKind::Rig);
        assert_eq!(group(7, "Rig"), ItemKind::Other, "the prefix has its space");
        assert_eq!(group(7, "Shield Rig"), ItemKind::Other);
        assert_eq!(group(7, "Strategic Cruiser"), ItemKind::Other);
        assert_eq!(
            group(9, "Rig Blueprint"),
            ItemKind::Other,
            "a blueprint of a rig"
        );
        assert_eq!(group(0, "Rig Shield"), ItemKind::Other);
        // A record with neither field is read, and is `Other`.
        assert_eq!(kind(r#"{"_key":1}"#), ItemKind::Other);
    }

    #[test]
    fn a_bad_record_names_its_file_and_line() {
        let error = extract(&archive("{}")).unwrap_err().to_string();
        assert!(
            error.contains("types.jsonl") && error.contains("line 1"),
            "{error}"
        );
    }

    use crate::esi::test_server::{Reply, Server};

    /// `LIMITS` with a body of 100 bytes and a stall of 200 ms.
    const SMALL: Limits = Limits {
        stall: Duration::from_millis(200),
        body: 100,
        ..LIMITS
    };

    async fn fetch_from(server: &Server, limits: &Limits) -> Result<Vec<u8>, StaticDataError> {
        fetch(&client(limits, false).unwrap(), &server.base, limits).await
    }

    #[tokio::test]
    async fn a_plain_http_address_is_refused_before_it_is_asked() {
        let server = Server::start(|_| Reply::new(200, "archive")).await;
        let error = fetch(&client(&LIMITS, true).unwrap(), &server.base, &LIMITS)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("URL scheme is not allowed"), "{error}");
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn a_body_at_the_limit_arrives_whole_with_a_length_or_without() {
        let server = Server::start(|request| {
            let reply = Reply::new(200, "x".repeat(100));
            if request.index == 0 {
                reply
            } else {
                reply.without_length()
            }
        })
        .await;
        for _ in 0..2 {
            assert_eq!(fetch_from(&server, &SMALL).await.unwrap().len(), 100);
        }
    }

    #[tokio::test]
    async fn a_body_over_the_limit_is_refused_by_its_length() {
        let server = Server::start(|_| Reply::new(200, "x".repeat(101))).await;
        let error = fetch_from(&server, &SMALL).await.unwrap_err().to_string();
        assert_eq!(
            error,
            "the static data archive, 101 bytes by its Content-Length, is over the limit of 100 bytes"
        );
    }

    #[tokio::test]
    async fn a_body_without_a_length_is_counted_as_it_arrives() {
        let server = Server::start(|_| Reply::new(200, "x".repeat(101)).without_length()).await;
        let error = fetch_from(&server, &SMALL).await.unwrap_err().to_string();
        assert_eq!(
            error,
            "the static data archive is over the limit of 100 bytes"
        );
    }

    #[tokio::test]
    async fn a_server_that_sends_nothing_is_given_up_on() {
        let server =
            Server::start(|_| Reply::new(200, "archive").delay(Duration::from_secs(10))).await;
        let started = std::time::Instant::now();
        let error = fetch_from(&server, &SMALL).await.unwrap_err();
        assert!(
            matches!(&error, StaticDataError::Download(error) if error.is_timeout()),
            "{error}"
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_file_over_the_limit_is_refused_by_its_size_in_the_directory() {
        // The other files are under 200 bytes each.
        let line = format!(
            "{}\n",
            r#"{"_key":34,"name":{"en":"Tritanium"},"published":true}"#
        );
        let types = line.repeat(10);
        let limits = Limits {
            entry: 250,
            ..LIMITS
        };
        let error = extract_within(&archive(&types), &limits)
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            format!(
                "types.jsonl in the static data archive, {} bytes unpacked by its directory, is \
                 over the limit of 250 bytes",
                types.len()
            )
        );
        let fewer = extract_within(&archive(&line.repeat(4)), &limits).unwrap();
        assert_eq!(fewer.types.len(), 4);
    }

    #[test]
    fn the_corporations_file_is_read_within_the_limits_too() {
        // The other files are smaller than this one.
        let limits = Limits {
            entry: CORPORATION_LINES.len() as u64,
            ..LIMITS
        };
        assert!(extract_within(&archive(""), &limits).is_ok());
        let limits = Limits {
            entry: CORPORATION_LINES.len() as u64 - 1,
            ..LIMITS
        };
        let error = extract_within(&archive(""), &limits)
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with("npcCorporations.jsonl in the static data archive"),
            "{error}"
        );
    }

    /// The records of `text` as JSON values, read as `types.jsonl` within `limits`.
    fn read(text: &str, limits: &Limits) -> Result<Vec<serde_json::Value>, StaticDataError> {
        let mut values = Vec::new();
        lines(text.as_bytes(), limits, TYPES, |value| values.push(value))?;
        Ok(values)
    }

    #[test]
    fn a_file_longer_than_the_limit_is_refused_as_it_is_read() {
        let limits = Limits {
            entry: 12,
            ..LIMITS
        };
        assert_eq!(read("[1]\n[2]\n[3]\n", &limits).unwrap().len(), 3);
        let error = read("[1]\n[2]\n[3]\n[4]\n", &limits)
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "types.jsonl in the static data archive is over the limit of 12 bytes"
        );
    }

    #[test]
    fn a_line_over_the_limit_is_refused_with_its_number() {
        let limits = Limits { line: 20, ..LIMITS };
        // 20 bytes with the line ending, then 20 without one at the end.
        let at_limit = format!("[1]\n[{}]\n[{}]", "1".repeat(17), "2".repeat(18));
        assert_eq!(read(&at_limit, &limits).unwrap().len(), 3);
        let error = read(&format!("[1]\n\n[{}]\n", "1".repeat(18)), &limits)
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "line 3 of types.jsonl in the static data archive is over the limit of 20 bytes"
        );
    }
}
