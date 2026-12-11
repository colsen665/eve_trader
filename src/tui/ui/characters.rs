//! The character dialog of the waypoints (ADR 0032): each character logged in, with its jumps to
//! the first waypoint by the shortest route and through 0.5 and above, and whether it is in game.

use super::*;
use crate::tui::waypoint::{Dialog, Jumps, Known, Pilot};

/// The widest the window is, in columns.
const WIDTH: u16 = 76;

/// The columns of the name.
const NAME: usize = 24;

/// The text of a count of jumps: the number, `none` where there is no route, `...` while it is
/// asked, and `?` where it cannot be known.
fn count(jumps: &Known<Jumps>, of: impl Fn(&Jumps) -> Option<u16>) -> String {
    match jumps {
        Known::Asking => "...".to_string(),
        Known::Is(jumps) => of(jumps).map_or_else(|| "none".to_string(), |it| it.to_string()),
        Known::Unknown(_) => "?".to_string(),
    }
}

fn online(pilot: &Pilot) -> &'static str {
    match pilot.online {
        Known::Asking => "...",
        Known::Is(true) => "yes",
        Known::Is(false) => "no",
        Known::Unknown(_) => "?",
    }
}

/// The lines under a character that say why something of it is not known: one where both have the
/// same reason.
fn reasons(pilot: &Pilot) -> Vec<String> {
    let (jumps, online) = (pilot.jumps.reason(), pilot.online.reason());
    match (jumps, online) {
        (Some(one), Some(two)) if one == two => vec![format!("? {one}")],
        (jumps, online) => jumps
            .map(|why| format!("? location: {why}"))
            .into_iter()
            .chain(online.map(|why| format!("? in game: {why}")))
            .collect(),
    }
}

/// The row of a column heading or a character, columns two spaces apart.
fn row(mark: &str, number: &str, name: &str, shortest: &str, safe: &str, online: &str) -> String {
    let name = pad_end(&cut(name, NAME), NAME);
    format!("{mark}{number:>2}  {name}  {shortest:>8}  {safe:>5}  {online}")
}

/// Draws the dialog in the middle of `area`, the selected character marked and kept in view, and
/// one not in game dimmed. Returns how many rows it has and how many are on screen.
pub(super) fn draw(frame: &mut Frame, area: Rect, dialog: &Dialog) -> (usize, usize) {
    let width = WIDTH.min(area.width);
    let inner = usize::from(width).saturating_sub(2);
    let heading = format!(
        "Jumps to {}, the first waypoint's system: by the shortest route, and through 0.5.. only.",
        dialog.to
    );
    let mut lines: Vec<Styled> = wrap(&heading, inner, 0)
        .into_iter()
        .map(|line| (line, Style::new()))
        .collect();
    lines.push((String::new(), Style::new()));
    lines.push((
        row("  ", "#", "Character", "Shortest", "0.5..", "In game"),
        Style::new().bold(),
    ));
    let mut selected_line = 0;
    for (at, pilot) in dialog.pilots.iter().enumerate() {
        let selected = at == dialog.selected;
        let style = match (selected, pilot.away()) {
            (true, true) => Style::new().dark_gray().bold(),
            (true, false) => Style::new().yellow().bold(),
            (false, true) => Style::new().dark_gray(),
            (false, false) => Style::new(),
        };
        if selected {
            selected_line = lines.len();
        }
        let text = row(
            if selected { "> " } else { "  " },
            &(at + 1).to_string(),
            &pilot.name,
            &count(&pilot.jumps, |jumps| jumps.shortest),
            &count(&pilot.jumps, |jumps| jumps.safe),
            online(pilot),
        );
        lines.push((cut(&text, inner), style));
        let dim = match pilot.away() {
            true => Style::new().dark_gray(),
            false => Style::new(),
        };
        for reason in reasons(pilot) {
            lines.push((cut(&format!("      {reason}"), inner), dim));
        }
    }
    let height = u16::try_from(lines.len() + 2)
        .unwrap_or(u16::MAX)
        .min(area.height);
    let window = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let visible = usize::from(height).saturating_sub(2).max(1);
    let scroll = (selected_line + 1).saturating_sub(visible);
    popups::popup(frame, window, "Characters", lines, scroll)
}
