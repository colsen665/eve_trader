//! The two forms.

use super::*;
use crate::tui::form::{Form, hint, label};

const LABEL: usize = 16;
const VALUE: usize = 22;

/// The widest a dialog from the space menu is: the narrowest screen, where a hint is beside its
/// field too (`beside`).
const DIALOG_WIDTH: u16 = 80;

pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let Some(form) = &app.form else { return };
    let title = match form.kind {
        FormKind::Filters => "Filters: what is fetched and carried",
        FormKind::Display => "Bids a cargo may count on, and how many deals are listed",
    };
    let block = Block::bordered().title(format!(" {title} "));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let rows = rows(form, usize::from(inner.width), usize::from(inner.height));
    frame.render_widget(Paragraph::new(rows), inner);
}

/// A dialog with some of a form's fields from the space menu (ADR 0036), in the middle of `area`,
/// over the list. Its rows are the form's.
pub(super) fn dialog(frame: &mut Frame, area: Rect, app: &App) {
    let Some(form) = &app.form else { return };
    let width = area.width.min(DIALOG_WIDTH);
    let inner_width = usize::from(width.saturating_sub(2));
    // The window is as high as the rows need, or as the area allows, where they scroll.
    let rows = rows(form, inner_width, usize::MAX);
    let window = super::popups::centered(area, width, rows.len());
    let block = Block::bordered().title(format!(" {} ", form.title().unwrap_or_default()));
    let inner = block.inner(window);
    let height = usize::from(inner.height);
    let rows = match rows.len() <= height {
        true => rows,
        false => self::rows(form, inner_width, height),
    };
    frame.render_widget(Clear, window);
    frame.render_widget(block, window);
    frame.render_widget(Paragraph::new(rows), inner);
}

/// The rows of a form in `height` rows of `width` columns: the fields, an empty row, and the
/// notes. The notes keep their rows at the bottom. Where the fields and the notes do not fit, the
/// fields scroll in the rows the notes leave, at least `LEAST` of them: the notes are cut from
/// their end before the focused field goes out of view (ADR 0035).
fn rows(form: &Form, width: usize, height: usize) -> Vec<Line<'static>> {
    let fields = form.fields();
    let mut lines: Vec<Line> = fields
        .iter()
        .map(|&field| line(form, field, width))
        .collect();
    let notes = notes(form, width);
    let kept = notes.len() + 1;
    let room = match lines.len() + kept <= height {
        true => lines.len(),
        false => (height.saturating_sub(kept))
            .max(LEAST.min(lines.len()))
            .min(height),
    };
    let at = fields.iter().position(|&field| field == form.focus);
    let shown = window(at.unwrap_or(0), lines.len(), room);
    let mut rows: Vec<Line> = Vec::new();
    let more = |arrow: &str, count: usize| {
        Line::styled(format!("  {arrow} {count} more"), Style::new().dark_gray())
    };
    if shown.above > 0 {
        rows.push(more("↑", shown.above));
    }
    rows.extend(lines.drain(shown.start..shown.start + shown.len));
    if shown.below > 0 {
        rows.push(more("↓", shown.below));
    }
    rows.push(Line::default());
    rows.extend(
        notes
            .into_iter()
            .map(|(text, style)| Line::styled(text, style)),
    );
    rows.truncate(height);
    rows
}

/// The fewest rows the fields keep where they scroll: the focused one between the two lines that
/// count the hidden ones.
const LEAST: usize = 3;

/// Which fields are shown out of `count`, in `room` rows, with the focus in view.
#[derive(Debug, PartialEq)]
struct Window {
    start: usize,
    len: usize,
    above: usize,
    below: usize,
}

/// The widest window of fields around `focus` that fits `room` rows with a line above and one
/// below for the fields hidden there. The window is a function of the focus alone, so the same
/// focus always draws the same rows; moving the focus by one moves it by at most two fields, two
/// where the window loses a field to a line that counts the hidden ones.
fn window(focus: usize, count: usize, room: usize) -> Window {
    for len in (1..=room.min(count)).rev() {
        let start = focus.saturating_sub(len / 2).min(count - len);
        let (above, below) = (start, count - start - len);
        if len + usize::from(above > 0) + usize::from(below > 0) <= room {
            return Window {
                start,
                len,
                above,
                below,
            };
        }
    }
    // Not even one field and its two lines: the focused field alone.
    Window {
        start: focus.min(count.saturating_sub(1)),
        len: room.min(1),
        above: 0,
        below: 0,
    }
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
/// in full, and how the form works.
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
    add(&format!("{}: {side}", label(form.focus)), style);
    if form.kind == FormKind::Display {
        // A dialog with some of the fields has the paragraphs that explain what it shows.
        const BLANK: &str = "Each filter is off while it is blank. A best bid is left out of \
             the prices until the ones behind it pass, and what is bought is never filtered. ";
        const NPC: &str = "NPC buy orders, taken to be those lasting over 90 days whose \
             station's owner demands the type, which is not verified in game outside The Forge, \
             are left out entirely unless NPC buy orders is on, and then are never filtered.";
        const STAR: &str = "* compares with the destination's sell orders. Those that are not in \
             memory are fetched. Nothing else here fetches anything.";
        let shows = |fields: &[Field]| fields.iter().any(|field| form.fields().contains(field));
        let filter = [
            Field::MinBids,
            Field::MinVolume,
            Field::MaxSpread,
            Field::MinImbalance,
        ];
        let star = form
            .fields()
            .iter()
            .any(|&field| hint(field).ends_with('*'));
        let paragraphs: Vec<String> = match form.is_part() {
            // The form has the first two as one paragraph.
            false => vec![format!("{BLANK}{NPC}"), STAR.to_string()],
            true => [
                (shows(&filter), BLANK.trim_end()),
                (shows(&[Field::IncludeNpcOrders]), NPC),
                (star, STAR),
            ]
            .into_iter()
            .filter(|(applies, _)| *applies)
            .map(|(_, text)| text.to_string())
            .collect(),
        };
        if !paragraphs.is_empty() {
            add("", grey);
        }
        for paragraph in &paragraphs {
            add(paragraph, grey);
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_keeps_the_focus_and_counts_every_field_for_any_size() {
        for count in 1..=20 {
            for room in 1..=24 {
                for focus in 0..count {
                    let shown = window(focus, count, room);
                    assert!(
                        (shown.start..shown.start + shown.len).contains(&focus),
                        "{count} {room} {focus}"
                    );
                    assert!(room < 3 || shown.above + shown.len + shown.below == count);
                    let rows =
                        shown.len + usize::from(shown.above > 0) + usize::from(shown.below > 0);
                    // The two lines are given up only where no field and its two lines fit.
                    assert!(rows <= room || room < 3, "{count} {room} {focus}");
                    if count <= room {
                        assert_eq!((shown.above, shown.below), (0, 0));
                    }
                }
            }
        }
    }

    #[test]
    fn the_window_moves_by_at_most_two_fields_as_the_focus_does_by_one() {
        for room in 5..=19 {
            for focus in 1..18 {
                let (before, after) = (window(focus - 1, 18, room), window(focus, 18, room));
                assert!(before.start.abs_diff(after.start) <= 2, "{room} {focus}");
            }
        }
    }

    fn dialog_text(form: &Form, width: usize, height: usize) -> String {
        let rows = rows(form, width, height);
        assert!(rows.len() <= height);
        rows.iter()
            .map(|row| row.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_dialog_that_is_too_tall_scrolls_to_the_focus_as_the_form_does() {
        let settings = crate::options::Settings::default();
        let fields = vec![
            Field::MinVolume,
            Field::MaxSpread,
            Field::MinImbalance,
            Field::Depth,
        ];
        let mut form = Form::group(FormKind::Display, &settings, "market", fields);
        form.focus = Field::Depth;
        for height in 5..=12 {
            let shown = dialog_text(&form, 78, height);
            assert!(shown.contains("> Depth"), "{height}: {shown}");
        }
        let shown = dialog_text(&form, 78, 5);
        assert!(shown.contains("↑ 2 more"), "{shown}");
        // With room, every field is there and nothing counts the hidden ones.
        let shown = dialog_text(&form, 78, 40);
        assert!(
            shown.contains("Min volume") && !shown.contains("more"),
            "{shown}"
        );
    }

    #[test]
    fn a_bids_dialog_has_the_paragraphs_of_the_fields_it_shows() {
        let settings = crate::options::Settings::default();
        let notes = |field| {
            let form = Form::field(FormKind::Display, &settings, field);
            let text = dialog_text(&form, 78, 40);
            (
                text.contains("Each filter is off while it is blank"),
                text.contains("NPC buy orders, taken to be"),
                text.contains("* compares with"),
            )
        };
        assert_eq!(notes(Field::MinBids), (true, false, false));
        assert_eq!(notes(Field::MaxSpread), (true, false, true));
        assert_eq!(notes(Field::IncludeNpcOrders), (false, true, false));
        assert_eq!(notes(Field::Depth), (false, false, false));
        assert_eq!(notes(Field::SkipBids), (false, false, false));
        // The whole form has the first two together, and the third.
        let whole = Form::new(FormKind::Display, &settings);
        let text = dialog_text(&whole, 78, 60);
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains("never filtered. NPC buy orders"), "{text}");
        assert!(text.contains("* compares with"));
    }
}
