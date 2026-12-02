use super::*;
use crate::tui::row::State;
use crate::tui::test_support::{app, checked, clipboard, row};
use std::io;

const JITA: &str = "Jita IV - Moon 4 - Caldari Navy Assembly Plant";
const AMARR: &str = "Amarr VIII (Oris) - Emperor Family Academy";
/// With letters outside ASCII and a no-break space.
const ACCENTED: &str = "Hélène’s Rest\u{a0}VII - Moon 2 - Ægis Station";

/// What base64 makes of each, worked out by another program.
const JITA_ENCODED: &str = "Sml0YSBJViAtIE1vb24gNCAtIENhbGRhcmkgTmF2eSBBc3NlbWJseSBQbGFudA==";
const AMARR_ENCODED: &str = "QW1hcnIgVklJSSAoT3JpcykgLSBFbXBlcm9yIEZhbWlseSBBY2FkZW15";
const ACCENTED_ENCODED: &str = "SMOpbMOobmXigJlzIFJlc3TCoFZJSSAtIE1vb24gMiAtIMOGZ2lzIFN0YXRpb24=";

const SENT_FROM: &str =
    "Sent the source station's name to the clipboard; the terminal may block it";
const SENT_TO: &str =
    "Sent the destination station's name to the clipboard; the terminal may block it";

/// The view with one deal from `from` to `to`.
fn view_of(from: &str, to: &str) -> App {
    let mut app = app(1);
    let row = &mut app.results.as_mut().unwrap().rows[0];
    row.from = from.to_string();
    row.to = to.to_string();
    app
}

fn sent(app: &mut App, end: End) -> Vec<u8> {
    let mut out = Vec::new();
    send(&mut out, app, end);
    out
}

fn sequence(encoded: &str) -> Vec<u8> {
    format!("\u{1b}]52;c;{encoded}\u{1b}\\").into_bytes()
}

#[test]
fn each_end_sends_its_whole_name_alone_with_the_standard_sequence() {
    let mut view = view_of(JITA, AMARR);
    let from = sent(&mut view, End::From);
    assert_eq!(from, sequence(JITA_ENCODED));
    assert_eq!(clipboard(&from), [JITA], "no line break");
    assert_eq!(view.status, Some((SENT_FROM.to_string(), false)));
    let to = sent(&mut view, End::To);
    assert_eq!(to, sequence(AMARR_ENCODED));
    assert_eq!(clipboard(&to), [AMARR]);
    assert_eq!(view.status, Some((SENT_TO.to_string(), false)));
}

#[test]
fn a_name_with_letters_outside_ascii_is_sent_as_it_is() {
    let mut view = view_of(ACCENTED, JITA);
    let from = sent(&mut view, End::From);
    assert_eq!(from, sequence(ACCENTED_ENCODED));
    assert_eq!(clipboard(&from), [ACCENTED]);
    let mut view = view_of(JITA, ACCENTED);
    assert_eq!(sent(&mut view, End::To), sequence(ACCENTED_ENCODED));
}

#[test]
fn what_is_said_fits_in_80_columns() {
    for text in [SENT_FROM, SENT_TO] {
        assert!(text.chars().count() <= 80, "{text}");
    }
    let mut row = row(0);
    row.from_named = false;
    row.to_named = false;
    for end in [End::From, End::To] {
        let why = text(&row, end).unwrap_err();
        assert!(why.chars().count() <= 80, "{why}");
    }
    row.deal.from.location = FIRST_STRUCTURE_ID;
    row.deal.to.location = FIRST_STRUCTURE_ID;
    for end in [End::From, End::To] {
        let why = text(&row, end).unwrap_err();
        assert!(why.chars().count() <= 80, "{why}");
    }
}

#[test]
fn a_name_not_known_yet_is_not_sent_and_that_is_said() {
    let mut view = view_of("S1 (station 60000001)", AMARR);
    view.results.as_mut().unwrap().rows[0].from_named = false;
    assert_eq!(sent(&mut view, End::From), b"");
    let why = "Nothing sent: the source station's name is not known yet";
    assert_eq!(view.status, Some((why.to_string(), true)));
    let other = sent(&mut view, End::To);
    assert_eq!(other, sequence(AMARR_ENCODED), "the other is");
    let mut view = view_of(JITA, "S2 (station 60000002)");
    view.results.as_mut().unwrap().rows[0].to_named = false;
    assert_eq!(sent(&mut view, End::To), b"");
    let why = "Nothing sent: the destination station's name is not known yet";
    assert_eq!(view.status, Some((why.to_string(), true)));
    assert_eq!(sent(&mut view, End::From), sequence(JITA_ENCODED));
}

#[test]
fn a_structure_without_a_name_is_said_to_be_one() {
    let mut view = view_of("S1 (structure 1000000000000)", JITA);
    let row = &mut view.results.as_mut().unwrap().rows[0];
    row.from_named = false;
    row.deal.from.location = FIRST_STRUCTURE_ID;
    assert_eq!(sent(&mut view, End::From), b"");
    let why = "Nothing sent: the source is a structure, and its name is not known";
    assert_eq!(view.status, Some((why.to_string(), true)));
    let mut view = view_of(JITA, "S2 (structure 1000000000001)");
    let row = &mut view.results.as_mut().unwrap().rows[0];
    row.to_named = false;
    row.deal.to.location = FIRST_STRUCTURE_ID + 1;
    assert_eq!(sent(&mut view, End::To), b"");
    let why = "Nothing sent: the destination is a structure, and its name is not known";
    assert_eq!(view.status, Some((why.to_string(), true)));
    // The ID before the first structure is a station's.
    let row = &mut view.results.as_mut().unwrap().rows[0];
    row.deal.to.location = FIRST_STRUCTURE_ID - 1;
    send(&mut Vec::new(), &mut view, End::To);
    let why = "Nothing sent: the destination station's name is not known yet";
    assert_eq!(view.status, Some((why.to_string(), true)));
}

#[test]
fn the_stations_of_a_deal_found_gone_or_left_out_are_sent() {
    for state in [
        State::Gone,
        State::Filtered,
        State::Failed,
        State::BelowMinimum,
    ] {
        let mut view = view_of(JITA, AMARR);
        view.results.as_mut().unwrap().rows[0].checked = Some(checked(state));
        let from = sent(&mut view, End::From);
        assert_eq!(from, sequence(JITA_ENCODED), "{state:?}");
        assert_eq!(view.status, Some((SENT_FROM.to_string(), false)));
        let to = sent(&mut view, End::To);
        assert_eq!(to, sequence(AMARR_ENCODED), "{state:?}");
    }
}

#[test]
fn the_selected_deal_is_the_one_sent() {
    let mut view = app(3);
    view.selected = 2;
    let from = clipboard(&sent(&mut view, End::From));
    let name = "From2 VIII - Moon 11 - Prompt Delivery Storage Facility";
    assert_eq!(from, [name]);
    view.reversed = true;
    let to = clipboard(&sent(&mut view, End::To));
    assert_eq!(to, ["To0 IV - Moon 4 - Caldari Navy Assembly Plant"]);
}

#[test]
fn no_deal_sends_and_says_nothing() {
    let mut none = app(0);
    none.status = None;
    for end in [End::From, End::To] {
        assert_eq!(sent(&mut none, end), b"");
        assert_eq!(none.status, None);
    }
}

#[test]
fn no_name_can_write_a_control_character_to_the_terminal() {
    let bad = "A\u{1b}]52;c;ZXZpbA==\u{7}\u{1b}[31m\u{9b}32m\tB\r\nC\u{7f}\u{0}D";
    let mut view = view_of(bad, bad);
    for end in [End::From, End::To] {
        let out = sent(&mut view, end);
        assert_eq!(clipboard(&out), ["A�]52;c;ZXZpbA==��[31m�32m�B��C��D"]);
        let sequence = &out[1..out.len() - 2];
        assert!(!sequence.iter().any(u8::is_ascii_control));
    }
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
        for end in [End::From, End::To] {
            let mut view = view_of(JITA, AMARR);
            send(&mut Broken { takes }, &mut view, end);
            let said = "The terminal could not be written to: no terminal".to_string();
            assert_eq!(view.status, Some((said, true)));
        }
    }
}
