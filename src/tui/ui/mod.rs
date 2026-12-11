//! Drawing the view. Nothing here changes the state: `draw` returns how it was laid out.

mod characters;
mod details;
mod forms;
mod order;
mod popups;
mod presets;
mod progress;
mod table;
mod text;

// Native only: crossterm's key codes.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

/// The help's keys, which the browser's key layer is tested against (`tui::keys`).
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(super) use popups::KEYS as HELP_KEYS;

use super::app::{App, Job, Layout, Listing, Overlay, Pane};
use super::form::{Form, FormKind};
use super::row::{Results, Row, State};
use crate::deals::SortKey;
use crate::deals::steady::BidFilter;
use crate::esi::{Budget, ClientStats, ErrorLimit};
use crate::format::{age, format_number, short};
use crate::market::contracts::with_found;
use crate::options::{Field, Settings};
use crate::static_data::StaticData;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout as Split, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use text::{cut, distinct, pad_end, tail, width_of, wrap, wrap_parts};

pub(super) const MIN_WIDTH: u16 = 80;

/// The filters need this much, with room for a note and a mistake under them.
pub(super) const MIN_HEIGHT: u16 = 24;

/// What is drawn and is not part of the state.
pub(super) struct Info<'a> {
    pub statics: &'a StaticData,
    pub stats: &'a ClientStats,
    /// What is left of the group that order requests belong to.
    pub orders_budget: Option<Budget>,
    /// What the order requests said of ESI's older error limit.
    pub orders_error_limit: ErrorLimit,
    /// In unix seconds.
    pub now: i64,
    /// Whether this is the browser page, which has no quit (ADR 0027): its help and footer leave
    /// quitting out. The views give [`IN_PAGE`]; tests give either.
    pub page: bool,
}

/// Whether this build is the browser page, computed once for [`Info::page`].
pub(super) const IN_PAGE: bool = cfg!(target_arch = "wasm32");

/// A row of text in one style.
type Styled = (String, Style);

pub(super) fn draw(frame: &mut Frame, app: &App, info: &Info) -> Layout {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let text = format!(
            "The terminal is too small: {}x{}. {MIN_WIDTH}x{MIN_HEIGHT} is needed.",
            area.width, area.height
        );
        let rows = wrap(&text, usize::from(area.width), 0);
        let lines: Vec<Line> = rows.into_iter().map(Line::from).collect();
        frame.render_widget(Paragraph::new(lines), area);
        return Layout::default();
    }
    let [body, footer] = Split::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(area);
    let mut layout = Layout::default();
    // A dialog from the space menu is drawn over the list, which the whole form replaces.
    let dialog = app.form.as_ref().is_some_and(Form::is_part);
    if app.shows_progress() {
        progress::draw(frame, body, app, info);
    } else if app.form.is_some() && !dialog {
        forms::draw(frame, body, app);
    } else if let Some(results) = &app.results {
        layout = results_screen(frame, body, app, results, info);
    }
    if dialog {
        forms::dialog(frame, body, app);
    }
    draw_footer(frame, footer, app, info.page);
    match &app.overlay {
        Overlay::None | Overlay::Find(_) => {}
        Overlay::Help => {
            layout.popup =
                popups::help(frame, body, app.popup_scroll, info.page, app.offers_presets)
        }
        Overlay::Warnings => layout.popup = popups::warnings(frame, body, app),
        Overlay::Order(_) => layout.popup = order::draw(frame, body, app, info.now),
        Overlay::PresetName(typed) => presets::name(frame, body, typed),
        Overlay::Overwrite(name) => presets::overwrite(frame, body, name),
        Overlay::Presets(selected) => layout.popup = presets::list(frame, body, app, *selected),
        Overlay::Characters => {
            if let Some(dialog) = &app.dialog {
                layout.popup = characters::draw(frame, body, dialog);
            }
        }
        Overlay::Menu(menu) => popups::menu(frame, body, menu, app.offers_presets),
    }
    layout
}

/// The settings, the age of the data, the warnings, the table, and the details of what is selected.
fn results_screen(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    results: &Results,
    info: &Info,
) -> Layout {
    let width = usize::from(area.width);
    let mut head = vec![(cut(&places(&results.settings), width), Style::new().bold())];
    head.push((cut(&limits(&results.settings), width), Style::new()));
    head.push((cut(&search_line(results, info.now), width), Style::new()));
    let bids = bids(&results.options.params.bids);
    if !bids.is_empty() {
        head.push((cut(&format!("Bids: {bids}"), width), Style::new().cyan()));
    }
    if let Some(text) = &app.background {
        let text = with_found(text, app.found);
        head.push((cut(&text, width), Style::new().cyan()));
    }
    if let Some(line) = warning_line(results, width) {
        head.push((line, Style::new().red().bold()));
    }
    // A short table leaves its room to the details.
    let rows = app.count().max(3) + 2;
    let left = usize::from(area.height) - head.len();
    let table = rows.min((left * 9).div_ceil(20)).max(5);
    let [top, middle, bottom] = Split::vertical([
        Constraint::Length(head.len() as u16),
        Constraint::Length(table as u16),
        Constraint::Min(0),
    ])
    .areas(area);
    paragraph(frame, top, head);
    let table = table::draw(frame, middle, app, results, info.now);
    let details = details::draw(frame, bottom, app, info.now);
    Layout {
        table,
        details,
        popup: (0, 0),
    }
}

fn paragraph(frame: &mut Frame, area: Rect, lines: Vec<Styled>) {
    let lines: Vec<Line> = lines
        .into_iter()
        .map(|(text, style)| Line::styled(text, style))
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// A block with a title on a line above, highlighted when it has the focus.
fn pane(title: String, focused: bool) -> Block<'static> {
    let style = match focused {
        true => Style::new().yellow(),
        false => Style::new().dark_gray(),
    };
    Block::new()
        .borders(Borders::TOP)
        .border_style(style)
        .title(format!(" {title} "))
}

fn set<'a>(settings: &'a Settings, field: Field, default: &'a str) -> &'a str {
    settings.get(field).unwrap_or(default)
}

fn places(settings: &Settings) -> String {
    let get = |field, default| set(settings, field, default);
    let jumps = settings
        .get(Field::MaxJumps)
        .map_or(String::new(), |jumps| format!(", at most {jumps} jumps"));
    let structures = match settings.has(Field::Structures) {
        true => ", with structures",
        false => "",
    };
    let market = match settings.flag(Field::Market) {
        false => ", without the market",
        true => "",
    };
    let contracts = match settings.has(Field::Contracts) {
        true => ", with contracts",
        false => "",
    };
    let assets = match settings.has(Field::Assets) {
        true => ", with assets",
        false => "",
    };
    format!(
        "{} ({}) to {} ({}), route {}{jumps}{structures}{market}{contracts}{assets}",
        get(Field::From, "any"),
        get(Field::FromSecurity, "0.5.."),
        get(Field::To, "any"),
        get(Field::ToSecurity, "0.5.."),
        get(Field::RouteSecurity, "0.5"),
    )
}

fn limits(settings: &Settings) -> String {
    let get = |field, default| set(settings, field, default);
    let limit = |field, name: &str| {
        let text = settings.get(field);
        text.map_or(String::new(), |text| format!(", {name} {text}"))
    };
    format!(
        "{} m3{}{}{}{}, min profit {}{}{}, accounting {}",
        get(Field::Cargo, "?"),
        limit(Field::Budget, "budget"),
        limit(Field::Collateral, "collateral"),
        limit(Field::ExtraCost, "extra"),
        limit(Field::ExtraCostPerJump, "extra/jump"),
        get(Field::MinProfit, "1M"),
        limit(Field::MinRoi, "min ROI"),
        limit(Field::MinItemRoi, "min item ROI"),
        get(Field::Accounting, "0"),
    )
}

/// The age of the data, how much was found, and whether something is hidden.
fn search_line(results: &Results, now: i64) -> String {
    let data = match results.taken {
        Some((oldest, newest)) if age(now - oldest) == age(now - newest) => {
            format!("Data {} old", age(now - oldest))
        }
        Some((oldest, newest)) => {
            format!("Data {} to {} old", age(now - newest), age(now - oldest))
        }
        None => "Data of unknown age".to_string(),
    };
    let hidden = match results.options.params.hide_flagged {
        true => ", flagged items hidden",
        false => "",
    };
    format!(
        "{data}, {} deals of {} pairs{hidden}",
        results.rows.len(),
        format_number(results.pairs as f64, 0)
    )
}

/// What is asked of the bids.
fn bids(filter: &BidFilter) -> String {
    let mut parts = Vec::new();
    if filter.skip > 0 {
        parts.push(format!("{} best skipped", filter.skip));
    }
    if filter.min_bids > 0 {
        parts.push(format!("at least {}", filter.min_bids));
    }
    if filter.min_volume > 0 {
        let units = format_number(filter.min_volume as f64, 0);
        parts.push(format!("at least {units} units"));
    }
    if let Some(most) = filter.max_spread {
        parts.push(format!("spread at most {most}%"));
    }
    if let Some(least) = filter.min_imbalance {
        parts.push(format!("imbalance at least {least}%"));
    }
    parts.join(", ")
}

/// One line for all the warnings, which `w` shows in full.
fn warning_line(results: &Results, width: usize) -> Option<String> {
    let first = results.warnings.first()?;
    let count = match results.warnings.len() {
        1 => "1 warning (w)".to_string(),
        count => format!("{count} warnings (w)"),
    };
    let failed = match results.failed_books {
        0 => String::new(),
        failed => format!(
            ", {failed} of {} books failed or are incomplete",
            results.books
        ),
    };
    Some(cut(&format!("{count}{failed}: {first}"), width))
}

pub(super) fn sort_name(sort: SortKey) -> &'static str {
    match sort {
        SortKey::ProfitPerJump => "profit per jump",
        SortKey::Profit => "profit",
        SortKey::Roi => "ROI",
        SortKey::ProfitPerM3 => "profit per m3",
    }
}

fn security(tenths: i32) -> String {
    format!("{:.1}", f64::from(tenths) / 10.0)
}

/// One line of the footer: the keys, each with the words that say what it does.
struct Footer {
    pairs: Vec<(&'static str, &'static str)>,
    /// What stands between two pairs.
    gap: &'static str,
}

impl Footer {
    #[cfg(all(test, not(target_arch = "wasm32")))]
    /// The line as text, `key words` for each pair.
    fn text(&self) -> String {
        let pairs: Vec<String> = self
            .pairs
            .iter()
            .map(|(key, words)| format!("{key} {words}"))
            .collect();
        pairs.join(self.gap)
    }

    /// The line as spans: each key yellow, the words and what stands between the pairs in the
    /// default style, cut to `width` with the styles of what is left.
    fn spans(&self, width: usize) -> Vec<Span<'static>> {
        let mut spans = Vec::new();
        for (at, (key, words)) in self.pairs.iter().enumerate() {
            if at > 0 {
                spans.push(Span::raw(self.gap));
            }
            spans.push(Span::styled(*key, Style::new().yellow()));
            spans.push(Span::raw(format!(" {words}")));
        }
        text::cut_spans(spans, width)
    }
}

/// A line whose pairs are one space apart, as the lists' are.
fn dense(pairs: &[(&'static str, &'static str)]) -> Footer {
    Footer {
        pairs: pairs.to_vec(),
        gap: " ",
    }
}

/// A line whose pairs are two spaces apart.
fn spread(pairs: &[(&'static str, &'static str)]) -> Footer {
    Footer {
        pairs: pairs.to_vec(),
        gap: "  ",
    }
}

/// `line` with its quit `quit`, which the page (`page`) leaves out (ADR 0027).
fn quits(page: bool, mut line: Footer, quit: (&'static str, &'static str)) -> Footer {
    if !page {
        line.pairs.push(quit);
    }
    line
}

/// `line` without the pair of `g`, which the page leaves out: it has no login yet (ADR 0032).
fn waypoints(page: bool, mut line: Footer) -> Footer {
    if page {
        line.pairs.retain(|(key, _)| *key != popups::G);
    }
    line
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App, page: bool) {
    let width = usize::from(area.width);
    let status = match (&app.overlay, app.job, &app.status) {
        (Overlay::Find(text), _, _) => {
            (format!("/{}_", tail(text, width - 2)), Style::new().bold())
        }
        (_, Some(Job::Recheck | Job::Interest | Job::Favorite), Some((text, false))) => {
            let (done, total) = app.rechecking;
            (format!("{text}, {done} of {total} in"), Style::new().cyan())
        }
        (_, _, Some((text, true))) => (text.clone(), Style::new().red()),
        (_, _, Some((text, false))) => (text.clone(), Style::new().cyan()),
        (_, _, None) => (String::new(), Style::new()),
    };
    let lines = vec![
        Line::styled(cut(&status.0, width), status.1),
        Line::from(footer_line(app, page).spans(width)),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

/// The text of the line the footer shows (`footer_line`).
#[cfg(all(test, not(target_arch = "wasm32")))]
fn footer_keys(app: &App, page: bool) -> String {
    footer_line(app, page).text()
}

/// The line the footer shows for what the view is doing. In the page (`page`) none of it quits.
fn footer_line(app: &App, page: bool) -> Footer {
    const MOVE: (&str, &str) = ("Tab, Up, Down", "move");
    let form = |runs: (&'static str, &'static str), esc: (&'static str, &'static str)| {
        spread(&[MOVE, runs, ("Ctrl-U", "clears"), esc])
    };
    // The filters form's line. A view that does not offer presets (ADR 0033), as the page does not,
    // has no keys for them. Where it does they take the room of "Up, Down", which Tab stands for,
    // and, in the opening form, of the quit's "or Ctrl-C", so that the line is not wider than 80
    // columns.
    let filters = |runs: (&'static str, &'static str)| match app.offers_presets {
        false => spread(&[MOVE, runs, ("Ctrl-U", "clears")]),
        true => spread(&[
            ("Tab", "move"),
            runs,
            ("Ctrl-U", "clears"),
            ("Ctrl-S", "save"),
            ("Ctrl-O", "load"),
        ]),
    };
    match (&app.overlay, &app.form, app.job) {
        (Overlay::Find(_), _, _) => {
            spread(&[("Enter", "looks"), ("Esc", "closes"), ("Ctrl-U", "clears")])
        }
        (Overlay::Help | Overlay::Warnings, _, _) => {
            spread(&[("Up, Down, PgUp, PgDn", "scroll"), ("any other", "closes")])
        }
        (Overlay::Order(_), _, _) => spread(&[
            ("c", "sends the lines, without prices"),
            ("Up, Down, PgUp, PgDn", "scroll"),
            ("any other", "closes"),
        ]),
        (Overlay::PresetName(_), _, _) => {
            spread(&[("Enter", "saves"), ("Esc", "cancels"), ("Ctrl-U", "clears")])
        }
        (Overlay::Overwrite(_), _, _) => {
            spread(&[("y", "overwrites"), ("n or Esc", "keeps the old one")])
        }
        (Overlay::Presets(_), _, _) => spread(&[
            ("Up, Down", "move"),
            ("Enter", "loads"),
            ("d", "deletes"),
            ("Esc", "closes"),
        ]),
        (Overlay::Menu(menu), _, _) if menu.search.is_some() => spread(&[
            ("type", "narrows"),
            ("Up, Down", "select"),
            ("Enter", "opens"),
            ("Tab", "back"),
            ("Esc", "leaves"),
        ]),
        (Overlay::Menu(menu), _, _) => {
            let mut pairs = vec![("a letter", "goes on")];
            if menu.level.has_whole() {
                pairs.push(("Space", "opens this level"));
            }
            match menu.at_top() {
                true => pairs.extend([("/", "searches"), ("Tab/Backspace", "close")]),
                false => pairs.push(("Tab/Backspace", "up a level")),
            }
            pairs.push(("Esc", "leaves"));
            spread(&pairs)
        }
        (Overlay::Characters, _, _) => spread(&[
            ("Up, Down", "select"),
            ("g, Enter", "set the route or ask again"),
            ("G", "set it anyway"),
            ("Esc", "close"),
        ]),
        (_, _, Some(Job::Scan | Job::Extend)) => {
            quits(page, spread(&[("Esc", "stops")]), ("q", "quits"))
        }
        (_, Some(dialog), _) if dialog.is_part() => {
            let mut pairs = Vec::new();
            if dialog.fields().len() > 1 {
                pairs.push(("Tab", "next field"));
            }
            if dialog.can_go_back() {
                pairs.push(("Tab", "back"));
            }
            pairs.push(match dialog.focus.is_flag() {
                true => ("Space", "toggles"),
                false => ("Ctrl-U", "clears"),
            });
            pairs.extend([("Enter", "applies and searches"), ("Esc", "discards")]);
            spread(&pairs)
        }
        (_, Some(form_state), _) => match (form_state.kind, app.results.is_some()) {
            (FormKind::Filters, false) => quits(page, filters(("Enter", "runs")), ("Esc", "quits")),
            (FormKind::Filters, true) => {
                let mut line = filters(("Enter", "runs"));
                line.pairs.push(("Esc", "closes"));
                line
            }
            (FormKind::Display, _) => form(("Enter", "searches"), ("Esc", "closes")),
        },
        (_, None, Some(Job::Recheck)) => quits(
            page,
            spread(&[("Esc", "stops the re-check")]),
            ("q", "quits"),
        ),
        (_, None, Some(Job::Interest | Job::Favorite)) => {
            quits(page, spread(&[("Esc", "stops the fetch")]), ("q", "quits"))
        }
        // The lists' lines have no quit: `spc menu` took its room, and the help lists `q`. With `g`
        // and the menu the lists' lines are no wider than 80 columns: `check` is `chk`.
        _ if app.listing == Listing::Favorites => waypoints(
            page,
            dense(&[
                ("M", "deals"),
                ("Enter", "list"),
                ("r", "chk"),
                ("e", "order"),
                (popups::G, "go"),
                ("c/C", "name"),
                ("d/m", "del"),
                ("K/J", "move"),
                ("spc", "menu"),
                ("?", "help"),
            ]),
        ),
        _ => waypoints(
            page,
            dense(&[
                ("f", "filter"),
                ("v", "bids"),
                ("u", "scan"),
                ("r", "chk"),
                ("i", "items"),
                ("b", "both"),
                ("m/M", "fav"),
                ("e", "order"),
                (popups::G, "go"),
                ("spc", "menu"),
                ("?", "help"),
            ]),
        ),
    }
}
