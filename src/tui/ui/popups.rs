//! What opens over the results: the help and the warnings.

use super::*;
use crate::deals::flags::LEGEND;
use crate::tui::menu;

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
        ADD,
        "add the contracts the fetch between scans has found since the scan, as the line above \
         the list counts them, and search again in memory. Not in the page, which has no such fetch",
    ),
    (
        "r",
        "re-check the selected deal: fetch only its items, and show what changed. For a deal with a \
         character's assets, it reads that character's assets again as well",
    ),
    (
        "b",
        "both ways: From becomes the selected deal's destination system and then its source, and To \
         the source and then the destination. It scans from the cache, or searches memory as f does. \
         b again, while From and To are still what it set, puts the earlier ones back",
    ),
    (
        "m",
        "mark the selected deal's two stations as a favorite, or take the mark off. A + before a \
         deal says they are marked. They are kept between runs",
    ),
    (
        "M",
        "the favorites in place of this list, and M again comes back: a row each, in their order, \
         with the deal the last search found between its two stations, struck out in red where it \
         found none, until it is removed. One the last search did not cover is marked ? and keeps \
         what was seen last; r fetches the books it lacks and finds its deal. There, Tab, e, r, c, \
         C, /, n, N and the moves do as here; m and d remove it; K and J move it up and down; Enter \
         selects its deal in this list where it has one; f, v, u, s, S, F, b and i come back to \
         this list and do what they do here",
    ),
    (
        G,
        "set the autopilot's waypoints for a character that --login logged in: the selected \
         deal's source station, clearing the other waypoints, then its destination. In the \
         favorites, each favorite's source and destination in their order, a station that repeats \
         the one before it left out. It opens a dialog of the characters, each with its jumps to \
         the first waypoint by the shortest route and through 0.5.. only, and whether it is in \
         game; one that is not is dimmed. There, Up and Down select; g or Enter sets the route for \
         the character and closes the dialog, or, on a dimmed one, asks ESI again; G sets it \
         whatever ESI says; Esc closes it and sends nothing. Without a login it says how to log \
         in. Esc stops the waypoints being set. Not in the page",
    ),
    (
        "i",
        "fetch only the items of interest of the hold, each alone or its whole region where that \
         costs fewer tokens, and search again in memory",
    ),
    (
        "e",
        "the selected deal's items as lines to import in multibuy, which leaves out contracts and a \
         character's assets. There, c sends them to the clipboard",
    ),
    (
        "c, C",
        "send the name of the selected deal's source station to the clipboard, and C that of its \
         destination",
    ),
    ("Esc", "stop a scan, a re-check, i, or r on a favorite"),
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
    // The page has no quit (ADR 0027): `listed` leaves this row out there. The row of the menu
    // is last, and the rows of its tree follow it (`help`), which explain it.
    (QUIT, "quit"),
    ("Space", "open menu >"),
];

/// The help's key column for the quit row.
const QUIT: &str = "q, Ctrl-C";

/// The help's key column for the row of `a`, which the page leaves out.
const ADD: &str = "a";

/// The help's key column for the row of `g`, which the page leaves out: it has no login yet (ADR
/// 0032).
pub(super) const G: &str = "g";

/// The rows of the help: in the page (`page`), which has no quit (ADR 0027), no fetch between
/// scans (ADR 0030) and no login (ADR 0032), without the quit row and the rows of `a` and `g`.
pub(super) fn listed(page: bool) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    KEYS.iter()
        .filter(move |(keys, _)| !(page && (*keys == QUIT || *keys == ADD || *keys == G)))
}

const MARKS: &str = "Before a deal, after a re-check: = nothing changed, ~ nothing changed in the items that could \
     be re-checked and some could not, * it changed, - it no longer meets the minimums, f it is still profitable and your filters leave it out, x it is gone, ! nothing could be fetched. f and x \
     stay until a re-check can fetch something. A + after that mark says the deal's two stations are a favorite. \
     In the favorites, ? in its place says the last search did not cover the favorite's two stations.";

const COLUMNS: &str = "sec is the lowest security of the route, its ends included. age is that of the oldest orders \
     a deal uses. A cargo is filled greedily, so it is not guaranteed to be the best mix.";

const INTEREST: &str = "An item marked i in the details is of interest: one of the 100 that earned the most per jump \
     alone in the hold, in the scans so far of holds between the same two powers of 2 in m3, such as 32,768 to \
     65,535. A scan scores them again where it fetched, and scores halve every 7 days. Only a scan finds new ones.";

// Where the view offers presets (ADR 0033): the page does not, and `help` leaves it out there.
const PRESETS: &str = "In the filters (f), Ctrl-S asks for a name and saves the form's fields as typed, and asks \
     before it overwrites a preset of that name. Ctrl-O lists the presets in the order saved: Enter \
     types the selected one into the form, which Enter then runs, d deletes it, and Esc closes the \
     list. The bids (v) are not part of a preset. --preset NAME starts with one.";

/// CCP's notice, as the README's section *EVE Online* has it: the last paragraphs of the help.
pub(super) const NOTICE: [&str; 2] = [
    "\u{a9} 2014 CCP hf. All rights reserved. \"EVE\", \"EVE Online\", \"CCP\", and all related logos and \
     images are trademarks or registered trademarks of CCP hf.",
    "eve_trader is not made by, affiliated with, or endorsed by CCP hf.",
];

pub(super) fn help(
    frame: &mut Frame,
    area: Rect,
    scroll: usize,
    page: bool,
    presets: bool,
) -> (usize, usize) {
    let width = usize::from(area.width) - 2;
    let mut lines: Vec<Styled> = Vec::new();
    let mut rows_of = |key: &str, text: &str| {
        let rows = wrap(text, width - 16, 0).into_iter().enumerate();
        lines.extend(rows.map(|(index, row)| {
            let key = if index == 0 { key } else { "" };
            (format!("{key:<16}{row}"), Style::new())
        }));
    };
    for (key, text) in listed(page) {
        rows_of(key, text);
    }
    for (path, text) in tree_rows(presets) {
        rows_of(&path, &text);
    }
    rows_of("Space /", SEARCH);
    let presets = presets.then_some(PRESETS);
    let flags = format!("Flags: {LEGEND}");
    let paragraphs = [MARKS, COLUMNS, INTEREST]
        .into_iter()
        .chain(presets)
        .chain([flags.as_str()])
        .chain(NOTICE);
    for text in paragraphs {
        lines.push((String::new(), Style::new()));
        let rows = wrap(text, width, 0);
        lines.extend(rows.into_iter().map(|row| (row, Style::new())));
    }
    popup(frame, area, "Help", lines, scroll)
}

/// The help's row for the search of the menu's tree. In a field of a form Space is typed, so the
/// menu is reached from the lists only.
const SEARCH: &str = "search: type to list the actions of the tree whose path holds what is typed, \
     parts split at spaces and in order, and Up and Down select one, which Enter opens as its letters \
     would. In a level, Tab and Backspace go up one level and at the top close the menu, and Esc \
     leaves it. In a field of a form Space is typed";

/// The rows of the help for the menu's tree: for each level below the top, the letters that reach
/// it and what it holds. Where the view has no presets (the page), no `p`.
fn tree_rows(presets: bool) -> Vec<(String, String)> {
    menu::levels(presets)
        .into_iter()
        .filter(|(path, _)| !path.is_empty())
        .map(|(path, level)| {
            let items: Vec<String> = level
                .items(presets)
                .map(|item| format!("{} {}", item.key, item.label))
                .collect();
            let whole = level
                .whole_text()
                .map_or(String::new(), |text| format!(" Space {text}."));
            let text = format!("{}:{whole} {}", level.name, items.join(", "));
            (menu::path_text(&path), text)
        })
        .collect()
}

/// The key popup of the space menu (ADR 0036): what Space does at the level reached and each of
/// its keys with what it opens, and what was said of the last key if the level did not have it,
/// over the middle of `area`. With a search begun, its popup instead.
pub(super) fn menu(frame: &mut Frame, area: Rect, menu: &menu::Menu, presets: bool) {
    if menu.search.is_some() {
        return search(frame, area, menu, presets);
    }
    let level = menu.level;
    let mut lines: Vec<Styled> = Vec::new();
    if let Some(text) = level.whole_text() {
        lines.push((format!("Space {text}"), Style::new().bold()));
    }
    for item in level.items(presets) {
        let below = match item.then {
            menu::Then::Down(_) => " >",
            menu::Then::Do(_) => "",
        };
        lines.push((format!("{} {}{below}", item.key, item.label), Style::new()));
    }
    if menu.at_top() {
        lines.push(("/ search".to_string(), Style::new()));
    }
    if let Some(said) = &menu.said {
        lines.push((said.clone(), Style::new().red()));
    }
    lines.push(("Esc leaves the menu".to_string(), Style::new().dark_gray()));
    let title = menu::path_text(&menu.path);
    let widest = lines
        .iter()
        .map(|(text, _)| width_of(text))
        .max()
        .unwrap_or(0);
    let width = u16::try_from(widest.max(title.len()) + 4).unwrap_or(u16::MAX);
    popup(frame, centered(area, width, lines.len()), &title, lines, 0);
}

/// The popup of the menu's search: the query line, and below it the entries that match, the
/// selected one marked. Its size is that of the whole list, so that it does not change as the
/// query does; where the entries do not fit it scrolls to keep the selected one in view.
fn search(frame: &mut Frame, area: Rect, menu: &menu::Menu, presets: bool) {
    let Some(search) = &menu.search else {
        return;
    };
    let found = menu.found(presets);
    let all = menu::entries(presets);
    let widest = all.iter().map(|entry| width_of(&entry.text)).max();
    let width = u16::try_from(widest.unwrap_or(0) + 6).unwrap_or(u16::MAX);
    let place = centered(area, width.max(40), all.len() + 1);
    let inner = usize::from(place.width).saturating_sub(2);
    let mut lines: Vec<Styled> = vec![(
        cut(&format!("/ {}_", search.query), inner),
        Style::new().bold(),
    )];
    if found.is_empty() {
        let said = format!("Nothing matches '{}'", search.query);
        lines.push((cut(&said, inner), Style::new().red()));
    }
    let selected = search.selected.min(found.len().saturating_sub(1));
    let rows = found
        .iter()
        .enumerate()
        .map(|(at, entry)| match at == selected {
            true => (format!("> {}", entry.text), Style::new().yellow().bold()),
            false => (format!("  {}", entry.text), Style::new()),
        });
    // The query line stays; the entries scroll under it.
    let visible = rows_in(place).saturating_sub(1).max(1);
    lines.extend(
        rows.skip(keep_in_view(selected, visible))
            .map(|(text, style)| (cut(&text, inner), style)),
    );
    let title = match found.len() > visible {
        true => format!(" Space /, {} of {} ", selected + 1, found.len()),
        false => " Space / ".to_string(),
    };
    let inner = self::window(frame, place, title);
    paragraph(frame, inner, lines);
}

/// How many rows a list has inside the frame of `window`, at least one.
pub(super) fn rows_in(window: Rect) -> usize {
    usize::from(window.height).saturating_sub(2).max(1)
}

/// The first row of a list to show, of `visible` rows, so that the `selected` one stays in view.
pub(super) fn keep_in_view(selected: usize, visible: usize) -> usize {
    (selected + 1).saturating_sub(visible)
}

/// A window `width` columns wide and `rows` rows inside its frame, in the middle of `area`, or as
/// much of that as `area` has.
pub(super) fn centered(area: Rect, width: u16, rows: usize) -> Rect {
    let width = width.min(area.width);
    let height = u16::try_from(rows + 2).unwrap_or(u16::MAX).min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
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
pub(super) fn popup(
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
    let inner = window(frame, area, title);
    paragraph(
        frame,
        inner,
        lines.into_iter().skip(scroll).take(visible).collect(),
    );
    (rows, visible)
}

/// Clears `area` and draws a frame with `title` in it, and returns the room inside the frame.
pub(super) fn window(frame: &mut Frame, area: Rect, title: String) -> Rect {
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    inner
}
