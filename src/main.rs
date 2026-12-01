use eve_trader::cli::{self, Args};
use eve_trader::engine::{Engine, NOTHING_MATCHES, Step};
use eve_trader::esi::cache::Cache;
use eve_trader::esi::{Freshness, LogSink, unix_now};
use eve_trader::format::format_number;
use eve_trader::graph::Graph;
use eve_trader::market::fetch::{Progress, scan};
use eve_trader::market::query::Ends;
use eve_trader::market::snapshot::Snapshot;
use eve_trader::options::{Options, Settings};
use eve_trader::report::Report;
use eve_trader::tui;
use eve_trader::{EsiClient, EsiConfig, Paths, StaticData};
use std::io::IsTerminal;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[tokio::main]
async fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(errors) => {
            for error in errors {
                eprintln!("error: {error}");
            }
            eprintln!("See eve_trader --help");
            return ExitCode::from(2);
        }
    };
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), String> {
    if args.has("--help") {
        print!("{}", cli::help());
        return Ok(());
    }
    if args.has("--version") {
        println!("eve_trader {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let paths = Paths::discover()
        .ok_or("the operating system reports no home directory")?
        .with_cache_override(args.value("--cache-dir"));
    if args.has("--verbose") {
        eprintln!("cache:  {}", paths.cache.display());
        eprintln!("data:   {}", paths.data.display());
        eprintln!("config: {}", paths.config.display());
    }
    let cache = Cache::new(&paths.cache);
    if args.has("--clear-cache") {
        let count = cache.clear().map_err(|error| error.to_string())?;
        println!("Deleted {count} cached responses");
        return Ok(());
    }
    let opens_view = !["--report", "--scan-stats", "--update-static"]
        .into_iter()
        .any(|option| args.has(option));
    if opens_view && !std::io::stdout().is_terminal() {
        return Err("the view needs a terminal. Use --report to print the deals".to_string());
    }
    cache.prune();

    let loaded = if args.has("--update-static") {
        None
    } else {
        StaticData::load(&paths.data)
    };
    let statics = match loaded {
        Some(statics) => statics,
        None => {
            eprintln!("Downloading the static data, about 100 MB");
            StaticData::download(&paths.data)
                .await
                .map_err(|error| error.to_string())?
        }
    };
    if args.has("--report") {
        return report(&args, &paths, statics).await;
    }
    if args.has("--scan-stats") {
        return scan_stats(&args, &paths, &statics).await;
    }
    if opens_view {
        options(&args, &statics, false)?;
        return tui::run(
            statics,
            config(&args, &paths)?,
            &paths,
            Settings::from_args(&args),
        )
        .await
        .map_err(|error| error.to_string());
    }
    let counts = statics.counts();
    println!(
        "{} regions, {} systems, {} gates, {} NPC stations, {} market items",
        counts.regions, counts.systems, counts.gates, counts.stations, counts.items
    );
    Ok(())
}

fn options(args: &Args, statics: &StaticData, needs_cargo: bool) -> Result<Options, String> {
    Options::read(args, statics, needs_cargo).map_err(|errors| errors.join("\n       "))
}

fn config(args: &Args, paths: &Paths) -> Result<EsiConfig, String> {
    let defaults = EsiConfig::default();
    Ok(EsiConfig {
        cache_dir: Some(paths.cache.clone()),
        expire: args.has("--expire"),
        cache_grace: Duration::from_secs(60 * args.whole("--cache-minutes", 0)?.unwrap_or(0)),
        max_inflight: args
            .whole("--max-inflight", 1)?
            .map_or(defaults.max_inflight, |count| count.min(64) as usize),
        log: args
            .has("--verbose")
            .then(|| Arc::new(|line: String| eprintln!("{line}")) as LogSink),
        ..defaults
    })
}

/// Prints how a scan goes, with `line`.
fn print_progress(statics: &StaticData, progress: &Progress, line: fn(String)) {
    match progress {
        Progress::Planned {
            pages,
            tokens,
            budget,
        } => {
            let left = budget.as_ref().map_or_else(String::new, |budget| {
                format!(
                    ", of {} left",
                    format_number(f64::from(budget.remaining), 0)
                )
            });
            line(format!("{pages} more pages, at most {tokens} tokens{left}"));
            if progress.exceeds_budget() {
                line("That is more than is left, so the scan waits for budget partway".to_string());
            }
        }
        Progress::Again {
            region,
            side,
            pages,
        } => line(format!(
            "{} {}: {pages} pages are from an older snapshot, fetching them again",
            statics.region_name(*region).unwrap_or("?"),
            side.as_str()
        )),
        Progress::Counting { .. } | Progress::Fetching { .. } => {}
    }
}

async fn report(args: &Args, paths: &Paths, statics: StaticData) -> Result<(), String> {
    let options = options(args, &statics, true)?;
    let client = Arc::new(EsiClient::new(config(args, paths)?));
    let engine = Engine::new(statics, client, &paths.data);
    let plan = engine.plan(&options.query, options.params.bids.needs_asks())?;
    let loaded = engine
        .load(options.query, plan, Freshness::Cached, |step| {
            if let Step::Scan(progress) = step {
                print_progress(&engine.statics, &progress, |line| eprintln!("{line}"));
            }
        })
        .await;
    if let Some(error) = &loaded.averages_error {
        eprintln!("warning: {error}");
    }
    let now = unix_now();
    let started = Instant::now();
    let found = engine.search(&loaded, &options.params, now);
    eprintln!(
        "{} pairs could be profitable, {} filled, in {:.2} s\n",
        format_number(found.pairs as f64, 0),
        format_number(found.filled as f64, 0),
        started.elapsed().as_secs_f64()
    );
    if let Err(error) = engine.fetch_names(&found.deals).await {
        eprintln!("warning: station names could not be fetched: {error}");
    }
    let names = engine.names.lock().map_err(|error| error.to_string())?;
    let report = Report {
        found: &found,
        options: &options,
        books: &loaded.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now,
    };
    print!("{}", report.text());
    Ok(())
}

async fn scan_stats(args: &Args, paths: &Paths, statics: &StaticData) -> Result<(), String> {
    let options = options(args, statics, false)?;
    let query = options.query;
    let client = Arc::new(EsiClient::new(config(args, paths)?));
    let graph = Graph::new(statics);
    let ends = Ends::find(&query, &graph, statics);
    let wanted = ends.books(&graph, options.params.bids.needs_asks());
    println!(
        "{} source systems, {} destination systems, {} region books",
        ends.sources.len(),
        ends.destinations.len(),
        wanted.len()
    );
    if wanted.is_empty() {
        return Err(NOTHING_MATCHES.to_string());
    }
    let started = Instant::now();
    let books = scan(&client, &wanted, Freshness::Cached, |progress| {
        print_progress(statics, &progress, |line| println!("{line}"));
    })
    .await;
    let fetched = started.elapsed();
    let started = Instant::now();
    let snapshot = Snapshot::new(&books, query.structures, statics);
    let grouped = started.elapsed();
    let (sells, buys) = snapshot.counts();
    let count = |number: usize| format_number(number as f64, 0);
    println!(
        "{} sell and {} buy orders kept, {} types on both sides, {} in structures left out",
        count(sells),
        count(buys),
        count(snapshot.types_on_both_sides()),
        count(snapshot.left_out.structures)
    );
    println!(
        "{} orders of {} types the static data does not list",
        count(snapshot.left_out.of_unknown_types),
        count(snapshot.left_out.unknown_types.len())
    );
    let pages: u32 = books.iter().map(|book| book.pages).sum();
    let mixed = books.iter().filter(|book| book.mixed).count();
    println!(
        "{pages} pages in {} books, {mixed} of them from mixed snapshots",
        books.len()
    );
    for book in books.iter().filter(|book| !book.failed.is_empty()) {
        println!(
            "{} {} is incomplete: {} pages failed, the first with {}",
            statics.region_name(book.region).unwrap_or("?"),
            book.side.as_str(),
            book.failed.len(),
            book.failed[0].1
        );
    }
    let stats = client.stats();
    println!(
        "{} fetched, {} not modified, {} from disk, {} retries, {} errors, {} tokens, {:.0} MB",
        stats.fetched,
        stats.not_modified,
        stats.cache_hits,
        stats.retries,
        stats.errors,
        stats.tokens,
        stats.bytes as f64 / 1e6
    );
    println!(
        "fetched in {:.1} s, grouped in {:.2} s",
        fetched.as_secs_f64(),
        grouped.as_secs_f64()
    );
    Ok(())
}
