//! What opens over the results: the help and the warnings.

use super::*;
use crate::deals::flags::LEGEND;

/// The keys of the list and their help. A test holds them to the keys the view handles.
pub(in crate::tui) const KEYS: &[(&str, &str)] = &[
    (
        "f",
        "filters: what is fetched and carried. The same places are searched in memory",
    ),
    (
        "v",
        "bids a cargo may count on, and how many deals are listed",
    ),
    ("u", "scan everything again"),
    (
        "r",
        "re-check the selected deal: fetch only its items, and show what changed",
    ),
    (
        "b",
        "both ways: From becomes the selected deal's destination system and then its source, and To \
         the source and then the destination. It scans from the cache, or searches memory as f does. \
         b again, while From and To are still what it set, puts the earlier ones back",
    ),
    (
        "i",
        "fetch only the items of interest of the hold, each alone or its whole region where that \
         costs fewer tokens, and search again in memory",
    ),
    (
        "e",
        "the selected deal's items as lines to import in multibuy. There, c sends them to the \
         clipboard",
    ),
    (
        "c, C",
        "send the name of the selected deal's source station to the clipboard, and C that of its \
         destination",
    ),
    ("Esc", "stop a scan, a re-check, or i"),
    ("/", "look for a station, system, or item"),
    (
        "s",
        "next sort: profit per jump, profit, ROI, profit per m3. Searches again in memory",
    ),
    ("S", "turn the list round"),
    (
        "F",
        "leave flagged orders and items out of every cargo, or let them in again",
    ),
    ("n, N", "next match, and the one before"),
    ("w", "the warnings in full"),
    ("Tab, Shift-Tab", "to the other pane"),
    ("Up, Down, j, k", "move in the pane"),
    ("PgUp, PgDn", "move a page"),
    ("Home, End", "go to the first or the last row of the pane"),
    ("?", "this help"),
    // The page has no quit (ADR 0027): `listed` leaves this row out there.
    (QUIT, "quit"),
];

/// The help's key column for the quit row.
const QUIT: &str = "q, Ctrl-C";

/// The rows of the help: in the page (`page`), which has no quit (ADR 0027), without the quit row.
pub(super) fn listed(page: bool) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    KEYS.iter()
        .filter(move |(keys, _)| !(page && *keys == QUIT))
}

const MARKS: &str = "Before a deal, after a re-check: = nothing changed, ~ nothing changed in the items that could \
     be re-checked and some could not, * it changed, - it no longer meets the minimums, f it is still profitable and your filters leave it out, x it is gone, ! nothing could be fetched. f and x \
     stay until a re-check can fetch something.";

const COLUMNS: &str = "sec is the lowest security of the route, its ends included. age is that of the oldest orders \
     a deal uses. A cargo is filled greedily, so it is not guaranteed to be the best mix.";

const INTEREST: &str = "An item marked i in the details is of interest: one of the 100 that earned the most per jump \
     alone in the hold, in the scans so far of holds between the same two powers of 2 in m3, such as 32,768 to \
     65,535. A scan scores them again where it fetched, and scores halve every 7 days. Only a scan finds new ones.";

pub(super) fn help(frame: &mut Frame, area: Rect, scroll: usize, page: bool) -> (usize, usize) {
    let width = usize::from(area.width) - 2;
    let mut lines: Vec<Styled> = Vec::new();
    for (key, text) in listed(page) {
        let rows = wrap(text, width - 16, 0).into_iter().enumerate();
        lines.extend(rows.map(|(index, row)| {
            let key = if index == 0 { key } else { "" };
            (format!("{key:<16}{row}"), Style::new())
        }));
    }
    for text in [MARKS, COLUMNS, INTEREST, &format!("Flags: {LEGEND}")] {
        lines.push((String::new(), Style::new()));
        let rows = wrap(text, width, 0);
        lines.extend(rows.into_iter().map(|row| (row, Style::new())));
    }
    popup(frame, area, "Help", lines, scroll)
}

pub(super) fn warnings(frame: &mut Frame, area: Rect, app: &App) -> (usize, usize) {
    let width = usize::from(area.width) - 2;
    let none = Vec::new();
    let warnings = app.results.as_ref().map_or(&none, |it| &it.warnings);
    let mut lines: Vec<Styled> = warnings
        .iter()
        .flat_map(|warning| wrap(warning, width, 2))
        .map(|row| (row, Style::new().red()))
        .collect();
    if lines.is_empty() {
        lines.push(("There are no warnings".to_string(), Style::new()));
    }
    if !app.log.is_empty() {
        lines.push((String::new(), Style::new()));
        lines.push(("Log".to_string(), Style::new().bold()));
        let log = app.log.iter().flat_map(|line| wrap(line, width, 2));
        lines.extend(log.map(|row| (row, Style::new().dark_gray())));
    }
    popup(frame, area, "Warnings", lines, app.popup_scroll)
}

/// Draws a popup and returns how many rows it has and how many are on screen.
fn popup(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    lines: Vec<Styled>,
    scroll: usize,
) -> (usize, usize) {
    let rows = lines.len();
    let visible = usize::from(area.height) - 2;
    let scroll = scroll.min(rows.saturating_sub(visible));
    let title = match rows > visible {
        true => format!(
            " {title}, rows {} to {} of {rows} ",
            scroll + 1,
            scroll + visible
        ),
        false => format!(" {title} "),
    };
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    paragraph(
        frame,
        inner,
        lines.into_iter().skip(scroll).take(visible).collect(),
    );
    (rows, visible)
}
