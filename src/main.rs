use eve_trader::cli::{self, Args};
use eve_trader::esi::cache::Cache;
use eve_trader::{Paths, StaticData};
use std::process::ExitCode;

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
    let counts = statics.counts();
    println!(
        "{} regions, {} systems, {} gates, {} NPC stations, {} market items",
        counts.regions, counts.systems, counts.gates, counts.stations, counts.items
    );
    Ok(())
}
