use super::*;
use crate::esi::{ClientStats, ErrorLimit};
use crate::static_data::StaticData;
use crate::tui::app::Overlay;
use crate::tui::test_support::{NOW, app, clipboard, letter, line, row};
use crate::tui::ui;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::{Terminal, TerminalOptions, Viewport};
use std::cell::RefCell;
use std::io;
use std::rc::Rc;

/// A deal of three items, the last of which has a name that ends in a number.
fn three() -> Row {
    let mut row = row(0);
    row.items = [
        "First \"Quoted\" Item",
        "Winter’s Pale\u{a0}Matte ‘é’ 250",
        "Zeta 5",
    ]
    .map(str::to_string)
    .to_vec();
    row.deal.lines = vec![line(1, 3e6), line(2, 2e6), line(3, 1e6)];
    row.deal.lines[1].units = 23_081;
    row.deal.lines[2].units = 1;
    row
}

const THREE: &str =
    "First \"Quoted\" Item\t1234\nWinter’s Pale\u{a0}Matte ‘é’ 250\t23081\nZeta 5\t1\n";

/// What base64 makes of it, worked out by another program.
const THREE_ENCODED: &str = "Rmlyc3QgIlF1b3RlZCIgSXRlbQkxMjM0CldpbnRlcuKAmXMgUGFsZcKgTWF0dGUg4oCYw6nigJkgMjUwCTIzMDgxClpldGEgNQkxCg==";

fn view_of(row: Row) -> App {
    let mut app = app(1);
    app.results.as_mut().unwrap().rows[0] = row;
    app.on_key(letter('e'));
    assert_eq!(app.overlay, Overlay::Order(None));
    app
}

#[test]
fn every_item_has_a_line_with_its_whole_name_a_tab_and_its_units() {
    assert_eq!(text(&three()), THREE);
    let mut long = row(0);
    long.items = vec!["A".repeat(300), "B".to_string()];
    long.deal.lines[0].units = 1_234_567_890_123;
    let name = "A".repeat(300);
    assert_eq!(text(&long), format!("{name}\t1234567890123\nB\t1234\n"));
}

#[test]
fn the_clipboard_is_written_to_with_the_standard_sequence_alone() {
    let mut app = view_of(three());
    let mut out = Vec::new();
    send(&mut out, &mut app);
    let sequence = format!("\u{1b}]52;c;{THREE_ENCODED}\u{1b}\\");
    assert_eq!(String::from_utf8(out.clone()).unwrap(), sequence);
    assert_eq!(clipboard(&out), [THREE]);
}

#[test]
fn what_was_sent_is_said_without_saying_that_it_arrived() {
    let said = |app: &App| match &app.overlay {
        Overlay::Order(Some((text, problem))) => (text.clone(), *problem),
        other => panic!("{other:?}"),
    };
    let mut view = view_of(three());
    send(&mut Vec::new(), &mut view);
    let text = "Sent 3 lines to the clipboard through the terminal, which may block it";
    assert_eq!(said(&view), (text.to_string(), false));
    let mut one = three();
    one.items.truncate(1);
    one.deal.lines.truncate(1);
    let mut view = view_of(one);
    send(&mut Vec::new(), &mut view);
    let text = "Sent 1 line to the clipboard through the terminal, which may block it";
    assert_eq!(said(&view), (text.to_string(), false));
    let mut none = app(0);
    let mut out = Vec::new();
    send(&mut out, &mut none);
    assert_eq!((out, none.overlay), (Vec::new(), Overlay::None));
}

/// A terminal that takes nothing, or that cannot pass on what it was given.
struct Broken {
    takes: bool,
}

impl Write for Broken {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.takes {
            true => Ok(bytes.len()),
            false => Err(io::Error::other("no terminal")),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("no terminal"))
    }
}

#[test]
fn what_could_not_be_written_is_not_said_to_be_sent() {
    for takes in [false, true] {
        let mut app = view_of(three());
        send(&mut Broken { takes }, &mut app);
        let said = "The terminal could not be written to: no terminal".to_string();
        assert_eq!(app.overlay, Overlay::Order(Some((said, true))));
    }
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Shared {
    /// What was written since the last time.
    fn take(&self) -> Vec<u8> {
        std::mem::take(&mut self.0.borrow_mut())
    }
}

type Screen = Terminal<CrosstermBackend<Shared>>;

/// A terminal as the program has one, whose bytes are kept.
fn terminal() -> (Screen, Shared) {
    let shared = Shared::default();
    let options = TerminalOptions {
        viewport: Viewport::Fixed(Rect::new(0, 0, 120, 40)),
    };
    let backend = CrosstermBackend::new(shared.clone());
    (Terminal::with_options(backend, options).unwrap(), shared)
}

fn draw(terminal: &mut Screen, app: &App) {
    let (statics, stats) = (StaticData::default(), ClientStats::default());
    let info = ui::Info {
        statics: &statics,
        stats: &stats,
        orders_budget: None,
        orders_error_limit: ErrorLimit::Unanswered,
        now: NOW,
        page: false,
    };
    let draw = |frame: &mut ratatui::Frame| {
        ui::draw(frame, app, &info);
    };
    terminal.draw(draw).unwrap();
}

#[test]
fn the_sequence_is_written_between_frames_and_does_not_change_them() {
    let (mut with, with_bytes) = terminal();
    let (mut without, without_bytes) = terminal();
    let mut app = view_of(three());
    draw(&mut with, &app);
    draw(&mut without, &app);
    assert_eq!(with_bytes.take(), without_bytes.take());
    send(with.backend_mut(), &mut app);
    let sent = with_bytes.take();
    assert!(sent.starts_with(b"\x1b]52;c;") && sent.ends_with(b"\x1b\\"));
    draw(&mut with, &app);
    draw(&mut without, &app);
    let (after, expected) = (with_bytes.take(), without_bytes.take());
    assert!(String::from_utf8(after.clone()).unwrap().contains("Sent"));
    assert_eq!(after, expected);
}

#[test]
fn no_name_can_write_a_control_character_to_the_terminal() {
    let bad = "A\u{1b}]52;c;ZXZpbA==\u{7}\u{1b}[31m\u{9b}32m\tB\r\nC\u{7f}\u{0}D";
    let mut row = three();
    for name in row.items.iter_mut().chain(&mut row.others) {
        *name = bad.to_string();
    }
    for place in [
        &mut row.from,
        &mut row.to,
        &mut row.from_system,
        &mut row.to_system,
        &mut row.route[0].0,
    ] {
        *place = bad.to_string();
    }
    let mut app = view_of(row);
    let (mut terminal, bytes) = terminal();
    let frame = |terminal: &mut Screen, app: &App| {
        draw(terminal, app);
        let text = String::from_utf8(bytes.take()).unwrap();
        for part in text.split('\u{1b}').skip(1) {
            assert!(part.starts_with('['), "another sequence: {part:?}");
        }
        // The program itself draws in yellow, cyan, and gray, and never with these.
        let colours = ["\u{1b}[31m", "\u{1b}[32m"];
        assert!(!colours.iter().any(|it| text.contains(it)));
        let plain = text.replace('\u{1b}', "");
        assert!(!plain.contains(char::is_control), "{plain:?}");
        text
    };
    let shown = frame(&mut terminal, &app);
    assert!(shown.contains("A�]52;c;ZXZpbA==��[31m�32m�B��C��D"));
    send(&mut terminal.backend_mut(), &mut app);
    let sent = bytes.take();
    let line = "A�]52;c;ZXZpbA==��[31m�32m�B��C��D";
    assert_eq!(
        clipboard(&sent),
        [format!("{line}\t1234\n{line}\t23081\n{line}\t1\n")]
    );
    let sequence = &sent[1..sent.len() - 2];
    assert!(!sequence.iter().any(u8::is_ascii_control));
    // The list and the details are behind it.
    app.on_key(letter('e'));
    assert_eq!(app.overlay, Overlay::None);
    let shown = frame(&mut terminal, &app);
    assert!(shown.contains("Deals by"));
}

#[test]
fn a_deal_that_was_found_not_to_be_there_is_refused_and_no_other() {
    let gone = "Not exported: a re-check found it gone, and its figures are from before it";
    let left_out = "Not exported: in a re-check your filters left it out. Its figures are older";
    assert!(gone.chars().count().max(left_out.chars().count()) <= 80);
    let mut row = three();
    assert_eq!(refusal(&row), None, "it was not re-checked");
    for (state, earlier, why) in [
        (State::Same, None, None),
        (State::Changed, None, None),
        (State::BelowMinimum, None, None),
        (State::Failed, None, None),
        (State::Filtered, None, Some(left_out)),
        (State::Gone, None, Some(gone)),
        (State::Failed, Some(State::Filtered), Some(left_out)),
        (State::Failed, Some(State::Gone), Some(gone)),
    ] {
        row.checked = Some(crate::tui::test_support::checked(state));
        let earlier = earlier.map(|it| Box::new(crate::tui::test_support::checked(it)));
        row.checked.as_mut().unwrap().earlier = earlier;
        assert_eq!(refusal(&row), why, "{state:?}");
    }
}
