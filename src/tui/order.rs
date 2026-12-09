//! A deal's items as lines that the game's multibuy window imports, and how they get to the
//! clipboard.

use super::app::App;
use super::clipboard;
use super::row::{Row, State};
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

/// What the order leaves out, when the deal has contracts: multibuy cannot buy a contract, so its
/// items are in the details and not among the lines (ADR 0030).
pub fn left_out(row: &Row) -> Option<String> {
    let text = match row.deal.lots.len() {
        0 => return None,
        1 => "1 contract is left out: multibuy cannot buy one. The details list it".to_string(),
        count => format!(
            "{count} contracts are left out: multibuy cannot buy one. The details list them"
        ),
    };
    Some(text)
}

/// What is said after sending, with what the order left out where it left something.
pub fn with_left_out(sent: String, row: &Row) -> String {
    match left_out(row) {
        Some(left) => format!("{sent}. {left}"),
        None => sent,
    }
}

/// Why a deal is not exported.
pub fn refusal(row: &Row) -> Option<&'static str> {
    let Some(lost) = row.lost() else {
        return only_contracts(row).then_some(ONLY_CONTRACTS);
    };
    match lost.state {
        State::Filtered => {
            Some("Not exported: in a re-check your filters left it out. Its figures are older")
        }
        _ => Some("Not exported: a re-check found it gone, and its figures are from before it"),
    }
}

/// What is said of a deal with no market goods: there is nothing to put on the clipboard.
const ONLY_CONTRACTS: &str =
    "Not exported: the deal has only contracts, which multibuy cannot buy. The details list them";

/// Whether the deal has contracts and no market goods, so that there are no lines to export.
fn only_contracts(row: &Row) -> bool {
    row.deal.lines.is_empty() && !row.deal.lots.is_empty()
}

/// Sends the lines of the selected deal to the clipboard, through the terminal that `out` writes
/// to, or in the browser through the page's clipboard. Neither says at once whether they arrive.
pub fn send(out: &mut impl Write, app: &mut App) {
    let Some(row) = app.selected_row() else {
        return;
    };
    // An empty sequence would clear the clipboard of most terminals.
    if row.deal.lines.is_empty() {
        app.said_of_order(ONLY_CONTRACTS.to_string(), true);
        return;
    }
    let lines = match row.deal.lines.len() {
        1 => "1 line".to_string(),
        count => format!("{count} lines"),
    };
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
