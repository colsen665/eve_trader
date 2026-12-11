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
        assert_eq!(refusal(&row).as_deref(), why, "{state:?}");
    }
}

/// The three items of [`three`], and a contract with items of its own.
fn three_and_a_contract() -> Row {
    let mut row = three();
    let with = crate::tui::test_support::with_contract();
    row.deal.lots = with.deal.lots;
    row.lot_items = with.lot_items;
    row
}

/// The screen as one text per row.
fn rows(app: &App) -> Vec<String> {
    let (statics, stats) = (StaticData::default(), ClientStats::default());
    let info = ui::Info {
        statics: &statics,
        stats: &stats,
        orders_budget: None,
        orders_error_limit: ErrorLimit::Unanswered,
        now: NOW,
        page: false,
    };
    let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal
        .draw(|frame| {
            ui::draw(frame, app, &info);
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y| -> String {
        (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect()
    };
    (0..buffer.area.height).map(row).collect()
}

#[test]
fn a_contract_is_left_out_of_the_lines_and_the_window_and_c_say_so() {
    let row = three_and_a_contract();
    // Neither its items nor its number are among the lines.
    assert_eq!(text(&row), THREE);
    assert_eq!(left_out(&three()), None);
    let one = "1 contract is left out: multibuy cannot buy one. The details list it";
    assert_eq!(left_out(&row).as_deref(), Some(one));
    let mut two = row.clone();
    two.deal.lots.push(two.deal.lots[0].clone());
    let both = "2 contracts are left out: multibuy cannot buy one. The details list them";
    assert_eq!(left_out(&two).as_deref(), Some(both));

    let mut view = view_of(row);
    let flat = |rows: Vec<String>| {
        rows.join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    // The window says it before anything is sent.
    let before = flat(rows(&view));
    assert!(before.contains(one), "{before}");
    let mut out = Vec::new();
    send(&mut out, &mut view);
    assert_eq!(clipboard(&out), [THREE]);
    let sent = "Sent 3 lines to the clipboard through the terminal, which may block it";
    let said = match &view.overlay {
        Overlay::Order(Some((text, false))) => text.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(said, format!("{sent}. {one}"));
    let after = flat(rows(&view));
    assert!(after.contains(&said), "{after}");
}

#[test]
fn the_window_keeps_its_lines_where_they_are_when_c_says_what_it_left_out() {
    let mut view = view_of(three_and_a_contract());
    let at = |rows: &[String], part: &str| rows.iter().position(|row| row.contains(part));
    let before = rows(&view);
    send(&mut Vec::new(), &mut view);
    let after = rows(&view);
    for part in ["First \"Quoted\" Item", "Zeta 5", "Order, cost"] {
        assert!(at(&before, part).is_some(), "{part}");
        assert_eq!(at(&before, part), at(&after, part), "{part}");
    }
    // What is said starts on the row of the note it replaces, so nothing moves.
    let (note, sent) = (
        at(&before, "1 contract is left out"),
        at(&after, "Sent 3 lines"),
    );
    assert!(note.is_some());
    assert_eq!(note, sent);
}

#[test]
fn a_failed_copy_with_a_contract_says_only_what_failed() {
    let mut view = view_of(three_and_a_contract());
    send(&mut Broken { takes: false }, &mut view);
    let said = "The terminal could not be written to: no terminal".to_string();
    assert_eq!(view.overlay, Overlay::Order(Some((said, true))));
}

/// A deal of one contract and no market goods.
fn only_a_contract() -> Row {
    let mut row = crate::tui::test_support::with_contract();
    row.deal.lines.clear();
    row.items.clear();
    row.deal.cost = row.deal.lots[0].price;
    row
}

#[test]
fn a_deal_of_only_contracts_has_no_order_window_and_says_the_details_list_them() {
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = only_a_contract();
    view.on_key(letter('e'));
    assert_eq!(view.overlay, Overlay::None);
    let said = "Not exported: the deal has only contracts, which multibuy cannot buy. The details list them";
    assert_eq!(view.status, Some((said.to_string(), true)));
    // A deal with goods as well opens, as it did.
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = three_and_a_contract();
    view.on_key(letter('e'));
    assert_eq!(view.overlay, Overlay::Order(None));
}

#[test]
fn c_never_sends_an_empty_clipboard_sequence() {
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = only_a_contract();
    view.overlay = Overlay::Order(None);
    let mut out = Vec::new();
    send(&mut out, &mut view);
    assert_eq!(out, b"");
    let said = match &view.overlay {
        Overlay::Order(Some((text, true))) => text.clone(),
        other => panic!("{other:?}"),
    };
    assert!(said.contains("only contracts"), "{said}");
    assert!(!said.contains("Sent"), "{said}");
}

#[test]
fn the_window_names_the_cost_of_its_lines_and_not_the_contracts_price() {
    let mut row = three_and_a_contract();
    // As a search sets it: the goods' cost and the price of every contract bought whole.
    let goods: f64 = row.deal.lines.iter().map(|line| line.cost).sum();
    row.deal.cost = goods + row.deal.lots[0].price;
    assert_eq!((goods, row.deal.cost), (24e6, 174e6));
    let view = view_of(row);
    let shown = rows(&view).join("\n");
    assert!(shown.contains("Order, cost 24,000,000.00 ISK"), "{shown}");
    assert!(!shown.contains("174,000,000.00"), "{shown}");
}

#[test]
fn a_deal_with_neither_goods_nor_contracts_is_not_refused_for_having_only_contracts() {
    let mut row = only_a_contract();
    let only = "Not exported: the deal has only contracts, which multibuy cannot buy. The details list \
                them";
    assert_eq!(refusal(&row).as_deref(), Some(only));
    row.deal.lots.clear();
    assert_eq!(refusal(&row), None);
}

/// The three items of [`three`], and the assets of a character: `types` lines of them.
fn three_and_assets(types: usize) -> Row {
    let mut row = three();
    let with = crate::tui::test_support::with_assets();
    row.deal.assets = with.deal.assets;
    row.asset_items = with.asset_items;
    let assets = row.deal.assets.as_mut().unwrap();
    assets.lines.truncate(types);
    row.asset_items.truncate(types);
    row
}

#[test]
fn assets_are_left_out_of_the_lines_and_the_window_and_c_say_so_for_1_and_several() {
    // Neither their items nor their units are among the lines.
    assert_eq!(text(&three_and_assets(2)), THREE);
    assert_eq!(left_out(&three()), None);
    let one =
        "1 asset is left out: multibuy cannot buy what a character holds. The details list it";
    assert_eq!(left_out(&three_and_assets(1)).as_deref(), Some(one));
    let two = "2 assets are left out: multibuy cannot buy what a character holds. The details \
               list them";
    assert_eq!(left_out(&three_and_assets(2)).as_deref(), Some(two));
    let three_of_them = "3 assets are left out: multibuy cannot buy what a character holds. The \
                         details list them";
    assert_eq!(
        left_out(&three_and_assets(3)).as_deref(),
        Some(three_of_them)
    );
    // With contracts as well, in one sentence for both, whatever the counts.
    let mut both = three_and_assets(1);
    both.deal.lots = crate::tui::test_support::with_contract().deal.lots;
    let said = "1 contract and 1 asset are left out: multibuy cannot buy them. The details list \
                them";
    assert_eq!(left_out(&both).as_deref(), Some(said));
    both.deal.lots.push(both.deal.lots[0].clone());
    both.deal
        .assets
        .as_mut()
        .unwrap()
        .lines
        .push(three_and_assets(3).deal.assets.unwrap().lines[1].clone());
    let said = "2 contracts and 2 assets are left out: multibuy cannot buy them. The details list \
                them";
    assert_eq!(left_out(&both).as_deref(), Some(said));

    let mut view = view_of(three_and_assets(2));
    let before = rows(&view)
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(before.contains(two), "{before}");
    let mut out = Vec::new();
    send(&mut out, &mut view);
    assert_eq!(clipboard(&out), [THREE]);
    let sent = "Sent 3 lines to the clipboard through the terminal, which may block it";
    match &view.overlay {
        Overlay::Order(Some((text, false))) => assert_eq!(text, &format!("{sent}. {two}")),
        other => panic!("{other:?}"),
    }
}

/// A deal of the assets of a character and no market goods, and one of contracts as well.
fn only_assets() -> Row {
    let mut row = three_and_assets(3);
    row.deal.lines.clear();
    row.items.clear();
    row
}

#[test]
fn a_deal_of_only_assets_has_no_order_window_and_c_never_sends_an_empty_sequence() {
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = only_assets();
    view.on_key(letter('e'));
    assert_eq!(view.overlay, Overlay::None);
    let said = "Not exported: the deal has only assets, which multibuy cannot buy. The details \
                list them";
    assert_eq!(view.status, Some((said.to_string(), true)));
    // With contracts too, it says so.
    let mut both = only_assets();
    both.deal.lots = crate::tui::test_support::with_contract().deal.lots;
    assert_eq!(
        refusal(&both).as_deref(),
        Some(
            "Not exported: the deal has only contracts and assets, which multibuy cannot buy. \
             The details list them"
        )
    );
    // `c` in a window that was open writes nothing.
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = only_assets();
    view.overlay = Overlay::Order(None);
    let mut out = Vec::new();
    send(&mut out, &mut view);
    assert_eq!(out, b"");
    match &view.overlay {
        Overlay::Order(Some((text, true))) => assert!(text.contains("only assets"), "{text}"),
        other => panic!("{other:?}"),
    }
    // Goods as well, and it opens.
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = three_and_assets(1);
    view.on_key(letter('e'));
    assert_eq!(view.overlay, Overlay::Order(None));
}
