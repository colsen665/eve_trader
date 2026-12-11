//! The table of deals.

use super::*;

/// Below this many columns each, station names would be cut to about their system, so the system is
/// shown instead. The details have the names in full.
const STATION_WIDTH: usize = 24;

const NAMES: [&str; 9] = [
    "jumps", "sec", "m3", "cost", "profit", "/jump", "ROI", "flags", "age",
];

/// The figures of a row, in the order of the columns. The cost is the goods' and the extra cost
/// (ADR 0034). A favorite's row without a deal has no cost, and so no ROI. Its age is from the
/// file, which may have any, so it saturates.
pub(super) fn figures(row: &Row, now: i64) -> [String; 9] {
    let deal = &row.deal;
    let (cost, roi) = match row.has_deal() {
        true => (short(deal.total_cost()), percent(deal.roi() * 100.0)),
        false => ("?".to_string(), "?".to_string()),
    };
    [
        deal.jumps.to_string(),
        row.lowest_security().map_or("?".to_string(), security),
        short(deal.volume),
        cost,
        short(deal.profit),
        short(deal.per_jump()),
        roi,
        deal.letters(),
        deal.as_of
            .map_or("?".to_string(), |at| age(now.saturating_sub(at))),
    ]
}

/// A percentage, with a letter when it is too long for a column.
fn percent(value: f64) -> String {
    match value < 999.95 {
        true => format!("{value:.1}%"),
        false => format!("{}%", short(value)),
    }
}

/// Draws the table of the list on screen, the search's or the favorites (ADR 0031), and returns
/// how many rows fit.
pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App, results: &Results, now: i64) -> usize {
    let favorites = app.listing == Listing::Favorites;
    let order = match app.reversed {
        true => ", worst of them first",
        false => "",
    };
    let sort = sort_name(results.options.params.sort);
    let count = app.count();
    let shown = (app.selected + 1).min(count);
    let title = match (favorites, count) {
        (true, 0) => "Favorites".to_string(),
        (true, count) => format!("Favorites, {shown} of {count}"),
        (false, 0) => "Deals".to_string(),
        (false, count) => format!("Deals by {sort}{order}, {shown} of {count}"),
    };
    let block = pane(title, app.focus == Pane::Deals);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if count == 0 {
        let width = usize::from(inner.width);
        let lines = match favorites {
            true => wrap(NO_FAVORITES, width, 0)
                .into_iter()
                .map(|row| (row, Style::new()))
                .collect(),
            false => nothing(results, width),
        };
        paragraph(frame, inner, lines);
        return 0;
    }

    let visible = usize::from(inner.height).saturating_sub(1).max(1);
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
    // Two marks and a space, the two places, and a space before every figure.
    let taken = 3 + 1 + widths.iter().map(|width| width + 1).sum::<usize>();
    let places = usize::from(inner.width).saturating_sub(taken);
    let to_width = places / 2;
    let from_width = places - to_width;
    let stations = to_width >= STATION_WIDTH;
    let line = |mark: &str, from: &str, to: &str, cells: &[String; 9]| {
        let mut text = format!("{mark:<3}{from:<from_width$} {to:<to_width$}");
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
            // Purple where no other colour says something (ADR 0030).
            _ if !row.deal.lots.is_empty() => Style::new().magenta(),
            // Cyan for a deal of a character's assets where nothing else colours it, and a
            // contract's purple wins where it has both (ADR 0037, proposed).
            _ if row.deal.assets.is_some() => Style::new().cyan(),
            _ => Style::new(),
        };
        // In the favorites, one that a search found gone, and one it did not cover (ADR 0031).
        let kept = favorites.then(|| app.favorites.get(position)).flatten();
        if kept.is_some_and(|favorite| favorite.gone) {
            style = Style::new().red().crossed_out();
        }
        if position == app.selected {
            style = style.reversed();
        }
        let first = match kept {
            Some(favorite) if !app.is_covered(favorite) => NOT_COVERED,
            _ => mark(row),
        };
        let favorite = app
            .favorites
            .contains(row.deal.from.location, row.deal.to.location);
        let marks = format!("{first}{}", if favorite { '+' } else { ' ' });
        let text = line(&marks, &froms[position], &tos[position], cells);
        lines.push((text, style));
    }
    paragraph(frame, inner, lines);
    visible
}

/// The mark of a favorite that the last search did not cover, and that `r` did not fetch the books
/// of since (ADR 0031).
pub(super) const NOT_COVERED: &str = "?";

/// What the favorites show when there are none.
const NO_FAVORITES: &str = "There are no favorites. m in the search's list marks the selected deal's \
                            two stations, and M goes back to it";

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

/// What a re-check made of a row, which is the mark before that of a favorite.
fn mark(row: &Row) -> &'static str {
    match row.state() {
        None => " ",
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
