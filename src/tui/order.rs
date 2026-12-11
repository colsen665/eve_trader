//! A deal's items as lines that the game's multibuy window imports, and how they get to the
//! clipboard.

use super::app::App;
use super::clipboard;
use super::row::{Row, State};
use crate::format::plural;
use std::io::Write;

/// An item's name, never cut. A control character would break the line it is on, or be obeyed by
/// the terminal. No name in the static data has one.
pub fn name(name: &str) -> String {
    crate::format::printable(name)
}

/// The line of every item: its name, a tab, and its units, each ended by a line break.
pub fn text(row: &Row) -> String {
    let lines = row.items.iter().zip(&row.deal.lines);
    lines
        .map(|(item, line)| format!("{}\t{}\n", name(item), line.units))
        .collect()
}

/// What the order leaves out, when the deal has contracts or a character's assets: multibuy cannot
/// buy a contract, and the assets are held, not for sale, so their items are in the details and
/// not among the lines (ADR 0030, ADR 0037).
pub fn left_out(row: &Row) -> Option<String> {
    let lots = row.deal.lots.len();
    let assets = row
        .deal
        .assets
        .as_ref()
        .map_or(0, |assets| assets.lines.len());
    let nouns = [(lots, "contract"), (assets, "asset")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, noun)| plural(count, noun))
        .collect::<Vec<_>>()
        .join(" and ");
    let (verb, them) = match lots + assets {
        0 => return None,
        1 => ("is", "it"),
        _ => ("are", "them"),
    };
    let why = match (lots > 0, assets > 0) {
        (true, false) => "multibuy cannot buy one",
        (false, true) => "multibuy cannot buy what a character holds",
        _ => "multibuy cannot buy them",
    };
    Some(format!(
        "{nouns} {verb} left out: {why}. The details list {them}"
    ))
}

/// What is said after sending, with what the order left out where it left something.
pub fn with_left_out(sent: String, row: &Row) -> String {
    match left_out(row) {
        Some(left) => format!("{sent}. {left}"),
        None => sent,
    }
}

/// Why a deal is not exported.
pub fn refusal(row: &Row) -> Option<String> {
    let Some(lost) = row.lost() else {
        return only_others(row);
    };
    let why = match lost.state {
        State::Filtered => {
            "Not exported: in a re-check your filters left it out. Its figures are older"
        }
        _ => "Not exported: a re-check found it gone, and its figures are from before it",
    };
    Some(why.to_string())
}

/// What is said of a deal with no market goods, only contracts, assets, or both: there is nothing
/// to put on the clipboard.
fn only_others(row: &Row) -> Option<String> {
    if !row.deal.lines.is_empty() {
        return None;
    }
    let what = match (!row.deal.lots.is_empty(), row.deal.assets.is_some()) {
        (true, false) => "contracts",
        (false, true) => "assets",
        (true, true) => "contracts and assets",
        (false, false) => return None,
    };
    Some(format!(
        "Not exported: the deal has only {what}, which multibuy cannot buy. The details list them"
    ))
}

/// Sends the lines of the selected deal to the clipboard, through the terminal that `out` writes
/// to, or in the browser through the page's clipboard. Neither says at once whether they arrive.
pub fn send(out: &mut impl Write, app: &mut App) {
    let Some(row) = app.selected_row() else {
        return;
    };
    // An empty sequence would clear the clipboard of most terminals.
    if row.deal.lines.is_empty() {
        let said = only_others(row).unwrap_or_else(|| "Not exported: the deal has no lines".into());
        app.said_of_order(said, true);
        return;
    }
    let lines = plural(row.deal.lines.len(), "line");
    let (said, problem) = match clipboard::copy(out, text(row)) {
        Ok(()) => {
            let sent = clipboard::sent_lines(&lines, clipboard::IN_BROWSER);
            (with_left_out(sent, row), false)
        }
        Err(why) => (why, true),
    };
    app.said_of_order(said, problem);
}

// Native only: crossterm's backend.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
