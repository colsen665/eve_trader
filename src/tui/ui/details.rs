//! The details of the selected deal.

use super::*;
use crate::deals::change::{Change, Figures};
use crate::favorites::Favorite;
use crate::tui::row::Checked;

const COLUMNS: [&str; 5] = ["units", "buy up to", "sell down to", "profit", "m3"];

/// Draws the details and returns how many rows they have and how many are on screen.
pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App, now: i64) -> (usize, usize) {
    let width = usize::from(area.width);
    let mut lines = match app.selected_favorite() {
        Some(favorite) => favorite_lines(app, favorite, width),
        None => Vec::new(),
    };
    if let Some(row) = app.selected_row() {
        lines.extend(self::lines(row, width, now));
    }
    let visible = usize::from(area.height).saturating_sub(1);
    let rows = lines.len();
    let scroll = app.detail_scroll.min(rows.saturating_sub(visible));
    let title = match rows > visible {
        true => format!(
            "Details, rows {} to {} of {rows}",
            scroll + 1,
            (scroll + visible).min(rows)
        ),
        false => "Details".to_string(),
    };
    let block = pane(title, app.focus == Pane::Details);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let shown = lines.into_iter().skip(scroll).take(visible).collect();
    paragraph(frame, inner, shown);
    (rows, visible)
}

/// What the details say first of a favorite that the last search did not cover, or found gone
/// (ADR 0031).
fn favorite_lines(app: &App, favorite: &Favorite, width: usize) -> Vec<Styled> {
    let text = match (app.is_covered(favorite), favorite.gone) {
        (false, _) => (
            "Not covered by the last search: its places, securities, jumps, or structures leave \
             these two stations out, or it lacks their books. What is below is from when they were \
             last seen. r fetches the books it lacks, whole, and finds the deal between them",
            Style::new().yellow().bold(),
        ),
        (true, true) => (
            "Gone: the last search that covered these two stations found no deal between them. \
             What is below is from before, and cannot be counted on now",
            Style::new().red().bold(),
        ),
        (true, false) => return Vec::new(),
    };
    let mut lines: Vec<Styled> = wrap(text.0, width, 0)
        .into_iter()
        .map(|row| (row, text.1))
        .collect();
    lines.push((String::new(), Style::new()));
    lines
}

/// Every row of the details. Nothing in them is cut.
pub(super) fn lines(row: &Row, width: usize, now: i64) -> Vec<Styled> {
    if !row.has_deal() {
        return figures_lines(row, width, now);
    }
    let plain = Style::new();
    let bold = Style::new().bold();
    let deal = &row.deal;
    let mut lines: Vec<Styled> = Vec::new();
    let mut add = |text: String, indent: usize, style: Style| {
        let rows = wrap(&text, width, indent);
        lines.extend(rows.into_iter().map(|row| (row, style)));
    };
    if let Some(checked) = &row.checked {
        for (text, style) in checked_entries(checked, now) {
            add(text, 2, style);
        }
        add(String::new(), 0, plain);
        if row.lost().is_some() {
            let text = "As it was before the re-check, and cannot be counted on now:";
            add(text.to_string(), 0, bold);
        }
    }
    add(format!("From {}", row.from), 5, bold);
    add(format!("To   {}", row.to), 5, bold);
    let security = row
        .lowest_security()
        .map_or("unknown".to_string(), security);
    let data = deal.as_of.map_or("of unknown age".to_string(), |at| {
        format!("{} old", age(now - at))
    });
    add(
        format!(
            "{} jumps, lowest security {security}, data {data}",
            deal.jumps
        ),
        2,
        plain,
    );
    add(
        format!(
            "Profit {} ({} per jump), cost {}, ROI {:.1}%, sells for {}, {} m3",
            short(deal.profit),
            short(deal.per_jump()),
            short(deal.total_cost()),
            deal.roi() * 100.0,
            short(deal.sale),
            format_number(deal.volume, 1)
        ),
        2,
        plain,
    );
    // The cost above is the goods' and the extra cost; each part has a line (ADR 0034).
    if let Some([goods, fixed, jumps]) = deal.cost_parts() {
        add(format!("Goods {}", short(goods)), 2, plain);
        add(format!("Fixed extra {}", short(fixed)), 2, plain);
        let text = format!(
            "Per-jump extra {} ({} jumps at {})",
            short(jumps),
            deal.jumps,
            short(deal.extra.per_jump)
        );
        add(text, 2, plain);
    }
    if let Some(tax) = &deal.own_tax {
        add(sentence(&tax.text()), 2, Style::new().yellow());
    }
    if deal.flags.any() {
        let text = format!("Flags {}: {}", deal.flags.letters(), flag_text(row));
        add(text, 2, Style::new().yellow());
    }
    add(String::new(), 0, plain);
    lines.extend(items(row, width));
    lines.extend(route(row, width));
    if !row.others.is_empty() {
        lines.push((String::new(), plain));
        lines.push(("Other delivery places, as of the search".to_string(), bold));
        for (name, other) in row.others.iter().zip(&deal.others) {
            let tax = other
                .own_tax
                .map_or_else(String::new, |tax| format!(", {}", tax.text()));
            let text = format!(
                "{name}, {} jumps, profit {}{tax}",
                other.jumps,
                short(other.profit)
            );
            let rows = wrap(&text, width, 2);
            lines.extend(rows.into_iter().map(|row| (row, plain)));
        }
    }
    lines
}

/// The route of a row, after an empty row.
fn route(row: &Row, width: usize) -> Vec<Styled> {
    let plain = Style::new();
    let mut lines = vec![
        (String::new(), plain),
        ("Route".to_string(), Style::new().bold()),
    ];
    let systems = row.route.iter().enumerate().map(|(index, (name, level))| {
        let arrow = if index == 0 { "" } else { "> " };
        format!("{arrow}{name} {}", super::security(*level))
    });
    let route = wrap_parts(systems, width, 2);
    lines.extend(route.into_iter().map(|row| (row, plain)));
    lines
}

/// The details of a favorite's row without a deal: its stations, the figures last seen, and the
/// route. Its age is from the file, which may have any, so it saturates.
fn figures_lines(row: &Row, width: usize, now: i64) -> Vec<Styled> {
    let deal = &row.deal;
    let bold = Style::new().bold();
    let seen = deal.as_of.map_or("at an unknown time".to_string(), |at| {
        format!("{} ago", age(now.saturating_sub(at)))
    });
    let security = row
        .lowest_security()
        .map_or("unknown".to_string(), security);
    let entries = [
        (format!("From {}", row.from), 5, bold),
        (format!("To   {}", row.to), 5, bold),
        (
            format!("{} jumps, lowest security {security}", deal.jumps),
            2,
            Style::new(),
        ),
        (
            format!(
                "Last seen {seen}: profit {} ({} per jump), {} m3. No deal between them is in \
                 memory, so there are no items",
                short(deal.profit),
                short(deal.per_jump()),
                format_number(deal.volume, 1)
            ),
            2,
            Style::new(),
        ),
    ];
    let mut lines: Vec<Styled> = Vec::new();
    for (text, indent, style) in entries {
        lines.extend(
            wrap(&text, width, indent)
                .into_iter()
                .map(|row| (row, style)),
        );
    }
    if !row.route.is_empty() {
        lines.extend(route(row, width));
    }
    lines
}

/// `text` with a capital at its start.
fn sentence(text: &str) -> String {
    let (first, rest) = text.split_at(text.chars().next().map_or(0, char::len_utf8));
    format!("{}{rest}", first.to_uppercase())
}

fn flag_text(row: &Row) -> String {
    let flags = row.deal.flags;
    [
        (flags.price, "a bid above 3 times the average price"),
        (flags.single, "a single buy order in the region"),
        (flags.new, "a buy order under an hour old"),
        (flags.structure, "a player structure"),
    ]
    .into_iter()
    .filter_map(|(set, text)| set.then_some(text))
    .collect::<Vec<_>>()
    .join(", ")
}

/// The items, one row each where the width allows it. Where it does not, each name has rows of its
/// own above its figures, so that no name is cut.
fn items(row: &Row, width: usize) -> Vec<Styled> {
    let figures: Vec<[String; 5]> = row
        .deal
        .lines
        .iter()
        .map(|line| {
            [
                format_number(line.units as f64, 0),
                format_number(line.highest_ask, 2),
                format_number(line.lowest_bid, 2),
                short(line.profit),
                format_number(line.volume, 1),
            ]
        })
        .collect();
    let widths: [usize; 5] = std::array::from_fn(|column| {
        let widest = figures.iter().map(|row| row[column].chars().count()).max();
        widest.unwrap_or(0).max(COLUMNS[column].len())
    });
    let cells = |cells: &[String; 5], flags: &str| {
        let mut text = String::new();
        for (cell, width) in cells.iter().zip(widths) {
            text.push_str(&format!(" {cell:>width$}"));
        }
        format!("{text} {flags:<5}")
    };
    // A column for the mark of an item of interest, where the deal has one.
    let marks = !row.of_interest.is_empty();
    let mark = |type_id: i32| match (marks, row.of_interest.contains(&type_id)) {
        (false, _) => "",
        (true, true) => "i ",
        (true, false) => "  ",
    };
    let name = row.items.iter().map(|name| name.chars().count()).max();
    let name = name.unwrap_or(0).max("item".len()) + mark(0).len();
    let together = name + widths.iter().map(|width| width + 1).sum::<usize>() + 6 <= width;
    let heads = cells(&COLUMNS.map(str::to_string), "flags");
    let title = match together {
        true => format!("{:<name$}{heads}", format!("{}item", mark(0))),
        false => format!(" {heads}"),
    };
    let mut lines = vec![(title, Style::new().bold())];
    for ((item, line), figures) in row.items.iter().zip(&row.deal.lines).zip(&figures) {
        let letters = line.flags.letters();
        let style = match line.flags.any() {
            true => Style::new().yellow(),
            false => Style::new(),
        };
        let figures = cells(figures, &letters);
        let item = format!("{}{item}", mark(line.type_id));
        if together {
            lines.push((format!("{item:<name$}{figures}"), style));
        } else {
            let rows = wrap(&item, width, 4);
            lines.extend(rows.into_iter().map(|row| (row, style)));
            lines.push((format!(" {figures}"), style));
        }
    }
    lines
}

/// What a re-check found, in one entry.
pub(super) fn checked_head(checked: &Checked, now: i64) -> Styled {
    let text = match checked.state {
        State::Same => "nothing changed",
        State::Partly => "nothing changed in the items that could be re-checked",
        State::Changed => "it changed",
        State::BelowMinimum => "it no longer meets the minimum profit or ROI",
        State::Filtered => {
            "it is still profitable, but your filters leave it out. What it was is below"
        }
        State::Gone => "it is gone, nothing is profitable there. What it was is below",
        State::Failed if checked.earlier.is_some() => "nothing new could be fetched",
        State::Failed => "nothing could be fetched, so it is as it was",
    };
    let ago = age(now - checked.at);
    (
        format!("Re-checked {ago} ago: {text}"),
        style(checked.state).bold(),
    )
}

/// What the last re-check that could fetch anything found, in one entry, when it found that the
/// figures do not hold.
fn earlier_head(earlier: &Checked, now: i64) -> Styled {
    let text = match earlier.state {
        State::Filtered => "it was still profitable, but your filters left it out",
        _ => "it was gone, nothing was profitable there",
    };
    let ago = age(now - earlier.at);
    let text = format!("Last answer, {ago} ago: {text}. What it was before is below");
    (text, style(earlier.state).bold())
}

fn style(state: State) -> Style {
    match state {
        State::Same => Style::new().green(),
        State::Partly | State::Changed | State::Filtered => Style::new().yellow(),
        State::BelowMinimum | State::Gone | State::Failed => Style::new().red(),
    }
}

/// What a re-check found, one entry each.
fn checked_entries(checked: &Checked, now: i64) -> Vec<Styled> {
    let mut entries = vec![checked_head(checked, now)];
    let found = findings(checked, "Now");
    if let Some(earlier) = &checked.earlier {
        // Both answers come first, however many listings one lacks or items the other has.
        entries.push(earlier_head(earlier, now));
        entries.extend(findings(earlier, "Then"));
        let ago = age(now - checked.at);
        let text = format!("What could not be fetched {ago} ago:");
        entries.push((text, style(checked.state).bold()));
    }
    entries.extend(found);
    entries
}

/// What goes with the first line of a re-check. `when` names the time of what it found.
fn findings(checked: &Checked, when: &str) -> Vec<Styled> {
    let mut entries: Vec<Styled> = Vec::new();
    let (whole, of) = checked.items;
    if checked.state != State::Failed && whole < of {
        let text = format!(
            "{whole} of {of} items were re-checked. The others keep the orders that were here, \
             since a listing of each could not be replaced"
        );
        entries.push((text, Style::new().yellow()));
    }
    let totals = |totals: &[f64; 3]| {
        format!(
            "profit {}, cost {}, {} m3",
            short(totals[0]),
            short(totals[1]),
            format_number(totals[2], 1)
        )
    };
    if checked.state != State::Failed && checked.after != Some(checked.before) {
        let none = match checked.state {
            State::Filtered => "nothing that your filters allow",
            _ => "gone",
        };
        let after = checked.after.as_ref().map_or(none.to_string(), totals);
        let text = format!("Before: {}. {when}: {after}", totals(&checked.before));
        entries.push((text, Style::new()));
    }
    if let Some(without) = &checked.without {
        let why = match checked.state {
            State::Filtered => "Left out by",
            _ => "Below them because of",
        };
        let flags = match without.flags.as_str() {
            "" => String::new(),
            letters => format!(", flags {letters}"),
        };
        let minimums = match without.meets_minimums {
            true => "",
            false => ", which does not meet the minimum profit or ROI either",
        };
        let text = format!(
            "{why}: {}. Only without your filters: {}{flags}{minimums}",
            without.by.name(),
            totals(&without.totals)
        );
        entries.push((text, Style::new().yellow()));
        if checked.state == State::Filtered && !checked.changes.is_empty() {
            let text = "What changed in its items, only without your filters:";
            entries.push((text.to_string(), Style::new().yellow()));
        }
    }
    for (name, change) in &checked.changes {
        entries.push((format!("{name}: {}", change_text(change)), Style::new()));
    }
    for problem in &checked.problems {
        entries.push((format!("! {problem}"), Style::new().red()));
    }
    entries
}

fn change_text(change: &Change) -> String {
    let all = |figures: &Figures| {
        format!(
            "{} units, buy up to {}, sell down to {}, profit {}",
            format_number(figures.units as f64, 0),
            format_number(figures.highest_ask, 2),
            format_number(figures.lowest_bid, 2),
            short(figures.profit)
        )
    };
    match (&change.before, &change.after) {
        (Some(before), None) => format!("no longer carried, was {}", all(before)),
        (None, Some(after)) => format!("new, {}", all(after)),
        (Some(before), Some(after)) => {
            let part = |name: &str, before: String, after: String| {
                (before != after).then(|| format!("{name} {before} to {after}"))
            };
            let number = |value, decimals| format_number(value, decimals);
            let parts = [
                part(
                    "units",
                    number(before.units as f64, 0),
                    number(after.units as f64, 0),
                ),
                part(
                    "buy up to",
                    number(before.highest_ask, 2),
                    number(after.highest_ask, 2),
                ),
                part(
                    "sell down to",
                    number(before.lowest_bid, 2),
                    number(after.lowest_bid, 2),
                ),
                part("profit", short(before.profit), short(after.profit)),
            ];
            let parts: Vec<String> = parts.into_iter().flatten().collect();
            match parts.is_empty() {
                true => "by less than is shown".to_string(),
                false => parts.join(", "),
            }
        }
        (None, None) => String::new(),
    }
}
