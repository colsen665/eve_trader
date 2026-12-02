//! The name of a station of the selected deal, sent to the clipboard as it is to be pasted in the
//! game's search.

use super::app::{App, End};
use super::order;
use super::row::Row;
use crate::esi::markets::FIRST_STRUCTURE_ID;
use crossterm::clipboard::CopyToClipboard;
use crossterm::execute;
use std::io::Write;

/// What the station at an end is called in what is said.
fn called(end: End) -> &'static str {
    match end {
        End::From => "source",
        End::To => "destination",
    }
}

/// The whole name of the station at `end`, with no line break, or why there is none to send. A
/// control character becomes U+FFFD, as in the lines of an order.
pub fn text(row: &Row, end: End) -> Result<String, String> {
    let (name, named, location) = match end {
        End::From => (&row.from, row.from_named, row.deal.from.location),
        End::To => (&row.to, row.to_named, row.deal.to.location),
    };
    let called = called(end);
    match (named, location >= FIRST_STRUCTURE_ID) {
        (true, _) => Ok(order::name(name)),
        (false, true) => Err(format!(
            "Nothing sent: the {called} is a structure, and its name is not known"
        )),
        (false, false) => Err(format!(
            "Nothing sent: the {called} station's name is not known yet"
        )),
    }
}

/// Sends the name of the selected deal's station at `end` to the clipboard, through the terminal
/// that `out` writes to, and says so in the footer. The terminal answers nothing, so whether it
/// arrives is not known.
pub fn send(out: &mut impl Write, app: &mut App, end: End) {
    let Some(row) = app.selected_row() else {
        return;
    };
    let said = match text(row, end) {
        Err(why) => (why, true),
        Ok(name) => match execute!(out, CopyToClipboard::to_clipboard_from(name)) {
            Ok(()) => (
                format!(
                    "Sent the {} station's name to the clipboard; the terminal may block it",
                    called(end)
                ),
                false,
            ),
            Err(error) => (
                format!("The terminal could not be written to: {error}"),
                true,
            ),
        },
    };
    app.status = Some(said);
}

#[cfg(test)]
mod tests;
