//! The window with the lines of an order.

use super::*;
use crate::tui::{clipboard, order};

const GAP: usize = 2;

/// Draws the window and returns how many lines the order has and how many are on screen. It has
/// nothing at its sides, so that selecting its rows with the mouse selects the lines.
pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App, now: i64) -> (usize, usize) {
    let (Some(row), Overlay::Order(said)) = (app.selected_row(), &app.overlay) else {
        return (0, 0);
    };
    let deal = &row.deal;
    let mut cells = vec![["units", "buy up to"].map(str::to_string)];
    cells.extend(deal.lines.iter().map(|line| {
        let price = format_number(line.highest_ask, 2);
        [line.units.to_string(), price]
    }));
    let widest = |column: usize| cells.iter().map(|it| it[column].len()).max().unwrap_or(0);
    let (units_width, price_width) = (widest(0), widest(1));
    let figures: Vec<String> = cells
        .iter()
        .map(|[units, price]| {
            let gap = " ".repeat(GAP);
            format!("{gap}{units:>units_width$}{gap}{price:>price_width$}")
        })
        .collect();

    let names: Vec<String> = row.items.iter().map(|item| order::name(item)).collect();
    let room = usize::from(area.width).saturating_sub(units_width + price_width + 2 * GAP);
    let lengths = || names.iter().map(|name| Line::raw(name).width());
    let name_width = lengths().max().unwrap_or(0).max("item".len()).min(room);
    let too_long = lengths().filter(|length| *length > room).count();
    let shown = distinct(&names.iter().map(String::as_str).collect::<Vec<_>>(), room);

    let mut notes: Vec<Styled> = Vec::new();
    if let Some(checked) = &row.checked {
        notes.push(details::checked_head(checked, now));
    }
    if too_long > 0 {
        let names = match too_long {
            1 => "1 name is".to_string(),
            count => format!("{count} names are"),
        };
        let text = format!("{names} cut here with …, and c sends every name in full");
        notes.push((text, Style::new().yellow()));
    }
    // It has its row before anything is said, so that the lines stay where they are. With
    // contracts, which the order leaves out, it has the rows of what `c` will say.
    let left = order::left_out(row);
    let said = match (said, &left) {
        (Some((text, true)), _) => (text.clone(), Style::new().red()),
        (Some((text, false)), _) => (text.clone(), Style::new().cyan()),
        (None, Some(left)) => (left.clone(), Style::new().yellow()),
        (None, None) => (String::new(), Style::new()),
    };
    if left.is_some() {
        let sent = clipboard::sent_lines("1000 lines", false);
        let width = usize::from(area.width);
        let room = wrap(&order::with_left_out(sent, row), width, 0).len();
        let mut rows = wrap(&said.0, width, 0);
        rows.resize(room.max(rows.len()), String::new());
        notes.extend(rows.into_iter().map(|row| (row, said.1)));
    } else {
        notes.push(said);
    }

    let [top, body, bottom] = Split::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(notes.len() as u16),
    ])
    .areas(area);
    let (rows, visible) = (names.len(), usize::from(body.height));
    let scroll = app.popup_scroll.min(rows.saturating_sub(visible));
    let age = deal.as_of.map_or("of unknown age".to_string(), |at| {
        format!("{} old", age(now - at))
    });
    let part = match rows > visible {
        true => format!(", rows {} to {} of {rows}", scroll + 1, scroll + visible),
        false => String::new(),
    };
    // The goods' cost: the deal's also holds the price of each contract, which this does not buy.
    let cost = format_number(deal.lines.iter().map(|line| line.cost).sum(), 2);
    let block = pane(format!("Order, cost {cost} ISK, orders {age}{part}"), true);
    let header = block.inner(top);
    frame.render_widget(Clear, area);
    frame.render_widget(block, top);
    // The two sides are drawn apart, so no name can reach into the figures.
    let mut sides = |area: Rect, names: &[String], figures: &[String], style: Style| {
        let name = Constraint::Length(name_width as u16);
        let [left, right] = Split::horizontal([name, Constraint::Min(0)]).areas(area);
        for (side, texts) in [(left, names), (right, figures)] {
            let lines = texts.iter().map(|text| (text.clone(), style));
            paragraph(frame, side, lines.collect());
        }
    };
    let (heads, figures) = figures.split_at(1);
    sides(header, &["item".to_string()], heads, Style::new().bold());
    let on_screen = scroll..(scroll + visible).min(rows);
    let (shown, figures) = (&shown[on_screen.clone()], &figures[on_screen]);
    sides(body, shown, figures, Style::new());
    let width = usize::from(bottom.width);
    let notes = notes.into_iter();
    let notes = notes.map(|(text, style)| (cut(&text, width), style));
    paragraph(frame, bottom, notes.collect());
    (rows, visible)
}
