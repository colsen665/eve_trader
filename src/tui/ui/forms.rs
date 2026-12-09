//! The two forms.

use super::*;
use crate::tui::form::{Form, hint, label};

const LABEL: usize = 16;
const VALUE: usize = 22;

pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let Some(form) = &app.form else { return };
    let title = match form.kind {
        FormKind::Filters => "Filters: what is fetched and carried",
        FormKind::Display => "Bids a cargo may count on, and how many deals are listed",
    };
    let block = Block::bordered().title(format!(" {title} "));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = usize::from(inner.width);
    let mut lines: Vec<Line> = form
        .kind
        .fields()
        .iter()
        .map(|&field| line(form, field, width))
        .collect();
    let notes = notes(form, width);
    // An empty row sets the notes apart where it pushes none of them out: at 80x24 the eighteen
    // filters leave room for a note and a mistake alone (ADR 0035).
    if notes.len() < usize::from(inner.height).saturating_sub(lines.len()) {
        lines.push(Line::default());
    }
    let room = usize::from(inner.height).saturating_sub(lines.len());
    lines.extend(
        notes
            .into_iter()
            .take(room)
            .map(|(text, style)| Line::styled(text, style)),
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

/// How many columns are left beside a field for its hint or mistake.
fn beside(width: usize) -> usize {
    width.saturating_sub(2 + LABEL + VALUE + 1)
}

fn line(form: &Form, field: Field, width: usize) -> Line<'static> {
    let focused = form.focus == field;
    let text = form.text(field);
    let value = match (field.is_flag(), focused) {
        (true, _) if form.is_on(field) => "[x] yes".to_string(),
        (true, _) => "[ ] no".to_string(),
        (false, true) => format!("{}_", tail(text, VALUE - 1)),
        (false, false) => cut(text, VALUE),
    };
    let mark = if focused { ">" } else { " " };
    let mistake = form.mistake(field);
    let style = match (focused, mistake.is_some()) {
        (_, true) => Style::new().red(),
        (true, _) => Style::new().yellow().bold(),
        _ => Style::new(),
    };
    // A field the preset lacks has its label alone in red; a mistake reddens the value's side too.
    let label_style = match (form.is_unsaved(field), mistake.is_some(), focused) {
        (true, false, true) => Style::new().red().bold(),
        (true, false, false) => Style::new().red(),
        _ => style,
    };
    let side = mistake.unwrap_or_else(|| hint(field).to_string());
    let room = beside(width);
    let side_style = match style == Style::new().red() {
        true => style,
        false => Style::new().dark_gray(),
    };
    Line::from(vec![
        ratatui::text::Span::styled(format!("{mark} {:<LABEL$}", label(field)), label_style),
        ratatui::text::Span::raw(format!("{value:<VALUE$} ")),
        ratatui::text::Span::styled(cut(&side, room), side_style),
    ])
}

/// What does not fit beside a field: what belongs to no field, the focused field's mistake or hint
/// in full where it is cut beside the field, and how the form works.
fn notes(form: &Form, width: usize) -> Vec<Styled> {
    let red = Style::new().red();
    let grey = Style::new().dark_gray();
    let mut notes = Vec::new();
    let mut add = |text: &str, style: Style| {
        let rows = wrap(text, width, 0);
        notes.extend(rows.into_iter().map(|row| (row, style)));
    };
    if let Some(note) = &form.note {
        add(note, red);
    }
    if !form.unsaved().is_empty() {
        let names: Vec<&str> = form.unsaved().iter().map(|&field| label(field)).collect();
        add(
            &format!(
                "Not in the preset, kept as they were: {}. Ctrl-S saves them into it.",
                names.join(", ")
            ),
            red,
        );
    }
    let (side, style) = match form.mistake(form.focus) {
        Some(mistake) => (mistake, red),
        None => (hint(form.focus).to_string(), grey),
    };
    if width_of(&side) > beside(width) {
        add(&format!("{}: {side}", label(form.focus)), style);
    }
    if form.kind == FormKind::Display {
        add("", grey);
        add(
            "Each filter is off while it is blank. A best bid is left out of the prices until the \
             ones behind it pass, and what is bought is never filtered. NPC buy orders, taken to \
             be those lasting over 90 days whose station's owner demands the type, which is not \
             verified in game outside The Forge, are left out entirely unless NPC buy orders is \
             on, and then are never filtered.",
            grey,
        );
        add(
            "* compares with the destination's sell orders. Those that are not in memory are \
             fetched. Nothing else here fetches anything.",
            grey,
        );
    }
    notes
}
