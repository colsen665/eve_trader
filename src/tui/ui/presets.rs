//! What opens over the filters form for presets (ADR 0033): the prompt for a name, the question
//! before one is overwritten, and the list of them.

use super::*;
use crate::format::printable;
use crate::presets::FIELDS;
use crate::tui::app::NAME_LEN;

/// The widest these windows are, in columns.
const WIDTH: u16 = 60;

/// A window of `rows` rows inside its frame, in the middle of `area`.
fn middle(area: Rect, rows: usize) -> Rect {
    let width = WIDTH.min(area.width);
    let height = u16::try_from(rows + 2).unwrap_or(u16::MAX).min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// Draws a window with `title` and `lines` in the middle of `area`. Each line is cut to the width.
fn open(frame: &mut Frame, area: Rect, title: &str, lines: Vec<Styled>) -> Rect {
    let window = middle(area, lines.len());
    let inner = popups::window(frame, window, format!(" {title} "));
    let width = usize::from(inner.width);
    let lines = lines
        .into_iter()
        .map(|(text, style)| (cut(&text, width), style))
        .collect();
    paragraph(frame, inner, lines);
    inner
}

/// The prompt for the name to save the filters form's fields under.
pub(super) fn name(frame: &mut Frame, area: Rect, typed: &str) {
    let inner = usize::from(WIDTH.min(area.width)).saturating_sub(2);
    let typed = tail(&printable(typed), inner.saturating_sub("Name: _".len()));
    let note = format!(
        "Saves the {} fields of the filters as they are typed. At most {NAME_LEN} characters.",
        FIELDS.len()
    );
    let mut lines = vec![
        (format!("Name: {typed}_"), Style::new().bold()),
        (String::new(), Style::new()),
    ];
    let rows = wrap(&note, inner, 0).into_iter();
    lines.extend(rows.map(|row| (row, Style::new().dark_gray())));
    open(frame, area, "Save the filters as a preset", lines);
}

/// The question whether to overwrite the preset `name`.
pub(super) fn overwrite(frame: &mut Frame, area: Rect, name: &str) {
    let inner = usize::from(WIDTH.min(area.width)).saturating_sub(2);
    let text = format!(
        "A preset named '{}' is saved. Overwrite it with the fields as they are now?",
        printable(name)
    );
    let lines = wrap(&text, inner, 0)
        .into_iter()
        .map(|row| (row, Style::new()))
        .collect();
    open(frame, area, "Overwrite the preset?", lines);
}

/// The list of presets, in the order they were saved, with the one at `selected` marked, as a
/// popup (`popups::popup`) in the middle of `area`. Where they do not all fit, it scrolls to keep
/// the selected one in view. Returns how many rows the list has and how many are on screen, for
/// the keys that move a page.
pub(super) fn list(frame: &mut Frame, area: Rect, app: &App, selected: usize) -> (usize, usize) {
    let lines: Vec<Styled> = app
        .presets
        .iter()
        .enumerate()
        .map(|(at, preset)| match at == selected {
            true => (
                format!("> {}", preset.shown()),
                Style::new().yellow().bold(),
            ),
            false => (format!("  {}", preset.shown()), Style::new()),
        })
        .collect();
    let window = middle(area, lines.len().max(1));
    let visible = usize::from(window.height).saturating_sub(2).max(1);
    let scroll = (selected + 1).saturating_sub(visible);
    popups::popup(frame, window, "Presets", lines, scroll)
}
