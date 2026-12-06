//! The eve_trader view as a web page (ADR 0027). Built for wasm32 with trunk (README.md, "The
//! page"); the page fetches the static data from `data/` beside it and then runs the same view as
//! the terminal.

#[cfg(target_arch = "wasm32")]
mod page;

#[cfg(target_arch = "wasm32")]
fn main() {
    page::main();
}

/// A native build has no page to run, so it says how to build one instead.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    eprintln!(
        "eve_trader_web is a web page: build it for wasm32 with trunk, as README.md describes \
         under \"The page\"."
    );
    std::process::ExitCode::FAILURE
}
