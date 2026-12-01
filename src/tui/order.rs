//! A deal's items as lines that the game's multibuy window imports, and how they get to the
//! clipboard.

use super::app::App;
use super::row::{Row, State};
use crossterm::clipboard::CopyToClipboard;
use crossterm::execute;
use std::io::Write;

/// An item's name, never cut. A control character would break the line it is on, or be obeyed by
/// the terminal. No name in the static data has one.
pub fn name(name: &str) -> String {
    name.replace(char::is_control, "\u{fffd}")
}

/// The line of every item: its name, a tab, and its units, each ended by a line break.
pub fn text(row: &Row) -> String {
    let lines = row.items.iter().zip(&row.deal.lines);
    lines
        .map(|(item, line)| format!("{}\t{}\n", name(item), line.units))
        .collect()
}

/// Why a deal is not exported.
pub fn refusal(row: &Row) -> Option<&'static str> {
    match row.lost()?.state {
        State::Filtered => {
            Some("Not exported: in a re-check your filters left it out. Its figures are older")
        }
        _ => Some("Not exported: a re-check found it gone, and its figures are from before it"),
    }
}

/// Sends the lines of the selected deal to the clipboard, through the terminal that `out` writes
/// to. The terminal answers nothing, so whether they arrive is not known.
pub fn send(out: &mut impl Write, app: &mut App) {
    let Some(row) = app.selected_row() else {
        return;
    };
    let lines = match row.deal.lines.len() {
        1 => "1 line".to_string(),
        count => format!("{count} lines"),
    };
    let (said, problem) = match execute!(out, CopyToClipboard::to_clipboard_from(text(row))) {
        Ok(()) => (
            format!("Sent {lines} to the clipboard through the terminal, which may block it"),
            false,
        ),
        Err(error) => (
            format!("The terminal could not be written to: {error}"),
            true,
        ),
    };
    app.said_of_order(said, problem);
}

#[cfg(test)]
mod tests;
