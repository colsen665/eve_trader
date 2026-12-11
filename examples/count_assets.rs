//! Reads the assets of every character logged in once and counts what they hold, to check what ADR
//! 0037 and `src/market/assets.rs` assume of ESI's records (P19-3 in `TODO.md`). It asks EVE's SSO
//! for an access token of each character and ESI for every page of its assets, so each run spends
//! tokens of the address's budget; nothing is cached.
//!
//! Usage: `cargo run --release --example count_assets`
//!
//! The logins and the application are the program's own: `login.json` in the data directory and
//! `sso.json` in the configuration directory (README.md, *Login*). The static data in the data
//! directory, where there is one, says which types are ships; it is read and never downloaded.
//!
//! For each character, named by its name alone, it prints whether its token names the assets scope;
//! the pages and, for each response in the order it came, its status, `Expires`, `Last-Modified`,
//! `X-Pages`, and the rate-limit headers (`X-Ratelimit-*`, `X-ESI-Error-Limit-*`); the records by
//! `location_type`, by `location_flag`, and by `is_singleton`; the records in another item by that
//! item's flag, with their own flags, and whether that item is a ship by the static data; the
//! records whose location ID is above the NPC stations' range; and what the resolver kept and left
//! out, by reason. No item ID or character ID is printed: errors are said without their URL and
//! with a character ID masked, as are the client's log lines, and a page that does not read is said
//! by where it fails. A character whose token does not hold the scope is not asked for, but one
//! whose token names no scopes at all is, since then the token is not as recalled. Then the tokens
//! ESI said the pages cost. Text from ESI, errors and headers, is printed with its control
//! characters replaced.
//!
//! The requests go to ESI alone; there is no option to send the tokens elsewhere. The tests call
//! [`count`] with a client of their own.

use eve_trader::engine::spent_by;
use eve_trader::esi::assets::{Asset, AssetPages, assets_path, character_assets, masked, problem};
use eve_trader::esi::{EsiClient, EsiConfig, Freshness, LogSink, ResponseSink};
use eve_trader::format::printable;
use eve_trader::market::assets::{Resolved, resolve};
use eve_trader::sso::{self, ASSETS_SCOPE, SsoError};
use eve_trader::{Paths, StaticData};
use reqwest::header::HeaderMap;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

const USAGE: &str = "usage: count_assets";

/// Above the NPC stations' IDs, which run from 60,000,000 to 64,000,000 (recalled, not checked).
const LAST_STATION_ID: i64 = 64_000_000;

/// Why a run failed: an argument, the login, or the output.
type Failure = Box<dyn std::error::Error>;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = String::new();
    let result = run(&args, &mut out).await;
    print!("{out}");
    // A refresh hands out a new refresh token, which is saved before the program ends.
    sso::finish_refreshes().await;
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {}", printable(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

/// A character to count: its name, its ID, which is never printed, and its access token.
struct Character {
    name: String,
    id: u64,
    token: String,
}

/// The status and the headers this counts of each response, in the order they came.
type Seen = Arc<Mutex<Vec<(u16, Vec<(String, String)>)>>>;

/// Whether a header is one to print.
fn printed(name: &str) -> bool {
    matches!(name, "expires" | "last-modified" | "x-pages" | "date")
        || name.starts_with("x-ratelimit-")
        || name.starts_with("x-esi-error-limit-")
}

fn record(seen: &Seen) -> ResponseSink {
    let seen = seen.clone();
    Arc::new(move |_path: &str, status: u16, headers: &HeaderMap| {
        let mut kept: Vec<(String, String)> = headers
            .iter()
            .filter(|(name, _)| printed(name.as_str()))
            .map(|(name, value)| {
                let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
                (name.to_string(), value)
            })
            .collect();
        kept.sort();
        seen.lock().unwrap().push((status, kept));
    })
}

/// The client of the requests, at ESI but in the tests, whose log lines name no character.
fn client(config: EsiConfig, seen: &Seen) -> Arc<EsiClient> {
    let log = |line: String| eprintln!("{}", printable(&masked(&line)));
    Arc::new(EsiClient::new(EsiConfig {
        log: Some(Arc::new(log) as LogSink),
        on_response: Some(record(seen)),
        ..config
    }))
}

async fn run(args: &[String], out: &mut String) -> Result<(), Failure> {
    if let Some(arg) = args.first() {
        return match arg.as_str() {
            "--help" | "-h" => Ok(writeln!(out, "{USAGE}")?),
            other => Err(format!("unknown argument {other}\n{USAGE}").into()),
        };
    }
    let paths = Paths::discover().ok_or("the operating system reports no home directory")?;
    let statics = StaticData::load(&paths.data);
    if statics.is_none() {
        writeln!(
            out,
            "No static data in the data directory: no type is taken for a ship, so every \
             assembled item that holds others counts as a container"
        )?;
    }
    let sessions = sso::open(&paths, &[])?;
    let mut characters = Vec::new();
    for session in sessions {
        let Some(named) = session.named().cloned() else {
            writeln!(out, "A login that named no character: not asked for")?;
            continue;
        };
        let name = printable(&named.name);
        let token = match session.access_token().await {
            Ok(token) => token,
            Err(error) => {
                let error = printable(&error.to_string());
                writeln!(out, "{name}: no access token: {error}")?;
                continue;
            }
        };
        match session.lacking(ASSETS_SCOPE).await {
            None => writeln!(out, "{name}: the token holds {ASSETS_SCOPE}")?,
            Some(SsoError::LacksScope { unnamed: true, .. }) => writeln!(
                out,
                "{name}: the token names no scopes; asked for its assets anyway"
            )?,
            Some(error) => {
                writeln!(
                    out,
                    "{name}: not asked for: {}",
                    printable(&error.to_string())
                )?;
                continue;
            }
        }
        characters.push(Character {
            name,
            id: named.id,
            token,
        });
    }
    let seen = Seen::default();
    let client = client(EsiConfig::default(), &seen);
    let is_ship = |type_id| {
        statics
            .as_ref()
            .is_some_and(|statics| statics.kind(type_id).is_ship())
    };
    count(out, &client, &characters, &seen, is_ship).await?;
    Ok(())
}

/// Reads and counts the assets of each of `characters`, one after another.
async fn count(
    out: &mut String,
    client: &Arc<EsiClient>,
    characters: &[Character],
    seen: &Seen,
    is_ship: impl Fn(i32) -> bool + Copy,
) -> std::fmt::Result {
    if characters.is_empty() {
        writeln!(out, "No character's assets were asked for")?;
    }
    let mut total = Resolved::default();
    for character in characters {
        writeln!(out, "\n{}:", character.name)?;
        seen.lock().unwrap().clear();
        let read =
            character_assets(client, character.id, &character.token, Freshness::Cached).await;
        write_responses(out, seen)?;
        let read = match read {
            Ok(read) => read,
            Err(error) => {
                writeln!(out, "  the first page failed: {}", problem(&error))?;
                continue;
            }
        };
        write_pages(out, &read)?;
        write_counts(out, &read.assets, is_ship)?;
        let resolved = resolve(character.id, &read.assets, is_ship);
        write_resolved(out, &resolved)?;
        total.absorb(resolved);
    }
    if characters.len() > 1 {
        writeln!(out, "\nAll {} characters:", characters.len())?;
        write_resolved(out, &total)?;
    }
    let spent = client.spent_on(&assets_path(0));
    writeln!(out, "\n{}", spent_by("The asset pages", spent))
}

fn write_responses(out: &mut String, seen: &Seen) -> std::fmt::Result {
    let seen = seen.lock().unwrap();
    writeln!(out, "  responses, in the order they came: {}", seen.len())?;
    for (number, (status, headers)) in seen.iter().enumerate() {
        writeln!(out, "    {}: status {status}", number + 1)?;
        for (name, value) in headers {
            writeln!(out, "      {name}: {}", printable(value))?;
        }
    }
    Ok(())
}

fn write_pages(out: &mut String, read: &AssetPages) -> std::fmt::Result {
    writeln!(
        out,
        "  pages: {} said, {} read, {} failed, {} not asked for; {} records",
        read.pages,
        read.read.len(),
        read.failed.len(),
        read.unasked,
        read.assets.len()
    )?;
    let time = |seconds: i64| {
        chrono::DateTime::from_timestamp(seconds, 0).map_or_else(
            || "(out of range)".to_string(),
            |time| time.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        )
    };
    for page in &read.read {
        let modified = page.modified.map_or_else(|| "none".to_string(), time);
        writeln!(
            out,
            "    page {}: {} records, Last-Modified {modified}, current until {} by its Expires",
            page.number,
            page.records,
            time(page.expires)
        )?;
    }
    for line in read.said() {
        writeln!(out, "    {line}")?;
    }
    Ok(())
}

/// A count by a key, in the key's order, as `key count, key count`.
fn listed<K: std::fmt::Display>(counts: &BTreeMap<K, u64>) -> String {
    match counts.is_empty() {
        true => "none".to_string(),
        false => counts
            .iter()
            .map(|(key, count)| format!("{key} {count}"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn write_counts(
    out: &mut String,
    assets: &[Asset],
    is_ship: impl Fn(i32) -> bool,
) -> std::fmt::Result {
    let by_item: HashMap<i64, &Asset> = assets.iter().map(|asset| (asset.item_id, asset)).collect();
    let mut by_type = BTreeMap::new();
    let mut by_flag = BTreeMap::new();
    let mut by_singleton = BTreeMap::new();
    let mut by_parent_flag = BTreeMap::new();
    let mut in_parent = BTreeMap::new();
    let mut by_parent_kind = BTreeMap::new();
    let (mut above, mut above_in_item) = (0u64, 0u64);
    for asset in assets {
        *by_type.entry(asset.location_type.as_str()).or_insert(0) += 1;
        *by_flag.entry(asset.location_flag.as_str()).or_insert(0) += 1;
        *by_singleton.entry(asset.is_singleton).or_insert(0) += 1;
        let parent = by_item.get(&asset.location_id);
        if let Some(parent) = parent {
            *by_parent_flag
                .entry(parent.location_flag.as_str())
                .or_insert(0) += 1;
            let pair = format!("{} > {}", parent.location_flag, asset.location_flag);
            *in_parent.entry(pair).or_insert(0) += 1;
            let kind = match is_ship(parent.type_id) {
                true => "a ship",
                false => "another item",
            };
            *by_parent_kind.entry(kind).or_insert(0) += 1;
        }
        if asset.location_id > LAST_STATION_ID {
            above += 1;
            above_in_item += u64::from(parent.is_some());
        }
    }
    writeln!(out, "  by location_type: {}", listed(&by_type))?;
    writeln!(out, "  by location_flag: {}", listed(&by_flag))?;
    writeln!(out, "  by is_singleton: {}", listed(&by_singleton))?;
    writeln!(
        out,
        "  in another item, by that item's flag: {}",
        listed(&by_parent_flag)
    )?;
    writeln!(
        out,
        "  in another item, that item's flag > their own: {}",
        listed(&in_parent)
    )?;
    writeln!(
        out,
        "  in another item, by what it is by the static data: {}",
        listed(&by_parent_kind)
    )?;
    writeln!(
        out,
        "  at a location ID above {LAST_STATION_ID}: {above}, of which {above_in_item} in an \
         item of these records and {} at an ID they do not hold",
        above - above_in_item
    )
}

fn write_resolved(out: &mut String, resolved: &Resolved) -> std::fmt::Result {
    let units: i64 = resolved
        .kept
        .values()
        .fold(0, |sum, units| sum.saturating_add(*units));
    let structures = resolved
        .kept
        .keys()
        .filter(|holding| holding.at_structure())
        .count();
    writeln!(
        out,
        "  kept: {} records, {} lines by place and type ({structures} at a structure), {units} \
         units",
        resolved.kept_records,
        resolved.kept.len()
    )?;
    if resolved.left_out.is_empty() {
        return writeln!(out, "  left out: none");
    }
    writeln!(out, "  left out, by reason:")?;
    for (reason, count) in &resolved.left_out {
        writeln!(
            out,
            "    {}: {} records, {} units",
            reason.as_str(),
            count.records,
            count.units
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const STATION: i64 = 60_003_760;
    const STRUCTURE: i64 = 1_035_466_617_946;
    const CHARACTER: u64 = 2_112_000_001;
    const SHIP_ITEM: i64 = 1_000_000_000_300;
    const BOX_ITEM: i64 = 1_000_000_000_100;

    fn record(item: i64, type_id: i32, location: (i64, &str), flag: &str, one: bool) -> String {
        format!(
            r#"{{"item_id":{item},"type_id":{type_id},"quantity":5,"location_id":{},
            "location_type":"{}","location_flag":"{flag}","is_singleton":{one}}}"#,
            location.0, location.1
        )
    }

    /// Two pages of the character's assets, for the token `t` alone; page 3 of the other character
    /// fails.
    fn answer(
        target: &str,
        authorization: Option<&str>,
    ) -> (u16, Vec<(&'static str, String)>, String) {
        if authorization == Some("Bearer broken") {
            let body = r#"[{"item_id":1000000000777,"type_id":"a name, not a number"}]"#;
            return (200, Vec::new(), body.to_string());
        }
        if authorization != Some("Bearer t") {
            return (401, Vec::new(), "{\"error\":\"\u{1b}[2Jno\"}".to_string());
        }
        let headers = |page: u32| {
            vec![
                ("x-pages", "2".to_string()),
                ("expires", "Fri, 11 Dec 2026 11:00:00 GMT".to_string()),
                (
                    "last-modified",
                    format!("Fri, 11 Dec 2026 10:0{page}:00 GMT"),
                ),
                ("x-esi-error-limit-remain", "100".to_string()),
                ("x-esi-error-limit-reset", "60".to_string()),
                ("x-note", "a\u{9b}31mb".to_string()),
            ]
        };
        let path = format!("/characters/{CHARACTER}/assets/");
        let page = |number: u32| format!("{path}?page={number}");
        if target == page(1) {
            let body = [
                record(1, 34, (STATION, "station"), "Hangar", false),
                record(BOX_ITEM, 3467, (STATION, "station"), "Hangar", true),
                record(3, 35, (BOX_ITEM, "item"), "Unlocked", false),
                record(SHIP_ITEM, 587, (STATION, "station"), "Hangar", true),
            ];
            (200, headers(1), format!("[{}]", body.join(",")))
        } else if target == page(2) {
            let body = [
                record(5, 34, (SHIP_ITEM, "item"), "Cargo", false),
                record(6, 34, (STRUCTURE, "item"), "Hangar", false),
                record(7, 34, (STATION, "station"), "\\u001b[2JOdd", false),
            ];
            (200, headers(2), format!("[{}]", body.join(",")))
        } else {
            (404, Vec::new(), "{}".to_string())
        }
    }

    /// A local server that answers what [`answer`] gives.
    async fn serve() -> (String, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut bytes = Vec::new();
                    let mut buffer = [0u8; 4096];
                    while !bytes.windows(4).any(|window| window == b"\r\n\r\n") {
                        match socket.read(&mut buffer).await {
                            Ok(0) | Err(_) => return,
                            Ok(count) => bytes.extend_from_slice(&buffer[..count]),
                        }
                    }
                    let head = String::from_utf8_lossy(&bytes).to_string();
                    let target = head.split(' ').nth(1).unwrap_or("").to_string();
                    let authorization = head
                        .lines()
                        .find_map(|line| line.strip_prefix("authorization: "))
                        .map(str::trim);
                    let (status, headers, body) = answer(&target, authorization);
                    let mut text = format!(
                        "HTTP/1.1 {status} Test\r\nconnection: close\r\ncontent-length: {}\r\n\
                         x-ratelimit-group: char-asset\r\nx-ratelimit-limit: 1800/15m\r\n\
                         x-ratelimit-remaining: 1790\r\nx-ratelimit-used: 2\r\n",
                        body.len()
                    );
                    for (name, value) in headers {
                        text.push_str(&format!("{name}: {value}\r\n"));
                    }
                    text.push_str("\r\n");
                    text.push_str(&body);
                    let _ = socket.write_all(text.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        (base, task)
    }

    async fn output(token: &str) -> String {
        let (base, server) = serve().await;
        let out = output_from(&base, token).await;
        server.abort();
        out
    }

    /// What [`count`] prints of the character with the token `token`, asked of `base`, each
    /// request sent once.
    async fn output_from(base: &str, token: &str) -> String {
        let seen = Seen::default();
        let config = EsiConfig {
            base_url: base.to_string(),
            bearer_https_only: false,
            retries: 0,
            ..EsiConfig::default()
        };
        let client = client(config, &seen);
        let characters = [Character {
            name: "Some Pilot".to_string(),
            id: CHARACTER,
            token: token.to_string(),
        }];
        let mut out = String::new();
        count(&mut out, &client, &characters, &seen, |type_id| {
            type_id == 587
        })
        .await
        .unwrap();
        out
    }

    /// Whether the text has a control character other than a line break.
    fn has_controls(text: &str) -> bool {
        text.chars().any(|c| c.is_control() && c != '\n')
    }

    #[tokio::test]
    async fn a_characters_assets_are_counted_without_its_ids() {
        let text = output("t").await;
        for line in [
            "Some Pilot:",
            "  responses, in the order they came: 2",
            "    1: status 200",
            "      expires: Fri, 11 Dec 2026 11:00:00 GMT",
            "      last-modified: Fri, 11 Dec 2026 10:01:00 GMT",
            "      x-esi-error-limit-remain: 100",
            "      x-ratelimit-group: char-asset",
            "      x-ratelimit-used: 2",
            "  pages: 2 said, 2 read, 0 failed, 0 not asked for; 7 records",
            "    the pages are from different times, by their Last-Modified",
            "  by location_type: item 3, station 4",
            "  by location_flag: (odd) 1, Cargo 1, Hangar 4, Unlocked 1",
            "  by is_singleton: false 5, true 2",
            "  in another item, by that item's flag: Hangar 2",
            "  in another item, that item's flag > their own: Hangar > Cargo 1, Hangar > Unlocked 1",
            "  in another item, by what it is by the static data: a ship 1, another item 1",
            "  at a location ID above 64000000: 3, of which 2 in an item of these records and 1 at \
             an ID they do not hold",
            "  kept: 3 records, 3 lines by place and type (1 at a structure), 15 units",
            "    a container: 1 records, 5 units",
            "    in a ship: 1 records, 5 units",
            "    under another flag: 1 records, 5 units",
            "    assembled: 1 records, 5 units",
            "The asset pages spent 4 tokens by ESI's count, over 2 responses",
        ] {
            assert!(text.lines().any(|seen| seen == line), "{line:?} in\n{text}");
        }
        assert!(
            text.contains(
                "    page 2: 3 records, Last-Modified 2026-12-11 10:02:00 UTC, current \
                 until "
            ),
            "{text}"
        );
        assert!(!text.contains("x-note"), "{text}");
        assert!(!has_controls(&text), "{text:?}");
        for id in [
            CHARACTER.to_string(),
            SHIP_ITEM.to_string(),
            BOX_ITEM.to_string(),
        ] {
            assert!(!text.contains(&id), "{id} in\n{text}");
        }
    }

    #[tokio::test]
    async fn a_first_page_that_fails_is_said() {
        let text = output("wrong").await;
        assert!(
            text.contains(
                "  the first page failed: ESI error (status 401): {\"error\":\"\u{fffd}[2Jno\"}"
            ),
            "{text}"
        );
        assert!(!has_controls(&text), "{text:?}");
    }

    #[tokio::test]
    async fn wrong_arguments_are_refused_before_any_request() {
        let run = |args: &'static [&'static str]| async move {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            let mut out = String::new();
            run(&args, &mut out)
                .await
                .map(|()| out)
                .map_err(|error| error.to_string())
        };
        assert!(run(&["--help"]).await.unwrap().starts_with("usage:"));
        assert!(
            run(&["--verbose"])
                .await
                .unwrap_err()
                .contains("unknown argument")
        );
        // No option sends the tokens elsewhere than ESI.
        assert!(
            run(&["--base-url", "https://elsewhere.invalid"])
                .await
                .unwrap_err()
                .contains("unknown argument")
        );
    }

    /// S2 of P19-2's review: a transport error is said without its URL, and a page that does not
    /// read by where it fails, not by its text: neither names the character or an item.
    #[tokio::test]
    async fn errors_name_no_character_and_no_item() {
        let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let text = output_from(&base, "t").await;
        assert!(
            text.contains("  the first page failed: error sending request: "),
            "{text}"
        );
        assert!(!text.contains(&CHARACTER.to_string()), "{text}");
        assert!(!text.contains("/characters/"), "{text}");
        let text = output("broken").await;
        assert!(
            text.contains(
                "  the first page failed: the answer does not read: a field is missing or of the \
                 wrong kind, at line 1 column"
            ),
            "{text}"
        );
        assert!(!text.contains("1000000000777"), "{text}");
        assert!(!text.contains(&CHARACTER.to_string()), "{text}");
    }
}
