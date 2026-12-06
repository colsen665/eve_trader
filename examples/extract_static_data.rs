//! Extracts the static data that a build without filesystem or download access, such as the web
//! page, needs from the EVE Online static data archive.
//!
//! Usage: `cargo run --example extract_static_data -- <out-dir>`
//!
//! Downloads the archive (about 100 MB) and writes `static_data.json`, the file that the program
//! keeps in its data directory, into `<out-dir>`. The page fetches it and passes its text to
//! `StaticData::from_text`. Compression is left to the server that serves it.

use eve_trader::StaticData;
use std::path::PathBuf;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(dir), None) = (args.next(), args.next()) else {
        eprintln!("usage: extract_static_data <out-dir>");
        return ExitCode::FAILURE;
    };
    match StaticData::extract_to(&PathBuf::from(dir)).await {
        Ok(file) => {
            let size = std::fs::metadata(&file).map_or(0, |meta| meta.len());
            println!("wrote {} ({size} bytes)", file.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
