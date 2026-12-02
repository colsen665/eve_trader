//! The table of deals.

use super::*;

/// Below this many columns each, station names would be cut to about their system, so the system is
/// shown instead. The details have the names in full.
const STATION_WIDTH: usize = 24;

const NAMES: [&str; 9] = [
    "jumps", "sec", "m3", "cost", "profit", "/jump", "ROI", "flags", "age",
];

/// The figures of a row, in the order of the columns.
pub(super) fn figures(row: &Row, now: i64) -> [String; 9] {
    let deal = &row.deal;
    [
        deal.jumps.to_string(),
        row.lowest_security().map_or("?".to_string(), security),
        short(deal.volume),
        short(deal.cost),
        short(deal.profit),
        short(deal.per_jump()),
        percent(deal.roi() * 100.0),
        deal.flags.letters(),
        deal.as_of.map_or("?".to_string(), |at| age(now - at)),
    ]
}

/// A percentage, with a letter when it is too long for a column.
fn percent(value: f64) -> String {
    match value < 999.95 {
        true => format!("{value:.1}%"),
        false => format!("{}%", short(value)),
    }
}

/// Draws the table and returns how many deals fit.
pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App, results: &Results, now: i64) -> usize {
    let order = match app.reversed {
        true => ", worst of them first",
        false => "",
    };
    let sort = sort_name(results.options.params.sort);
    let title = match results.rows.len() {
        0 => "Deals".to_string(),
        count => format!(
            "Deals by {sort}{order}, {} of {count}",
            (app.selected + 1).min(count)
        ),
    };
    let block = pane(title, app.focus == Pane::Deals);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if results.rows.is_empty() {
        let lines = nothing(results, usize::from(inner.width));
        paragraph(frame, inner, lines);
        return 0;
    }

    let visible = usize::from(inner.height).saturating_sub(1).max(1);
    let count = results.rows.len();
    let first = app
        .selected
        .saturating_sub(visible / 2)
        .min(count.saturating_sub(visible));
    // Widths are those of the whole list, so scrolling does not move the columns.
    let cells: Vec<[String; 9]> = (0..count)
        .filter_map(|position| app.row_at(position))
        .map(|row| figures(row, now))
        .collect();
    let widths: [usize; 9] = std::array::from_fn(|column| {
        let widest = cells.iter().map(|row| row[column].chars().count()).max();
        widest.unwrap_or(0).max(NAMES[column].len())
    });
    // A mark, the two places, and a space before every figure.
    let taken = 2 + 1 + widths.iter().map(|width| width + 1).sum::<usize>();
    let places = usize::from(inner.width).saturating_sub(taken);
    let to_width = places / 2;
    let from_width = places - to_width;
    let stations = to_width >= STATION_WIDTH;
    let line = |mark: &str, from: &str, to: &str, cells: &[String; 9]| {
        let mut text = format!("{mark:<2}{from:<from_width$} {to:<to_width$}");
        for (cell, width) in cells.iter().zip(widths) {
            text.push_str(&format!(" {cell:>width$}"));
        }
        text
    };
    let (from, to) = match stations {
        true => ("from", "to"),
        false => ("from sys", "to sys"),
    };
    let froms = column(app, count, from_width, |row| match stations {
        true => &row.from,
        false => &row.from_system,
    });
    let tos = column(app, count, to_width, |row| match stations {
        true => &row.to,
        false => &row.to_system,
    });
    let header = line("", from, to, &NAMES.map(str::to_string));
    let mut lines = vec![(header, Style::new().bold())];
    for (position, cells) in cells.iter().enumerate().skip(first).take(visible) {
        let Some(row) = app.row_at(position) else {
            continue;
        };
        let mut style = match row.state() {
            Some(State::Gone) => Style::new().dark_gray().crossed_out(),
            Some(State::Filtered) => Style::new().yellow().crossed_out(),
            Some(State::BelowMinimum) => Style::new().red(),
            _ => Style::new(),
        };
        if position == app.selected {
            style = style.reversed();
        }
        let text = line(mark(row), &froms[position], &tos[position], cells);
        lines.push((text, style));
    }
    paragraph(frame, inner, lines);
    visible
}

/// A name of every row, cut to a width.
fn column<'a>(
    app: &'a App,
    count: usize,
    width: usize,
    name: impl Fn(&'a Row) -> &'a str,
) -> Vec<String> {
    let rows = (0..count).filter_map(|position| app.row_at(position));
    let names: Vec<&str> = rows.map(name).collect();
    distinct(&names, width)
}

/// What a re-check made of a row.
fn mark(row: &Row) -> &'static str {
    match row.state() {
        None => "",
        Some(State::Same) => "=",
        Some(State::Partly) => "~",
        Some(State::Changed) => "*",
        Some(State::BelowMinimum) => "-",
        Some(State::Filtered) => "f",
        Some(State::Gone) => "x",
        Some(State::Failed) => "!",
    }
}

/// Why the list is empty. A market that could not be read must not look like one without deals.
fn nothing(results: &Results, width: usize) -> Vec<Styled> {
    let mut lines = Vec::new();
    if results.failed_books > 0 {
        let text = format!(
            "{} of {} books could not be fetched in full, so deals may be missing here. \
             w shows what failed, and u scans again.",
            results.failed_books, results.books
        );
        let rows = wrap(&text, width, 0);
        lines.extend(rows.into_iter().map(|row| (row, Style::new().red().bold())));
    }
    let text = "No deal meets the limits, minimums, and filters in what was fetched.";
    lines.push((text.to_string(), Style::new()));
    lines
}
