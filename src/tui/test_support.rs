//! What the tests of the view build on.

use super::app::App;
use super::keys::{KeyCode, KeyEvent, KeyModifiers};
use super::row::{Answer, Checked, Results, Row, State};
use crate::deals::flags::Flags;
use crate::deals::{AssetLine, Assets, Deal, Extra, Left, Line, Lot, LotItem, Other, Spot};
use crate::favorites::Favorite;
use crate::graph::tests::world;
use crate::options::{Field, Options, Settings};
use std::collections::BTreeSet;

/// The time in tests of the view, in unix seconds.
pub(crate) const NOW: i64 = 1_700_000_600;

pub(crate) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

pub(crate) fn letter(letter: char) -> KeyEvent {
    key(KeyCode::Char(letter))
}

pub(crate) fn control(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

pub(crate) fn line(type_id: i32, profit: f64) -> Line {
    Line {
        type_id,
        units: 1_234,
        cost: profit * 4.0,
        sale: profit * 5.0,
        profit,
        volume: 617.0,
        highest_ask: 100.25,
        lowest_bid: 150.5,
        bids: Vec::new(),
        flags: Flags::default(),
    }
}

/// A deal of rank `number`, from 0, named after it. Its profit falls with its rank.
pub(crate) fn row(number: usize) -> Row {
    let profit = 50e6 - number as f64 * 1e6;
    let lines = vec![line(1, profit * 0.75), line(2, profit * 0.25)];
    let spot = |system: usize| Spot {
        system: system as i32,
        location: 60_000_000 + system as i64,
    };
    Row {
        from: format!("From{number} VIII - Moon 11 - Prompt Delivery Storage Facility"),
        to: format!("To{number} IV - Moon 4 - Caldari Navy Assembly Plant"),
        from_named: true,
        to_named: true,
        from_system: format!("From{number}"),
        to_system: format!("To{number}"),
        route: vec![
            (format!("From{number}"), 9),
            ("Between".to_string(), 5),
            (format!("To{number}"), 10),
        ],
        items: vec![
            format!("First Item {number}"),
            format!("Second Item {number}"),
        ],
        lot_items: Vec::new(),
        asset_items: Vec::new(),
        others: vec![format!("Other{number} I - Moon 1 - Other Station")],
        of_interest: BTreeSet::new(),
        checked: None,
        deal: Deal {
            from: spot(number),
            to: spot(1000 + number),
            jumps: 2,
            cost: profit * 4.0,
            sale: profit * 5.0,
            profit,
            extra: Extra::default(),
            min_item_roi: 0.0,
            volume: 1234.0,
            lines,
            lots: Vec::new(),
            assets: None,
            as_of: Some(NOW - 60 * (number as i64 + 1)),
            flags: Flags::default(),
            own_tax: None,
            others: vec![Other {
                to: spot(2000 + number),
                jumps: 4,
                profit: profit / 2.0,
                own_tax: None,
            }],
        },
    }
}

/// A deal with one contract of five items, in order of sale value per m3: one needed for the volume
/// that pays, one carried beyond it, one left at the source though a bid takes it, one valued at 0
/// since no bid takes it, and a blueprint copy. The sale of those left is -0.0, as a sum of nothing
/// gave it, which is shown as 0.
pub(crate) fn with_contract() -> Row {
    let item = |type_id: i32, units: u64, carried: u64, needed: u64, sale: f64| LotItem {
        type_id,
        units,
        carried,
        needed,
        sale,
        volume: Some(1.5),
        blueprint_copy: false,
        left: None,
        assembled: 0,
        bids: Vec::new(),
        flags: Flags::default(),
    };
    let items = vec![
        item(11, 10, 10, 4, 5e6),
        LotItem {
            left: Some(Left::NoRoom),
            ..item(12, 100, 50, 0, 1e6)
        },
        LotItem {
            left: Some(Left::NoRoom),
            ..item(13, 20, 0, 0, -0.0)
        },
        LotItem {
            left: Some(Left::NoBuyOrder),
            ..item(14, 1, 0, 0, -0.0)
        },
        LotItem {
            blueprint_copy: true,
            left: Some(Left::BlueprintCopy),
            ..item(15, 1, 0, 0, -0.0)
        },
    ];
    let mut row = row(0);
    row.deal.lots = vec![Lot {
        contract_id: 7_654_321,
        price: 150e6,
        title: Some("Cheap ships".to_string()),
        issuer_id: Some(2_112_000_001),
        expires: NOW + 2 * 86_400 + 3_600,
        items,
        sale: 6e6,
        profit: 25e6,
        volume: 90.0,
        viable: 120.0,
        total_volume: 2_500.0,
        flags: Flags::default(),
    }];
    let names = [
        "Alpha Module",
        "Beta Charge",
        "Gamma Ore",
        "Abyssal Module",
        "Alpha Blueprint",
    ];
    row.lot_items = vec![names.map(str::to_string).to_vec()];
    row
}

/// A deal that carries the assets of the character `Pilot`, of three types: 650 units all carried
/// at a cost of 12.50 a unit, 3 of 1,200 held at no cost, and 1 of 1. It carries the market goods
/// of [`row`] too.
pub(crate) fn with_assets() -> Row {
    let line = |type_id: i32, units: u64, held: u64, value: f64| {
        let price = 20.0;
        AssetLine {
            type_id,
            held,
            units,
            value,
            cost: value * units as f64,
            sale: price * units as f64,
            profit: (price - value) * units as f64,
            volume: units as f64 * 0.5,
            lowest_bid: price,
            bids: Vec::new(),
            flags: Flags::default(),
        }
    };
    let mut row = row(0);
    row.deal.assets = Some(Assets {
        character: 7,
        name: "Pilot".to_string(),
        lines: vec![
            line(21, 650, 650, 12.5),
            line(22, 3, 1_200, 0.0),
            line(23, 1, 1, 7.25),
        ],
    });
    row.asset_items = ["Gamma Rig", "Delta Ore", "Epsilon Filter"]
        .map(str::to_string)
        .to_vec();
    row
}

pub(crate) fn checked(state: State) -> Checked {
    Checked {
        state,
        at: NOW - 12,
        before: [50e6, 200e6, 1234.0],
        after: (state != State::Gone && state != State::Filtered).then_some([40e6, 200e6, 1234.0]),
        changes: Vec::new(),
        lots: Vec::new(),
        lot_names: Default::default(),
        assets: Vec::new(),
        assets_problem: None,
        without: None,
        problems: Vec::new(),
        items: (2, 2),
        earlier: None,
    }
}

/// The texts that were sent to the clipboard in what was written to a terminal.
pub(crate) fn clipboard(bytes: &[u8]) -> Vec<String> {
    let written = String::from_utf8(bytes.to_vec()).unwrap();
    let parts = written.split("\u{1b}]52;c;").skip(1);
    parts
        .map(|part| String::from_utf8(decode(part.split_once("\u{1b}\\").unwrap().0)).unwrap())
        .collect()
}

/// What is encoded in base64.
fn decode(text: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    assert_eq!(text.len() % 4, 0, "{text}");
    let mut bytes = Vec::new();
    let (mut held, mut bits) = (0u32, 0);
    for byte in text.trim_end_matches('=').bytes() {
        let value = alphabet.iter().position(|letter| *letter == byte);
        held = (held << 6 | value.unwrap() as u32) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
        }
    }
    bytes
}

pub(crate) fn settings(cargo: &str) -> Settings {
    let mut settings = Settings::default();
    settings.set(Field::Cargo, Some(cargo));
    settings
}

pub(crate) fn results(count: usize) -> Results {
    let settings = settings("60k");
    Results {
        rows: (0..count).map(row).collect(),
        options: Options::parse(&settings, &world(&[(1, 0.9, 1)], &[]), true).unwrap(),
        settings,
        pairs: 3147,
        filled: 64,
        taken: Some((NOW - 600, NOW - 120)),
        warnings: Vec::new(),
        books: 2,
        failed_books: 0,
    }
}

/// The view with a list of deals on screen.
pub(crate) fn app(count: usize) -> App {
    let mut app = App::new(settings("60k"));
    app.finished(results(count), "found".to_string());
    app
}

/// The favorite of the deal of rank `number`, named after it, last seen `number + 1` hours before
/// [`NOW`].
pub(crate) fn favorite(number: usize) -> Favorite {
    let deal = row(number).deal;
    let names = (format!("Source{number}"), format!("Sink{number}"));
    let mut favorite = Favorite::from_deal(&deal, names.0, names.1, NOW);
    favorite.figures.seen = NOW - 3_600 * (number as i64 + 1);
    favorite
}

/// A view of six deals whose favorites are those of these ranks, in this order, each answered by
/// the search with its deal in the list, as a search that covered them leaves them.
pub(crate) fn with_favorites(ranks: &[usize]) -> App {
    let mut app = app(6);
    for rank in ranks {
        assert!(app.favorites.mark(favorite(*rank)));
        let row = row(*rank);
        let answer = Answer { row, covered: true };
        app.answers.insert(answer.pair(), answer);
    }
    app
}
