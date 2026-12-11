use eve_trader::cli::{self, Args};
use eve_trader::engine::{Engine, Logins, NO_SOURCE, NOTHING_MATCHES, Step, spent_by, spent_text};
use eve_trader::esi::cache::Cache;
use eve_trader::esi::markets::{MarketOrder, Side};
use eve_trader::esi::{Freshness, LogSink, unix_now};
use eve_trader::format::{format_number, printable};
use eve_trader::graph::Graph;
use eve_trader::interest::{class, class_text};
use eve_trader::market::durations::Durations;
use eve_trader::market::fetch::{Progress, older_pages, scan};
use eve_trader::market::outage::Watch;
use eve_trader::market::query::Ends;
use eve_trader::market::snapshot::Snapshot;
use eve_trader::names::StationNames;
use eve_trader::options::{Options, Settings};
use eve_trader::presets::{self, Preset};
use eve_trader::report::Report;
use eve_trader::{EsiClient, EsiConfig, Paths, StaticData};
use eve_trader::{sso, tui};
use std::collections::{BTreeSet, HashMap};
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
    let asks_only = args.has("--help") || args.has("--version");
    if args.has("--interest") && !args.has("--report") && !asks_only {
        eprintln!("error: --interest is used with --report. In the view, i fetches them");
        eprintln!("See eve_trader --help");
        return ExitCode::from(2);
    }
    // Each takes no other option, the others included, but --verbose.
    let given = cli::names()
        .filter(|option| *option != "--verbose" && args.has(option))
        .count();
    let logins = ["--login", "--list", "--logout"];
    if logins.into_iter().any(|option| args.has(option)) && given > 1 && !asks_only {
        eprintln!("error: --login, --list and --logout are each used alone, or with --verbose");
        eprintln!("See eve_trader --help");
        return ExitCode::from(2);
    }
    let other = ["--scan-stats", "--update-static", "--clear-cache"];
    if args.has("--preset") && other.into_iter().any(|option| args.has(option)) && !asks_only {
        eprintln!("error: --preset is used with --report and in the view");
        eprintln!("See eve_trader --help");
        return ExitCode::from(2);
    }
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
    // Before the cache is pruned or anything is downloaded: they touch nothing but their files.
    if args.has("--login") || args.has("--list") || args.has("--logout") {
        let done = if args.has("--login") {
            sso::login(&paths).await
        } else if args.has("--list") {
            sso::list(&paths)
        } else {
            sso::logout(&paths, args.value("--logout"))
        };
        println!("{}", done.map_err(|error| error.to_string())?);
        return Ok(());
    }
    // Before anything is downloaded, so a wrong name is said at once.
    let preset = preset(&args, &paths)?;
    let cache = Cache::new(&paths.cache);
    if args.has("--clear-cache") {
        let count = cache.clear().await.map_err(|error| error.to_string())?;
        println!("Deleted {count} cached responses");
        return Ok(());
    }
    let opens_view = !["--report", "--scan-stats", "--update-static"]
        .into_iter()
        .any(|option| args.has(option));
    if opens_view && !std::io::stdout().is_terminal() {
        return Err("the view needs a terminal. Use --report to print the deals".to_string());
    }
    let _ = cache.prune().await;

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
        return report(&args, &paths, statics, preset).await;
    }
    if args.has("--scan-stats") {
        return scan_stats(&args, &paths, &statics).await;
    }
    if opens_view {
        options(&Settings::from_args(&args), &statics, false)?;
        let ran = tui::run(
            statics,
            config(&args, &paths)?,
            &paths,
            Settings::from_args(&args),
            preset,
        )
        .await;
        // A refresh still in flight would lose its new refresh token with the runtime.
        sso::finish_refreshes().await;
        return ran.map_err(|error| error.to_string());
    }
    let counts = statics.counts();
    println!(
        "{} regions, {} systems, {} gates, {} NPC stations, {} market items",
        counts.regions, counts.systems, counts.gates, counts.stations, counts.items
    );
    Ok(())
}

fn options(
    settings: &Settings,
    statics: &StaticData,
    needs_cargo: bool,
) -> Result<Options, String> {
    Options::read_settings(settings, statics, needs_cargo)
        .map_err(|errors| errors.join("\n       "))
}

/// The preset `--preset` names, or `None` where it is not given. A name that no preset has is an
/// error that names those there are, and says why where the file could not be used.
fn preset(args: &Args, paths: &Paths) -> Result<Option<Preset>, String> {
    let Some(name) = args.value("--preset") else {
        return Ok(None);
    };
    let kept = presets::load(&paths.config);
    let preset = presets::pick(&kept, name)?;
    if let Some(note) = kept.note {
        eprintln!("warning: {note}");
    }
    Ok(Some(preset))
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
            "{} {}: {}",
            statics.region_name(*region).unwrap_or("?"),
            side.as_str(),
            older_pages(*pages)
        )),
        Progress::Counting { .. } | Progress::Fetching { .. } => {}
    }
}

async fn report(
    args: &Args,
    paths: &Paths,
    statics: StaticData,
    preset: Option<Preset>,
) -> Result<(), String> {
    // The options given, over the preset's fields, over the defaults: a report has no saved settings.
    let settings = presets::starting(
        Settings::from_args(args),
        preset.as_ref(),
        &Settings::default(),
    );
    let options = options(&settings, &statics, true)?;
    if !options.has_source() {
        return Err(NO_SOURCE.to_string());
    }
    let client = Arc::new(EsiClient::new(config(args, paths)?));
    // The characters logged in, whose assets a scan with --assets reads (ADR 0037).
    let logins = Arc::new(eve_trader::sso::SavedLogins::new(paths.clone()));
    let engine = Engine::new(statics, client, &paths.data).with_logins(Logins::Saved(logins));
    let plan = engine.plan(&options.query, options.params.bids.needs_asks())?;
    let plan = plan.within(options.params.limits.budget);
    let note = engine.interest.lock().unwrap().note.clone();
    if let Some(note) = note {
        eprintln!("warning: {note}");
    }
    let interest = args.has("--interest");
    if interest && options.query.contracts {
        eprintln!("warning: --contracts does not apply with --interest: no contracts are fetched");
    }
    if interest && options.query.assets {
        eprintln!("warning: --assets does not apply with --interest: no assets are read");
    }
    let before = engine.order_tokens();
    let assets_before = engine.asset_tokens();
    let loaded = match interest {
        true => load_interest(&engine, &options, plan).await,
        false => engine
            .load(options.query.clone(), plan, Freshness::Cached, |step| {
                if let Step::Scan(progress) = step {
                    print_progress(&engine.statics, &progress, |line| eprintln!("{line}"));
                }
            })
            .await
            .map_err(|unavailable| unavailable.to_string()),
    };
    let job = match interest {
        true => "the items of interest",
        false => "the scan",
    };
    // Not after a plan that fetched nothing, such as one without items of interest.
    let spent = engine.order_tokens().since(before);
    if loaded.is_ok() || spent.responses > 0 {
        eprintln!("{}", spent_text(job, spent));
    }
    let loaded = loaded?;
    if let Some(error) = &loaded.averages_error {
        eprintln!("warning: {error}");
    }
    if let Some(contracts) = &loaded.contracts {
        eprintln!("{}", contracts.text());
        for warning in contracts.warnings() {
            eprintln!("warning: {warning}");
        }
    }
    if let Some(assets) = &loaded.assets {
        for line in assets.lines() {
            eprintln!("{line}");
        }
        let spent = engine.asset_tokens().since(assets_before);
        if spent.responses > 0 {
            eprintln!("{}", spent_by("The asset requests", spent));
        }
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
    drop(names);
    if !interest {
        let started = Instant::now();
        let (text, problem) = engine.rescore(&loaded, &options.params, unix_now());
        let warning = if problem { "warning: " } else { "" };
        eprintln!(
            "{warning}{text}, scored in {:.2} s",
            started.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

/// Fetches the items of interest of the hold, by item or by whole book, for `--interest`.
async fn load_interest(
    engine: &Engine,
    options: &Options,
    plan: eve_trader::engine::Plan,
) -> Result<eve_trader::engine::Loaded, String> {
    let books: BTreeSet<(i32, Side)> = plan.books.iter().copied().collect();
    let mut pages = HashMap::new();
    for &(region, side) in &books {
        if let Some(count) = engine.cached_pages(region, side).await {
            pages.insert((region, side), count);
        }
    }
    let pages_of = |region, side| pages.get(&(region, side)).copied();
    let (refresh, count) = engine.interest_plan(&options.params, &books, pages_of, unix_now());
    let holds = class_text(class(options.params.limits.cargo));
    if count == 0 {
        return Err(format!(
            "no items of interest are known for holds of {holds}. A scan scores them: --report \
             without --interest, or the view"
        ));
    }
    if refresh.is_empty() {
        return Err(format!(
            "none of the {count} items of interest for holds of {holds} paid in the regions asked \
             for"
        ));
    }
    let elsewhere = match refresh.elsewhere {
        0 => String::new(),
        other => format!(", {other} paid elsewhere"),
    };
    eprintln!(
        "{} of {count} items of interest for holds of {holds}{elsewhere}: {} listings and {} \
         region books, {} requests, at most {} tokens",
        refresh.items,
        refresh.listings.len(),
        refresh.books.len(),
        refresh.requests(),
        2 * refresh.requests()
    );
    let (loaded, problems) = engine
        .load_interest(
            options.query.clone(),
            plan,
            &refresh,
            Freshness::Cached,
            |_, _| (),
        )
        .await
        .map_err(|unavailable| unavailable.to_string())?;
    for problem in problems {
        eprintln!("warning: {problem}");
    }
    Ok(loaded)
}

async fn scan_stats(args: &Args, paths: &Paths, statics: &StaticData) -> Result<(), String> {
    let options = options(&Settings::from_args(args), statics, false)?;
    let query = options.query;
    if !options.params.market {
        eprintln!("warning: --no-market does not apply to --scan-stats: it searches nothing");
    }
    if query.contracts {
        eprintln!("warning: --contracts does not apply to --scan-stats: no contracts are fetched");
    }
    if query.assets {
        eprintln!("warning: --assets does not apply to --scan-stats: no assets are read");
    }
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
    let watch = Watch::new(wanted.len());
    let fetch = scan(&client, &wanted, Freshness::Cached, &watch, |progress| {
        print_progress(statics, &progress, |line| println!("{line}"));
    });
    let books = watch
        .run(fetch)
        .await
        .map_err(|unavailable| unavailable.to_string())?;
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
    // Counted over the books as downloaded, so nothing is filtered. A station's name is shown when
    // an earlier run has fetched it, else its system and ID.
    let station_names = StationNames::load(&paths.data);
    let durations = Durations::count(&books, statics);
    let type_name = |id: i32| statics.item(id).map_or("?", |item| &item.name).to_string();
    let place =
        |order: &MarketOrder| station_names.label(order.location_id, order.system_id, statics);
    for (title, side) in [(Side::Sell, &durations.sells), (Side::Buy, &durations.buys)] {
        for line in side.lines(title.as_str(), &type_name, &place) {
            println!("{line}");
        }
    }
    let pages: u32 = books.iter().map(|book| book.pages).sum();
    let mixed = books.iter().filter(|book| book.mixed).count();
    println!(
        "{pages} pages in {} books, {mixed} of them from mixed snapshots",
        books.len()
    );
    for book in books.iter().filter(|book| !book.failed.is_empty()) {
        println!(
            "{} {} is incomplete: {} pages failed, the first with {}",
            printable(statics.region_name(book.region).unwrap_or("?")),
            book.side.as_str(),
            book.failed.len(),
            printable(&book.failed[0].1)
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
