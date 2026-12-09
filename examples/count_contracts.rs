//! Counts the public contracts of regions, to measure what contracts as a source would cost in
//! tokens (ADR 0030, P11-2 in `TODO.md`). It asks ESI, so each run spends tokens of the address's
//! budget; nothing is cached.
//!
//! Usage: `cargo run --example count_contracts -- [--items N] [--data-dir DIR] [--base-url URL]
//! <region>...`
//!
//! A region is a name, such as `"The Forge"`, or an ID; `all` is every region in the static data.
//! Names are looked up in the static data the program keeps (`--data-dir`, by default the
//! program's data directory), which is read and never downloaded. For each region it prints the
//! contract pages, the contracts by type, the item exchanges not for a corporation, and what
//! fetching their items would cost at 2 tokens a request, one request per contract, as the README
//! plans pages. Then the tokens ESI said the pages cost, and the headers of the first response.
//! When 2 first pages, or the only one, get no answer from ESI before any is answered, it stops,
//! as the program's jobs do (ADR 0026).
//!
//! `--items N`, with one region, also fetches the items of the first N of those item exchanges, and
//! prints what each held, the tokens, and the headers of the first response of the items route.
//!
//! `--base-url` sends the requests elsewhere than ESI, as the tests do. Text from ESI, errors and
//! headers, is printed with its control characters replaced.
//!
//! The counting stays here rather than in `esi::contracts`: it is a measurement, not something the
//! program does, and the stop it shares with the jobs is in `market::outage`, above `esi`.

use eve_trader::engine::spent_by;
use eve_trader::esi::contracts::{
    Contract, ContractType, Items, contract_items, contracts_path, items_path,
};
use eve_trader::esi::{EsiClient, EsiConfig, EsiError, Freshness, LogSink, Page, ResponseSink};
use eve_trader::format::printable;
use eve_trader::market::outage::Watch;
use eve_trader::{Paths, StaticData};
use reqwest::header::HeaderMap;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

/// What a request is planned at, as the README plans a page: a response with a body.
const TOKENS_PER_REQUEST: u64 = 2;

const USAGE: &str =
    "usage: count_contracts [--items N] [--data-dir DIR] [--base-url URL] <region>...
  <region>  a region's name or ID; all for every region in the static data
  --items N fetch the items of N item exchanges not for a corporation (one region only)";

const LIST_ROUTE: &str = "GET /contracts/public/{region_id}/";
const ITEMS_ROUTE: &str = "GET /contracts/public/items/{contract_id}/";

/// Why a run failed: an argument, ESI not answering, or the output.
type Failure = Box<dyn std::error::Error>;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = String::new();
    let result = run(&args, &mut out).await;
    print!("{out}");
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {}", printable(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Default)]
struct Wanted {
    regions: Vec<String>,
    items: Option<usize>,
    data_dir: Option<PathBuf>,
    base_url: Option<String>,
}

fn parse(args: &[String]) -> Result<Wanted, String> {
    let mut wanted = Wanted::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value\n{USAGE}"))
        };
        match arg.as_str() {
            "--items" => {
                let text = value("--items")?;
                let count = text
                    .parse()
                    .map_err(|_| format!("--items takes a whole number, not {text:?}"))?;
                wanted.items = Some(count);
            }
            "--data-dir" => wanted.data_dir = Some(PathBuf::from(value("--data-dir")?)),
            "--base-url" => {
                wanted.base_url = Some(value("--base-url")?.trim_end_matches('/').to_string())
            }
            option if option.starts_with("--") => {
                return Err(format!("unknown option {option}\n{USAGE}"));
            }
            region => wanted.regions.push(region.to_string()),
        }
    }
    if wanted.regions.is_empty() {
        return Err(format!("no region named\n{USAGE}"));
    }
    let all = wanted.regions.iter().any(|region| region == "all");
    if wanted.items.is_some() && (all || wanted.regions.len() > 1) {
        return Err("--items takes one region".to_string());
    }
    Ok(wanted)
}

/// The static data, read and never downloaded.
fn statics(wanted: &Wanted) -> Result<StaticData, String> {
    let dir = match &wanted.data_dir {
        Some(dir) => dir.clone(),
        None => {
            Paths::discover()
                .ok_or("the operating system reports no home directory")?
                .data
        }
    };
    StaticData::load(&dir).ok_or_else(|| {
        format!(
            "no static data in {}: run eve_trader once, give --data-dir, or name regions by ID",
            dir.display()
        )
    })
}

/// The regions named, each with its label: its name and ID where the static data was read, else
/// its ID.
fn regions(wanted: &Wanted) -> Result<Vec<(i32, String)>, String> {
    let by_name = wanted
        .regions
        .iter()
        .any(|region| region.parse::<i32>().is_err());
    let statics = by_name.then(|| statics(wanted)).transpose()?;
    let mut ids = Vec::new();
    for region in &wanted.regions {
        if let Ok(id) = region.parse::<i32>() {
            ids.push(id);
            continue;
        }
        let statics = statics.as_ref().expect("read for a name");
        match region.as_str() {
            "all" => ids.extend(statics.regions().map(|(id, _)| id)),
            name => ids.push(
                statics
                    .region_by_name(name)
                    .ok_or_else(|| format!("no region is named {name:?}"))?,
            ),
        }
    }
    ids.sort_unstable();
    ids.dedup();
    let label = |id: i32| match statics.as_ref().and_then(|statics| statics.region_name(id)) {
        Some(name) => format!("{name} ({id})"),
        None => id.to_string(),
    };
    Ok(ids.into_iter().map(|id| (id, label(id))).collect())
}

/// What one region's contract pages held, or the sum of several.
#[derive(Debug, Default)]
struct Count {
    pages: u32,
    /// Pages after the first that failed, with the error.
    failed: Vec<(u32, String)>,
    by_type: BTreeMap<ContractType, u64>,
    /// Item exchanges not for a corporation, in the order ESI listed them.
    open: Vec<Contract>,
}

impl Count {
    fn add(&mut self, page: Page<Contract>) {
        for contract in page.items {
            *self.by_type.entry(contract.kind).or_default() += 1;
            if contract.is_open_item_exchange() {
                self.open.push(contract);
            }
        }
    }

    /// Adds another count to this one, moving what it holds.
    fn absorb(&mut self, other: Count) {
        self.pages += other.pages;
        self.failed.extend(other.failed);
        for (kind, number) in other.by_type {
            *self.by_type.entry(kind).or_default() += number;
        }
        self.open.extend(other.open);
    }

    fn contracts(&self) -> u64 {
        self.by_type.values().sum()
    }
}

/// The status and headers of the first response of each route, by route.
type Seen = Arc<Mutex<BTreeMap<&'static str, (u16, Vec<(String, String)>)>>>;

fn record(seen: &Seen) -> ResponseSink {
    let seen = seen.clone();
    Arc::new(move |path: &str, status: u16, headers: &HeaderMap| {
        let route = match path.contains("/items/") {
            true => ITEMS_ROUTE,
            false => LIST_ROUTE,
        };
        seen.lock().unwrap().entry(route).or_insert_with(|| {
            let mut headers: Vec<(String, String)> = headers
                .iter()
                .map(|(name, value)| {
                    let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
                    (name.to_string(), value)
                })
                .collect();
            headers.sort();
            (status, headers)
        });
    })
}

async fn run(args: &[String], out: &mut String) -> Result<(), Failure> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        writeln!(out, "{USAGE}")?;
        return Ok(());
    }
    let wanted = parse(args)?;
    let regions = regions(&wanted)?;
    let seen = Seen::default();
    let defaults = EsiConfig::default();
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: wanted.base_url.clone().unwrap_or(defaults.base_url.clone()),
        log: Some(Arc::new(|line: String| eprintln!("{}", printable(&line))) as LogSink),
        on_response: Some(record(&seen)),
        ..defaults
    }));

    let watch = Watch::new(regions.len());
    let counts = watch
        .run(count_regions(&client, &regions, &watch))
        .await
        .map_err(|unavailable| unavailable.to_string())?;
    let mut total = Count::default();
    let mut failed_regions = 0;
    for ((_, label), count) in regions.iter().zip(counts) {
        match count {
            Ok(count) => {
                write_count(out, label, &count)?;
                total.absorb(count);
            }
            Err(error) => {
                failed_regions += 1;
                let error = printable(&error.to_string());
                writeln!(out, "{label}: the first page failed: {error}")?;
            }
        }
    }
    if regions.len() > 1 {
        write_count(out, &format!("All {} regions", regions.len()), &total)?;
        if failed_regions > 0 {
            writeln!(out, "  {failed_regions} regions failed on their first page")?;
        }
    }
    let spent = client.spent_on(&contracts_path(regions[0].0));
    writeln!(out, "{}", spent_by("The contract pages", spent))?;
    write_headers(out, &seen, LIST_ROUTE)?;

    // With --items there is one region, so the total's contracts are its.
    if let Some(wanted) = wanted.items {
        let chosen = &total.open[..wanted.min(total.open.len())];
        writeln!(
            out,
            "Items of {} of {} item exchanges not for a corporation:",
            chosen.len(),
            total.open.len()
        )?;
        write_items(out, &client, chosen).await?;
        let spent = client.spent_on(&items_path(0));
        writeln!(out, "{}", spent_by("The item requests", spent))?;
        write_headers(out, &seen, ITEMS_ROUTE)?;
    }
    Ok(())
}

/// Counts every region's contracts: the first pages, which `watch` is told of, then every later
/// page of every region at once, as many in flight as the client allows. A region whose first
/// page failed is that error.
async fn count_regions(
    client: &Arc<EsiClient>,
    regions: &[(i32, String)],
    watch: &Arc<Watch>,
) -> Vec<Result<Count, EsiError>> {
    let firsts: Vec<_> = regions
        .iter()
        .map(|&(region, _)| {
            let (client, watch) = (client.clone(), watch.clone());
            tokio::spawn(async move {
                let page = client
                    .page(&contracts_path(region), &[], 1, Freshness::Cached)
                    .await;
                watch.note(&page);
                page
            })
        })
        .collect();
    let mut counts = Vec::new();
    let mut later = Vec::new();
    for (index, (first, &(region, _))) in firsts.into_iter().zip(regions).enumerate() {
        let first = first.await.expect("a page task does not panic");
        counts.push(first.map(|first| {
            let pages = first.pages.max(1);
            for number in 2..=pages {
                let client = client.clone();
                let page = tokio::spawn(async move {
                    client
                        .page(&contracts_path(region), &[], number, Freshness::Cached)
                        .await
                });
                later.push((index, number, page));
            }
            let mut count = Count {
                pages,
                ..Count::default()
            };
            count.add(first);
            count
        }));
    }
    for (index, number, page) in later {
        let page = page.await.expect("a page task does not panic");
        let Ok(count) = &mut counts[index] else {
            continue;
        };
        match page {
            Ok(page) => count.add(page),
            Err(error) => count.failed.push((number, printable(&error.to_string()))),
        }
    }
    counts
}

fn write_count(out: &mut String, label: &str, count: &Count) -> std::fmt::Result {
    let types: Vec<String> = count
        .by_type
        .iter()
        .map(|(kind, number)| format!("{} {number}", kind.as_str()))
        .collect();
    let types = match types.is_empty() {
        true => "none".to_string(),
        false => types.join(", "),
    };
    let open = count.open.len() as u64;
    writeln!(
        out,
        "{label}: {} pages, {} contracts\n  by type: {types}\n  item exchanges not for a \
         corporation: {open}; their items would cost {} tokens at {TOKENS_PER_REQUEST} a request",
        count.pages,
        count.contracts(),
        open * TOKENS_PER_REQUEST,
    )?;
    for (number, error) in &count.failed {
        writeln!(out, "  page {number} failed: {error}")?;
    }
    Ok(())
}

/// Fetches the items of `chosen`, all at once, and says what each held.
async fn write_items(
    out: &mut String,
    client: &Arc<EsiClient>,
    chosen: &[Contract],
) -> std::fmt::Result {
    let fetches: Vec<_> = chosen
        .iter()
        .map(|contract| {
            let (client, contract) = (client.clone(), contract.clone());
            tokio::spawn(async move { contract_items(&client, &contract).await })
        })
        .collect();
    for (contract, fetch) in chosen.iter().zip(fetches) {
        let said = match fetch.await.expect("an items task does not panic") {
            Ok(Items::Listed(items)) => {
                let asked = items.iter().filter(|item| !item.is_included).count();
                let copies = items.iter().filter(|item| item.is_blueprint_copy).count();
                let units: i64 = items.iter().map(|item| item.quantity).sum();
                format!(
                    "{} lines, {units} units, {asked} asked for, {copies} blueprint copies",
                    items.len()
                )
            }
            Ok(Items::Gone { status }) => format!("gone (ESI answered {status})"),
            Err(error) => format!("failed: {}", printable(&error.to_string())),
        };
        let price = contract
            .price
            .map_or_else(|| "no price".to_string(), |price| format!("{price:.2} ISK"));
        writeln!(out, "  contract {}: {price}; {said}", contract.contract_id)?;
    }
    Ok(())
}

/// The status and headers of the first response of `route`.
fn write_headers(out: &mut String, seen: &Seen, route: &str) -> std::fmt::Result {
    let seen = seen.lock().unwrap();
    let Some((status, headers)) = seen.get(route) else {
        return writeln!(out, "No response of {route} came");
    };
    writeln!(
        out,
        "Headers of the first response of {route}, status {status}:"
    )?;
    for (name, value) in headers {
        writeln!(out, "  {name}: {}", printable(value))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A status, headers beside the rate-limit ones, and a body.
    type Answer = (u16, Vec<(&'static str, String)>, String);

    /// A local server that answers what `answer` gives for each request's path and query, as
    /// `(status, extra headers, body)`, every answer with the same rate-limit headers.
    async fn serve(answer: fn(&str) -> Answer) -> (String, tokio::task::JoinHandle<()>) {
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
                    let (status, headers, body) = answer(&target);
                    let mut text = format!(
                        "HTTP/1.1 {status} Test\r\nconnection: close\r\ncontent-length: {}\r\n\
                         x-ratelimit-limit: 6000/15m\r\nx-ratelimit-remaining: 5000\r\n\
                         x-ratelimit-used: 2\r\n",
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

    fn contract(id: i64, kind: &str, for_corporation: bool) -> String {
        format!(
            r#"{{"contract_id":{id},"type":"{kind}","for_corporation":{for_corporation},
            "date_expired":"2099-01-01T00:00:00Z","price":1000.5}}"#
        )
    }

    /// Region 1 has two pages and region 2 one. Contract 1 lists two items, of which one is asked
    /// for, and contract 5 is gone.
    fn market(target: &str) -> Answer {
        let list = |body: Vec<String>, pages: u32| {
            let headers = vec![
                ("x-ratelimit-group", "contract-list".to_string()),
                ("x-pages", pages.to_string()),
                ("expires", "Tue, 08 Dec 2026 10:05:00 GMT".to_string()),
                // A C1 control, which a terminal can take as the start of a sequence.
                ("x-note", "a\u{9b}31mb".to_string()),
            ];
            (200, headers, format!("[{}]", body.join(",")))
        };
        let items_headers = vec![("x-ratelimit-group", "contract-items".to_string())];
        match target {
            "/contracts/public/1/?page=1" => list(
                vec![
                    contract(1, "item_exchange", false),
                    contract(2, "item_exchange", true),
                    contract(3, "auction", false),
                ],
                2,
            ),
            "/contracts/public/1/?page=2" => list(
                vec![
                    contract(4, "courier", false),
                    contract(5, "item_exchange", false),
                ],
                2,
            ),
            "/contracts/public/2/?page=1" => list(vec![contract(6, "barter", false)], 1),
            "/contracts/public/items/1/?page=1" => (
                200,
                items_headers,
                r#"[{"type_id":34,"quantity":5,"is_included":true},
                    {"type_id":35,"quantity":1,"is_included":false}]"#
                    .to_string(),
            ),
            "/contracts/public/items/5/?page=1" => (204, items_headers, String::new()),
            // A body with an escape sequence and a C1 control in it.
            _ => (
                404,
                Vec::new(),
                "{\"error\":\"\u{1b}[2Jnot \u{9b}31mfound\"}".to_string(),
            ),
        }
    }

    async fn output(args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let mut out = String::new();
        run(&args, &mut out)
            .await
            .map_err(|error| error.to_string())?;
        Ok(out)
    }

    /// Whether the text has a control character other than a line break.
    fn has_controls(text: &str) -> bool {
        text.chars().any(|c| c.is_control() && c != '\n')
    }

    #[tokio::test]
    async fn regions_are_counted_against_the_given_server() {
        let (base, server) = serve(market).await;
        let text = output(&["--base-url", &base, "1", "2"]).await.unwrap();
        server.abort();
        for line in [
            "1: 2 pages, 5 contracts",
            "  by type: item_exchange 3, auction 1, courier 1",
            "  item exchanges not for a corporation: 2; their items would cost 4 tokens at 2 a \
             request",
            "2: 1 pages, 1 contracts",
            "  by type: unknown 1",
            "All 2 regions: 3 pages, 6 contracts",
            "  by type: item_exchange 3, auction 1, courier 1, unknown 1",
            "The contract pages spent 6 tokens by ESI's count, over 3 responses",
            "Headers of the first response of GET /contracts/public/{region_id}/, status 200:",
            "  x-ratelimit-group: contract-list",
            "  expires: Tue, 08 Dec 2026 10:05:00 GMT",
            "  x-note: a\u{fffd}31mb",
        ] {
            assert!(text.lines().any(|seen| seen == line), "{line:?} in\n{text}");
        }
        assert!(text.lines().any(|seen| seen.starts_with("  x-pages: ")));
        assert!(!text.contains("Items of"), "{text}");
        assert!(!has_controls(&text), "{text:?}");
    }

    #[tokio::test]
    async fn items_are_fetched_for_the_first_open_item_exchanges() {
        let (base, server) = serve(market).await;
        let text = output(&["--base-url", &base, "--items", "5", "1"])
            .await
            .unwrap();
        server.abort();
        for line in [
            "Items of 2 of 2 item exchanges not for a corporation:",
            "  contract 1: 1000.50 ISK; 2 lines, 6 units, 1 asked for, 0 blueprint copies",
            "  contract 5: 1000.50 ISK; gone (ESI answered 204)",
            "The item requests spent 4 tokens by ESI's count, over 2 responses",
            "  x-ratelimit-group: contract-items",
        ] {
            assert!(text.lines().any(|seen| seen == line), "{line:?} in\n{text}");
        }
        assert!(
            text.contains(
                "Headers of the first response of GET /contracts/public/items/{contract_id}/"
            ),
            "{text}"
        );
    }

    #[tokio::test]
    async fn a_region_that_fails_is_named_and_the_others_counted() {
        let (base, server) = serve(market).await;
        let text = output(&["--base-url", &base, "1", "3"]).await.unwrap();
        server.abort();
        assert!(
            text.contains(
                "3: the first page failed: ESI error (status 404): \
                 {\"error\":\"\u{fffd}[2Jnot \u{fffd}31mfound\"}"
            ),
            "{text}"
        );
        assert!(!has_controls(&text), "{text:?}");
        assert!(text.contains("1: 2 pages, 5 contracts"), "{text}");
        assert!(
            text.contains("1 regions failed on their first page"),
            "{text}"
        );
    }

    #[tokio::test]
    async fn wrong_arguments_are_refused_before_any_request() {
        let refused =
            |args: &'static [&'static str]| async move { output(args).await.unwrap_err() };
        assert!(refused(&[]).await.contains("no region named"));
        assert!(
            refused(&["--items", "2", "1", "2"])
                .await
                .contains("one region")
        );
        assert!(
            refused(&["--items", "2", "all"])
                .await
                .contains("one region")
        );
        assert!(
            refused(&["--items", "x", "1"])
                .await
                .contains("whole number")
        );
        assert!(
            refused(&["--verbose", "1"])
                .await
                .contains("unknown option")
        );
        assert!(output(&["--help"]).await.unwrap().starts_with("usage:"));
        let empty =
            std::env::temp_dir().join(format!("eve_trader_count_contracts_{}", std::process::id()));
        let empty = empty.to_str().unwrap().to_string();
        let args: Vec<String> = ["--data-dir", &empty, "The Forge"]
            .iter()
            .map(|arg| arg.to_string())
            .collect();
        let error = run(&args, &mut String::new()).await.unwrap_err();
        assert!(error.to_string().contains("no static data in"), "{error}");
    }
}
