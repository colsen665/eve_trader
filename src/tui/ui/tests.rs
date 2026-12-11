use super::*;
use crate::deals::change::{Change, Figures};
use crate::deals::flags::Flags;
use crate::deals::tax::OwnTax;
use crate::engine::Filter;
use crate::engine::Step;
use crate::esi::markets::Side;
use crate::graph::tests::world;
use crate::market::fetch::Progress;
use crate::options::Options;
use crate::presets::Preset;
use crate::tui::app::Action;
use crate::tui::form::{Form, hint, label};
use crate::tui::keys::{KeyCode, KeyEvent};
use crate::tui::menu::{Leaf, Then};
use crate::tui::row::{Answer, Checked, Without};
use crate::tui::test_support::{
    NOW, app, checked, control, favorite, key, letter, line, row, settings, with_assets,
    with_contract, with_favorites,
};
use crate::tui::waypoint::{Dialog, Jumps, Known, Pilot};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn stats() -> ClientStats {
    ClientStats {
        in_flight: 4,
        waiting: 30,
        retries: 2,
        ..ClientStats::default()
    }
}

/// The screen as text, row by row, and how it was laid out.
fn screen(app: &App, width: u16, height: u16) -> (Vec<String>, Layout) {
    let statics = world(&[(1, 0.9, 1)], &[]);
    let budget = Budget {
        group: "market-order".to_string(),
        remaining: 11_000,
        limit: 12_000,
        window: "15m".to_string(),
    };
    let limit = ErrorLimit::Left {
        errors: 98,
        resets_in: 41,
    };
    screen_with(app, width, height, &statics, &stats(), Some(budget), limit)
}

fn screen_with(
    app: &App,
    width: u16,
    height: u16,
    statics: &StaticData,
    stats: &ClientStats,
    orders_budget: Option<Budget>,
    orders_error_limit: ErrorLimit,
) -> (Vec<String>, Layout) {
    let info = Info {
        statics,
        stats,
        orders_budget,
        orders_error_limit,
        now: NOW,
        page: false,
    };
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut layout = Layout::default();
    terminal
        .draw(|frame| layout = draw(frame, app, &info))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rows = (0..height)
        .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect())
        .collect();
    (rows, layout)
}

fn text(app: &App, width: u16, height: u16) -> String {
    screen(app, width, height).0.join("\n")
}

/// The text with every run of spaces, line breaks, and frames made one space.
fn flat(text: &str) -> String {
    let plain = text.replace(['│', '\n'], " ");
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has(text: &str, part: &str) {
    assert!(flat(text).contains(part), "no '{part}' in:\n{text}");
}

fn has_not(text: &str, part: &str) {
    assert!(!flat(text).contains(part), "'{part}' in:\n{text}");
}

fn first_row(app: &mut App) -> &mut Row {
    &mut app.results.as_mut().unwrap().rows[0]
}

/// Every row of the details, joined.
fn all_details(row: &Row, width: usize) -> String {
    use unicode_width::UnicodeWidthStr;
    let lines = details::lines(row, width, NOW, 0.0);
    for (text, _) in &lines {
        assert!(text.width() <= width, "wider than {width}: {text}");
    }
    let rows: Vec<String> = lines.into_iter().map(|(text, _)| text).collect();
    rows.join("\n")
}

const SIZES: [(u16, u16); 2] = [(80, 24), (120, 40)];

#[test]
fn the_list_shows_every_figure_of_a_deal() {
    let mut app = app(3);
    first_row(&mut app).deal.flags = Flags {
        price: true,
        new: true,
        ..Flags::default()
    };
    for (width, height) in SIZES {
        let text = text(&app, width, height);
        has(&text, "jumps sec m3 cost profit /jump ROI flags age");
        has(&text, "2 0.5 1.23k 200M 50.0M 25.0M 25.0% PN 1m");
        has(&text, "2 0.5 1.23k 196M 49.0M 24.5M 25.0% 2m");
        has(&text, "Deals by profit per jump, 1 of 3");
        has(&text, "Data 2m to 10m old, 3 deals of 3,147 pairs");
        has(&text, "any (0.5..) to any (0.5..), route 0.5");
        has(&text, "60k m3, min profit 1M, accounting 0");
        has_not(&text, "EHP");
        has_not(&text, "warning");
    }
}

#[test]
fn the_settings_on_screen_are_those_of_the_deals() {
    let mut app = app(1);
    let results = app.results.as_mut().unwrap();
    for (field, text) in [
        (Field::From, "The Forge"),
        (Field::To, "Domain"),
        (Field::FromSecurity, "0.9.."),
        (Field::ToSecurity, "any"),
        (Field::RouteSecurity, "0.4"),
        (Field::MaxJumps, "12"),
        (Field::Budget, "2B"),
        (Field::Collateral, "3B"),
        (Field::MinProfit, "5M"),
        (Field::MinRoi, "7"),
        (Field::Accounting, "4"),
        (Field::SkipBids, "1"),
        (Field::MinBids, "2"),
        (Field::MinVolume, "1500"),
        (Field::MaxSpread, "20"),
        (Field::MinImbalance, "-50"),
    ] {
        results.settings.set(field, Some(text));
    }
    let statics = StaticData::default();
    results.settings.set(Field::From, None);
    results.settings.set(Field::To, None);
    results.settings.set_flag(Field::Structures, true);
    results.settings.set_flag(Field::HideFlagged, true);
    results.options = Options::parse(&results.settings, &statics, true).unwrap();
    results.settings.set(Field::From, Some("The Forge"));
    results.settings.set(Field::To, Some("Domain"));
    app.settings = settings("1");
    for (width, height) in SIZES {
        let text = text(&app, width, height);
        has(
            &text,
            "The Forge (0.9..) to Domain (any), route 0.4, at most 12 jumps, with structures",
        );
        has(
            &text,
            "60k m3, budget 2B, collateral 3B, min profit 5M, min ROI 7, accounting 4",
        );
        has(
            &text,
            "Bids: 1 best skipped, at least 2, at least 1,500 units",
        );
        has(&text, "flagged items hidden");
    }
    has(
        &text(&app, 120, 40),
        "spread at most 20%, imbalance at least -50%",
    );
    has_not(&text(&app, 120, 40), "item ROI");
    // The least return of each unit is named after the minimum return when it is set (ADR 0035).
    let results = app.results.as_mut().unwrap();
    results.settings.set(Field::MinItemRoi, Some("0.3"));
    has(
        &text(&app, 120, 40),
        "60k m3, budget 2B, collateral 3B, min profit 5M, min ROI 7, min item ROI 0.3, accounting 4",
    );
    // At 80 columns the line is cut where it is longer, as it is for the others; alone it fits.
    for field in [Field::Budget, Field::Collateral, Field::MinRoi] {
        app.results.as_mut().unwrap().settings.set(field, None);
    }
    has(
        &text(&app, 80, 24),
        "60k m3, min profit 5M, min item ROI 0.3, accounting 4",
    );
}

#[test]
fn one_age_is_shown_where_all_the_data_is_of_one() {
    let mut app = app(1);
    let results = app.results.as_mut().unwrap();
    results.taken = Some((NOW - 125, NOW - 121));
    has(&text(&app, 80, 24), "Data 2m old, 1 deals");
    app.results.as_mut().unwrap().taken = None;
    has(&text(&app, 80, 24), "unknown age");
}

/// Where the figures of a list start and end, checked against its header on every row.
fn check_columns(app: &App, width: u16) {
    let (rows, layout) = screen(app, width, 40);
    let at = rows
        .iter()
        .position(|row| row.contains(" jumps "))
        .expect("a header");
    let letters = |row: &str| row.chars().collect::<Vec<char>>();
    let header = letters(&rows[at]);
    // The columns end where the words of the header do.
    let start = rows[at]
        .find("jumps")
        .map(|byte| rows[at][..byte].chars().count());
    let ends: Vec<usize> = (start.unwrap()..header.len())
        .filter(|&x| header[x] != ' ' && header.get(x + 1).is_none_or(|next| *next == ' '))
        .collect();
    assert_eq!(ends.len(), 9, "{}", rows[at]);
    for (position, text) in rows[at + 1..].iter().take(layout.table).enumerate() {
        let Some(row) = app.row_at(position) else {
            break;
        };
        let shown = letters(text);
        let mut from = start.unwrap() - 1;
        for (figure, end) in table::figures(row, NOW).iter().zip(&ends) {
            let cell: String = shown[from..=*end].iter().collect();
            assert_eq!(cell.trim(), figure, "at {width}: {text}");
            assert!(
                figure.is_empty() || shown[*end] != ' ',
                "not to the right at {width}: {text}"
            );
            from = end + 1;
        }
    }
}

#[test]
fn columns_are_aligned_at_every_width() {
    let mut app = app(12);
    let rows = &mut app.results.as_mut().unwrap().rows;
    rows[2].deal.profit = 3.2e12;
    rows[3].deal.jumps = 104;
    rows[4].route = vec![("Low".to_string(), -10)];
    rows[5].deal.as_of = None;
    rows[6].deal.flags = Flags {
        price: true,
        single: true,
        new: true,
        structure: true,
    };
    rows[7].from = "Short".to_string();
    rows[8].from_system = "A System With A Name That Is Far Too Long".to_string();
    rows[9].deal.cost = 1.0;
    for width in MIN_WIDTH..=160 {
        check_columns(&app, width);
        let (rows, _) = screen(&app, width, 24);
        assert!(
            rows.iter()
                .all(|row| row.chars().count() == usize::from(width))
        );
    }
    has(&text(&app, 120, 24), "1.67M%");
    let narrow = text(&app, 80, 24);
    has(&narrow, "from sys");
    has(&narrow, "From0 To0 2 0.5");
    has(&text(&app, 160, 40), "Short To7 IV");
}

#[test]
fn two_stations_never_look_the_same_in_the_list() {
    let mut app = app(3);
    let rows = &mut app.results.as_mut().unwrap().rows;
    for (row, name) in rows.iter_mut().zip(["Assembly", "Testing", "Assembly"]) {
        row.from = format!("Jita IV - Moon 4 - Caldari Navy Very Long {name} Plant Of The State");
        row.to = format!("Amarr VIII - Moon 4 - Emperor Family Very Long {name} Academy");
    }
    for width in MIN_WIDTH..=160 {
        let (shown, _) = screen(&app, width, 24);
        let listed: Vec<&String> = shown.iter().filter(|row| row.contains("1.23k")).collect();
        let start = |row: &str| {
            row.chars()
                .take(usize::from(width) - 60)
                .collect::<String>()
        };
        let names: Vec<String> = listed.iter().map(|row| start(row)).collect();
        let systems = shown.iter().any(|row| row.contains("from sys"));
        assert_eq!(names.len(), 3);
        assert_ne!(names[0], names[1], "at {width}");
        assert_eq!(names[0] == names[2], !systems, "at {width}");
    }
}

#[test]
fn nothing_panics_at_any_size() {
    let mut views: Vec<App> = vec![app(0), app(1), app(40)];
    let mut help = app(3);
    help.on_key(letter('?'));
    let mut warned = app(3);
    warned.results.as_mut().unwrap().warnings = vec!["long ".repeat(200)];
    warned.on_key(letter('w'));
    let mut finding = app(3);
    finding.on_key(letter('/'));
    let mut scanning = app(3);
    scanning.started(Job::Scan, "Scanning".to_string(), 4);
    for number in 0..80 {
        scanning.push_log(format!("line {number}"));
    }
    let mut filters = App::new(settings("60k"));
    filters.form.as_mut().unwrap().note = Some("note ".repeat(300));
    let mut display = app(3);
    display.on_key(letter('v'));
    let mut scrolled = app(40);
    scrolled.detail_scroll = 9999;
    scrolled.selected = 39;
    let mut order = app(1);
    many_items(first_row(&mut order), 60);
    order.on_key(letter('e'));
    let mut order_scrolled = app(3);
    long_names(first_row(&mut order_scrolled));
    first_row(&mut order_scrolled).checked = Some(checked(State::Failed));
    order_scrolled.on_key(letter('e'));
    order_scrolled.popup_scroll = 9999;
    views.extend([help, warned, finding, scanning, filters, display, scrolled]);
    views.extend([order, order_scrolled]);
    for view in &views {
        for width in MIN_WIDTH..=160 {
            screen(view, width, 24);
        }
        for width in [1, 2, 79, 80, 120, 240] {
            for height in [1, 2, 23, 24, 25, 40, 100] {
                screen(view, width, height);
            }
        }
    }
}

#[test]
fn a_terminal_that_is_too_small_is_told_the_size_it_needs() {
    let app = app(3);
    for (width, height) in [(79, 24), (80, 23), (20, 5)] {
        let shown = text(&app, width, height);
        has(&shown, "too small");
        has(&shown, "80x24");
        has_not(&shown, "Deals");
    }
    has_not(&text(&app, 80, 24), "too small");
}

#[test]
fn the_selected_deal_is_on_screen_and_marked() {
    let mut app = app(40);
    for selected in [0, 7, 20, 39] {
        app.selected = selected;
        let (rows, layout) = screen(&app, 120, 30);
        let shown = rows
            .iter()
            .filter(|row| row.contains(&format!("From{selected} VIII")));
        assert!(shown.count() >= 2, "in the list and in the details");
        assert!(layout.table >= 5);
    }
    let statics = StaticData::default();
    let info = Info {
        statics: &statics,
        stats: &stats(),
        orders_budget: None,
        orders_error_limit: ErrorLimit::Unanswered,
        now: NOW,
        page: false,
    };
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    app.selected = 1;
    terminal
        .draw(|frame| {
            draw(frame, &app, &info);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let reversed = |y: u16| {
        let style = buffer[(5, y)].style();
        style
            .add_modifier
            .contains(ratatui::style::Modifier::REVERSED)
    };
    let marked: Vec<u16> = (0..30).filter(|y| reversed(*y)).collect();
    assert_eq!(
        marked,
        [6],
        "the header, the title, the head, and the first"
    );
}

#[test]
fn a_list_turned_round_says_so() {
    let mut app = app(3);
    app.on_key(letter('S'));
    let (rows, _) = screen(&app, 120, 30);
    has(&rows.join("\n"), "worst of them first, 3 of 3");
    let first = rows.iter().position(|row| row.contains("From2 VIII"));
    let last = rows.iter().position(|row| row.contains("From0 VIII"));
    assert!(first.unwrap() < last.unwrap());
}

#[test]
fn every_sort_is_named() {
    for (text, name) in [
        ("jump", "profit per jump"),
        ("profit", "profit"),
        ("roi", "ROI"),
        ("m3", "profit per m3"),
    ] {
        let mut app = app(1);
        let options = &mut app.results.as_mut().unwrap().options;
        options.params.sort = SortKey::parse(text).unwrap();
        has(
            &self::text(&app, 80, 24),
            &format!("Deals by {name}, 1 of 1"),
        );
    }
}

fn many_items(row: &mut Row, count: i32) {
    row.items = (0..count).map(|number| format!("Item {number}!")).collect();
    row.deal.lines = (0..count).map(|number| line(number, 1e6)).collect();
    for (number, line) in row.deal.lines.iter_mut().enumerate() {
        line.units = 1_000 + number as u64;
    }
}

/// Two items whose names differ in their last letter only, after more than any column has.
fn long_names(row: &mut Row) {
    let long =
        "An Item Whose Name Is Longer Than Any Column That A Table Could Ever Have Room For Type";
    row.items = vec![format!("{long} A"), format!("{long} B")];
}

#[test]
fn the_details_have_every_name_in_full_at_every_width() {
    let mut view = row(0);
    long_names(&mut view);
    view.others = vec![
        "Other I - Moon 1 - A Station With A Name That Is Long Enough To Be Wrapped Here A".into(),
        "Other I - Moon 1 - A Station With A Name That Is Long Enough To Be Wrapped Here B".into(),
    ];
    view.deal.others = vec![view.deal.others[0]; 2];
    for width in 80..=160 {
        let text = flat(&all_details(&view, width));
        for name in [&view.from, &view.to]
            .into_iter()
            .chain(&view.items)
            .chain(&view.others)
        {
            assert!(text.contains(name.as_str()), "{name} at {width}: {text}");
        }
        assert!(text.contains("From0 0.9 > Between 0.5 > To0 1.0"), "{text}");
    }
}

#[test]
fn every_row_of_the_details_can_be_scrolled_to() {
    let mut app = app(1);
    let row = first_row(&mut app);
    many_items(row, 60);
    for (width, height) in SIZES {
        app.detail_scroll = 0;
        app.focus = Pane::Details;
        let mut seen = String::new();
        for page in 0.. {
            assert!(page < 50, "it never ends");
            let (rows, layout) = screen(&app, width, height);
            app.set_layout(layout);
            seen.push_str(&rows.join("\n"));
            let before = app.detail_scroll;
            app.on_key(key(KeyCode::PageDown));
            if app.detail_scroll == before {
                break;
            }
        }
        for number in 0..60 {
            assert!(seen.contains(&format!("Item {number}!")), "{number}");
        }
        assert!(seen.contains("> To0 1.0"), "the route is last");
        assert!(seen.contains("Other delivery places"));
        has(&seen, "Details, rows 1 to");
    }
}

#[test]
fn the_items_are_listed_with_their_limits() {
    let mut view = row(0);
    view.deal.lines[1].flags.price = true;
    view.route[1].1 = 4;
    let wide = all_details(&view, 120);
    has(&wide, "item units buy up to sell down to profit m3 flags");
    has(&wide, "First Item 0 1,234 100.25 150.50 37.5M 617.0");
    has(&wide, "Second Item 0 1,234 100.25 150.50 12.5M 617.0 P");
    has(
        &wide,
        "Profit 50.0M (25.0M per jump), cost 200M, ROI 25.0%, sells for 250M, 1,234.0 m3",
    );
    has(&wide, "2 jumps, lowest security 0.4, data 1m old");
    has(
        &wide,
        "Other0 I - Moon 1 - Other Station, 4 jumps, profit 25.0M",
    );
    // Every item has one row, with its figures under the header's.
    let rows: Vec<&str> = wide.lines().filter(|row| row.contains("1,234 ")).collect();
    assert_eq!(rows.len(), 2);
    let head = wide.lines().find(|row| row.contains("buy up to")).unwrap();
    for (name, value) in [
        ("units", "1,234"),
        ("buy up to", "100.25"),
        ("down to", "150.50"),
    ] {
        let end = head.find(name).unwrap() + name.len();
        for row in &rows {
            assert_eq!(&row[end - value.len()..end], value, "{name}: {row}");
        }
    }
    // Where a name leaves no room beside it, the figures are on a row of their own.
    long_names(&mut view);
    let narrow = all_details(&view, 80);
    has(&narrow, "Type A 1,234 100.25 150.50 37.5M 617.0 An Item");
}

/// Half of the usual tax at Accounting 1, the level whose rates have the most digits.
const OWN_TAX: OwnTax = OwnTax {
    rate: 0.033375,
    usual: 0.06675,
    end: 1_809_907_200,
};

#[test]
fn a_tax_that_is_not_the_usual_one_is_said() {
    let said = "ales tax 3.3375% instead of 6.675% before 2027-05-10, unverified";
    for width in [80, 120] {
        let mut view = row(0);
        has_not(&all_details(&view, width), "ales tax");
        view.deal.own_tax = Some(OWN_TAX);
        let lines: Vec<String> = details::lines(&view, width, NOW, 0.0)
            .into_iter()
            .map(|(text, _)| text)
            .collect();
        let profit = lines.iter().position(|text| text.starts_with("Profit "));
        assert!(
            lines[profit.unwrap()..].contains(&format!("S{said}")),
            "on a row of its own: {lines:?}"
        );
        assert_eq!(flat(&lines.join("\n")).matches(said).count(), 1);
        view.deal.own_tax = None;
        view.deal.others[0].own_tax = Some(OWN_TAX);
        let other = format!("4 jumps, profit 25.0M, s{said}");
        let text = all_details(&view, width);
        has(&text, &other);
        assert_eq!(flat(&text).matches(said).count(), 1);
    }
}

#[test]
fn the_flags_are_spelled_out() {
    let mut view = row(0);
    has_not(&all_details(&view, 80), "Flags");
    view.deal.flags = Flags {
        price: true,
        single: true,
        new: true,
        structure: true,
    };
    has(
        &all_details(&view, 80),
        "Flags P1NS: a bid above 3 times the average price, a single buy order in the region, \
         a buy order under an hour old, a player structure",
    );
}

#[test]
fn a_recheck_is_shown_with_what_changed() {
    let figures = Figures {
        units: 1_000,
        highest_ask: 10.0,
        lowest_bid: 20.0,
        profit: 5e6,
    };
    let change = |before, after| Change {
        type_id: 1,
        before,
        after,
    };
    let dearer = Figures {
        units: 900,
        highest_ask: 11.5,
        lowest_bid: 19.0,
        profit: 4e6,
    };
    let mut view = row(0);
    view.checked = Some(Checked {
        changes: vec![
            ("Wheat".to_string(), change(Some(figures), Some(dearer))),
            ("Water".to_string(), change(Some(figures), None)),
            ("Coal".to_string(), change(None, Some(figures))),
        ],
        problems: vec!["Iron: the sell orders could not be fetched".to_string()],
        ..checked(State::Changed)
    });
    for width in [80, 120] {
        let text = all_details(&view, width);
        has(&text, "Re-checked 12s ago: it changed");
        has(
            &text,
            "Before: profit 50.0M, cost 200M, 1,234.0 m3. Now: profit 40.0M, cost 200M, 1,234.0 m3",
        );
        has(
            &text,
            "Wheat: units 1,000 to 900, buy up to 10.00 to 11.50, sell down to 20.00 to 19.00, \
             profit 5.00M to 4.00M",
        );
        has(
            &text,
            "Water: no longer carried, was 1,000 units, buy up to 10.00, sell down to 20.00, profit 5.00M",
        );
        has(&text, "Coal: new, 1,000 units, buy up to 10.00");
        has(&text, "! Iron: the sell orders could not be fetched");
    }
    // Only what differs is named.
    let units = Figures {
        units: 900,
        ..figures
    };
    view.checked = Some(Checked {
        changes: vec![("Wheat".to_string(), change(Some(figures), Some(units)))],
        ..checked(State::Changed)
    });
    let text = all_details(&view, 120);
    has(&text, "Wheat: units 1,000 to 900 From");
}

fn without(by: Filter, meets_minimums: bool, flags: &str) -> Option<Without> {
    Some(Without {
        by,
        totals: [45e6, 210e6, 1300.0],
        meets_minimums,
        flags: flags.to_string(),
    })
}

#[test]
fn a_filtered_haul_says_by_what_and_that_its_figures_are_without_the_filters() {
    let figures = |units| Figures {
        units,
        highest_ask: 10.0,
        lowest_bid: 20.0,
        profit: 5e6,
    };
    let change = Change {
        type_id: 1,
        before: Some(figures(5)),
        after: Some(figures(4)),
    };
    for width in [80, 120] {
        let show = |by, meets, flags: &str, changes: Vec<(String, Change)>| {
            let mut view = row(0);
            view.checked = Some(Checked {
                without: without(by, meets, flags),
                changes,
                ..checked(State::Filtered)
            });
            all_details(&view, width)
        };
        let text = show(Filter::FLAGS, true, "N", Vec::new());
        has(
            &text,
            "Left out by: flag toggle (F). Only without your filters: profit 45.0M, cost 210M, \
             1,300.0 m3, flags N As it was",
        );
        has(
            &text,
            "Before: profit 50.0M, cost 200M, 1,234.0 m3. Now: nothing that your filters allow",
        );
        has_not(&text, "gone");
        let text = show(Filter::BIDS, true, "", Vec::new());
        has(&text, "Left out by: bid filters (v). Only without");
        has(
            &text,
            "1,300.0 m3 As it was before the re-check, and cannot be counted on now: From",
        );
        has_not(&text, "items, only without");
        let text = show(Filter::NPC, true, "", Vec::new());
        has(
            &text,
            "Left out by: NPC buy orders left out (v). Only without your filters",
        );
        let text = show(Filter::of(false, true, true), true, "", Vec::new());
        has(&text, "Left out by: bids (v) and NPC buy orders (v). Only");
        let text = show(Filter::of(true, true, true), true, "", Vec::new());
        has(
            &text,
            "Left out by: flags (F), bids (v) and NPC buy orders (v). Only",
        );
        let text = show(
            Filter::of(true, true, false),
            false,
            "",
            vec![("Wheat".into(), change)],
        );
        has(&text, "Left out by: flags (F) and bids (v). Only without");
        has(
            &text,
            "1,300.0 m3, which does not meet the minimum profit or ROI either",
        );
        has(
            &text,
            "What changed in its items, only without your filters: Wheat: units 5 to 4",
        );
    }
}

#[test]
fn a_haul_kept_below_the_minimums_by_a_filter_says_so() {
    let mut view = row(0);
    view.checked = Some(Checked {
        without: without(Filter::BIDS, true, ""),
        ..checked(State::BelowMinimum)
    });
    let text = all_details(&view, 80);
    has(
        &text,
        "Below them because of: bid filters (v). Only without your filters: profit 45.0M",
    );
    has(&text, "Now: profit 40.0M");
    has_not(&text, "As it was before");
    view.checked = Some(checked(State::Gone));
    has_not(&all_details(&view, 80), "without your filters");
    has(&all_details(&view, 80), "As it was before");
}

#[test]
fn the_details_say_how_many_items_were_rechecked_when_not_all() {
    let partly = "1 of 2 items were re-checked. The others keep the orders that were here, since a \
                  listing of each could not be replaced";
    for state in [
        State::Partly,
        State::Changed,
        State::BelowMinimum,
        State::Gone,
    ] {
        let mut view = row(0);
        view.checked = Some(Checked {
            items: (1, 2),
            problems: vec!["T2: the buy orders in R2 are older than those here".to_string()],
            ..checked(state)
        });
        let text = all_details(&view, 80);
        has(&text, partly);
        has(&text, "! T2: the buy orders in R2 are older");
        let lines = details::lines(&view, 80, NOW, 0.0);
        let line = lines
            .iter()
            .find(|(text, _)| text.starts_with("1 of 2"))
            .unwrap();
        assert_eq!(line.1, Style::new().yellow(), "{state:?}");
    }
    for (state, items) in [(State::Same, (2, 2)), (State::Failed, (0, 2))] {
        let mut view = row(0);
        view.checked = Some(Checked {
            items,
            ..checked(state)
        });
        has_not(&all_details(&view, 80), "items were re-checked");
    }
    let mut view = row(0);
    view.checked = Some(checked(State::Partly));
    let head = details::checked_head(view.checked.as_ref().unwrap(), NOW);
    assert_eq!(head.1, Style::new().yellow().bold());
}

#[test]
fn every_outcome_of_a_recheck_is_told_apart() {
    let cases = [
        (State::Same, "nothing changed", "= "),
        (
            State::Partly,
            "nothing changed in the items that could be re-checked",
            "~ ",
        ),
        (State::Changed, "it changed", "* "),
        (State::BelowMinimum, "no longer meets the minimum", "- "),
        (
            State::Filtered,
            "it is still profitable, but your filters leave it out. What it was is below",
            "f ",
        ),
        (State::Gone, "it is gone", "x "),
        (State::Failed, "nothing could be fetched", "! "),
    ];
    for (state, said, mark) in cases {
        let mut app = app(2);
        first_row(&mut app).checked = Some(checked(state));
        let (rows, _) = screen(&app, 120, 40);
        has(&rows.join("\n"), said);
        let listed = rows.iter().find(|row| row.contains("1.23k")).unwrap();
        assert!(listed.starts_with(mark), "{state:?}: {listed}");
        let other = rows.iter().filter(|row| row.contains("1.23k")).nth(1);
        assert!(other.unwrap().starts_with("  "), "not re-checked");
    }
}

#[test]
fn warnings_have_a_line_of_their_own_and_a_popup() {
    let mut app = app(3);
    let results = app.results.as_mut().unwrap();
    results.warnings = vec![
        "The Forge sell orders are incomplete: 3 pages failed, the first with a long error".into(),
        "Domain buy orders are from different snapshots".into(),
        format!("station names could not be fetched: {}end", "x ".repeat(90)),
    ];
    results.failed_books = 1;
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        has(
            &shown,
            "3 warnings (w), 1 of 2 books failed or are incomplete: The Forge",
        );
    }
    app.on_key(letter('w'));
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        has(&shown, "3 pages failed, the first with a long error");
        has(&shown, "Domain buy orders are from different snapshots");
        has(&shown, "x end");
    }
    app.results.as_mut().unwrap().warnings.clear();
    app.push_log("a log line".to_string());
    let shown = text(&app, 80, 24);
    has(&shown, "There are no warnings");
    has(&shown, "a log line");
    app.on_key(key(KeyCode::Esc));
    let results = app.results.as_mut().unwrap();
    results.warnings = vec!["only one".to_string()];
    results.failed_books = 0;
    has(&text(&app, 80, 24), "1 warning (w): only one");
}

#[test]
fn a_failed_book_does_not_look_like_an_empty_market() {
    let mut app = app(0);
    let empty = text(&app, 80, 24);
    has(&empty, "No deal meets the limits");
    has_not(&empty, "could not be fetched");
    app.results.as_mut().unwrap().failed_books = 2;
    let failed = text(&app, 80, 24);
    has(
        &failed,
        "2 of 2 books could not be fetched in full, so deals may be missing",
    );
}

#[test]
fn the_filters_fit_with_their_hints_and_a_mistake() {
    let statics = world(&[(1, 0.9, 1)], &[]);
    let mut app = App::new(settings("60k"));
    let fields = FormKind::Filters.fields();
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        // At 80x24 the 20 fields and the hint do not fit: the last three are below (P19-5).
        let below = if height == 24 { 3 } else { 0 };
        for &field in &fields[..fields.len() - below] {
            let name = crate::tui::form::label(field);
            has(&shown, name);
            let hint = crate::tui::form::hint(field);
            assert!(flat(&shown).contains(hint), "{hint} is cut at {width}");
        }
        match below {
            0 => has_not(&shown, "more"),
            _ => has(&shown, "↓ 3 more"),
        }
        has(&shown, "60k");
        has(&shown, "[ ] no");
    }
    let form = app.form.as_mut().unwrap();
    let form_settings = form_with(form, Field::To, "A Place That Is Not There At All");
    form.set_mistakes(Options::parse(&form_settings, &statics, true).unwrap_err());
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        // In full under the form at both sizes, as before P11-13 (P15-2).
        let said = "there is no region or system 'A Place That Is Not There At All'";
        has(&shown, &format!("To: {said}"));
        has(&shown, "… Is Not There At All_");
    }
    app.form.as_mut().unwrap().note = Some("The saved settings are not used".to_string());
    has(&text(&app, 80, 24), "The saved settings are not used");
}

fn form_with(form: &mut Form, field: Field, text: &str) -> Settings {
    form.focus = field;
    form.clear();
    text.chars().for_each(|letter| form.type_char(letter));
    form.settings(&Settings::default())
}

#[test]
fn the_focused_field_and_a_toggle_are_marked() {
    let mut app = App::new(settings("60k"));
    let form = app.form.as_mut().unwrap();
    form.focus = Field::Structures;
    form.type_char(' ');
    let shown = text(&app, 80, 24);
    has(&shown, "> Structures [x] yes");
    has(&shown, "Docking is not checked");
    has_not(&shown, "> From");
}

#[test]
fn the_display_form_says_what_is_fetched_and_what_is_not_verified() {
    let mut app = app(3);
    app.on_key(letter('v'));
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        for &field in FormKind::Display.fields() {
            has(&shown, crate::tui::form::label(field));
            has(&shown, crate::tui::form::hint(field));
        }
        has(&shown, "which is not verified in game");
        has(&shown, "Those that are not in memory are fetched");
        has_not(&shown, "Cargo");
    }
}

fn plan(tokens: u64, remaining: u32) -> Step {
    Step::Scan(Progress::Planned {
        pages: tokens / 2,
        tokens,
        budget: Some(Budget {
            group: "market-order".to_string(),
            remaining,
            limit: 12_000,
            window: "15m".to_string(),
        }),
    })
}

#[test]
fn a_scan_shows_its_pages_tokens_budget_and_errors() {
    let mut app = App::new(settings("60k"));
    app.started(Job::Scan, "Scanning 80 region books".to_string(), 4);
    app.on_step(Step::Scan(Progress::Counting {
        done: 12,
        total: 80,
    }));
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        has(&shown, "Scanning 80 region books");
        has(&shown, "First pages 12 of 80");
        has(&shown, "Plan known when every first page is in");
        has_not(&shown, "Pacing");
    }
    app.on_step(plan(3_074, 11_000));
    app.on_step(Step::Scan(Progress::Fetching {
        done: 384,
        total: 1_537,
    }));
    app.on_step(Step::Scan(Progress::Again {
        region: 1,
        side: Side::Sell,
        pages: 3,
    }));
    app.on_step(Step::Scan(Progress::Again {
        region: 1,
        side: Side::Buy,
        pages: 1,
    }));
    app.push_log("[RATE LIMIT] holding requests for 60s".to_string());
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        has(&shown, "Plan 1,537 more pages, at most 3,074 tokens");
        has(
            &shown,
            "Budget 11,000 of 12,000 tokens left per 15m (market-order)",
        );
        has(&shown, "Pacing Not needed");
        has(&shown, "Pages 384 of 1,537, 24%");
        has(
            &shown,
            "Requests 4 in flight, 30 waiting, 2 retries, 0 errors",
        );
        has(
            &shown,
            "Error limit 98 errors left, the window resets in 41 s",
        );
        has(
            &shown,
            "Refetch R1 sell: 3 pages are from an older snapshot, fetching them again",
        );
        has(
            &shown,
            "Refetch R1 buy: 1 page is from an older snapshot, fetching it again",
        );
        has(&shown, "holding requests for 60s");
        has(&shown, "Esc stops");
        has_not(&shown, "Deals");
    }
    app.on_step(Step::Averages);
    has(&text(&app, 80, 24), "Now Reading the average prices");
    app.on_step(Step::Grouping);
    has(&text(&app, 80, 24), "Now Sorting the orders");
}

#[test]
fn a_scan_that_has_to_be_paced_says_so() {
    let mut app = App::new(settings("60k"));
    app.started(Job::Extend, "Fetching".to_string(), 4);
    app.on_step(plan(3_074, 3_000));
    has(
        &text(&app, 80, 24),
        "Pacing More than is left, so the scan waits",
    );
    let low = Budget {
        group: "market-order".to_string(),
        remaining: 1_199,
        limit: 12_000,
        window: "15m".to_string(),
    };
    let statics = StaticData::default();
    let stats = ClientStats::default();
    let show_with = |budget, limit| {
        let (rows, _) = screen_with(&app, 80, 24, &statics, &stats, budget, limit);
        rows.join("\n")
    };
    let show = |budget| show_with(budget, ErrorLimit::Unanswered);
    has(&show(Some(low.clone())), "requests are spaced out");
    has_not(
        &show(Some(Budget {
            remaining: 1_200,
            ..low
        })),
        "spaced out",
    );
    let unknown = show(None);
    has(&unknown, "Budget ESI has not said yet");
    has(
        &unknown,
        "Error limit Not known until an order request is answered",
    );
    let none = show_with(None, ErrorLimit::NotSent);
    has(&none, "Error limit ESI sends none with the order requests");
    let few = ErrorLimit::Left {
        errors: 19,
        resets_in: 30,
    };
    has(
        &show_with(None, few),
        "Error limit 19 errors left, the window resets in 30 s",
    );
}

#[test]
fn pacing_is_not_judged_without_a_budget() {
    let mut app = App::new(settings("60k"));
    app.started(Job::Scan, "Scanning".to_string(), 4);
    app.on_step(Step::Scan(Progress::Planned {
        pages: 9,
        tokens: 18,
        budget: None,
    }));
    has(&text(&app, 80, 24), "Pacing Not known");
}

#[test]
fn a_scan_with_nothing_after_its_first_pages_says_so() {
    let mut app = App::new(settings("60k"));
    app.started(Job::Scan, "Scanning".to_string(), 4);
    app.on_step(plan(0, 11_000));
    has(&text(&app, 80, 24), "Pages none to come");
}

#[test]
fn the_newest_log_lines_are_those_that_fit() {
    let mut app = App::new(settings("60k"));
    app.started(Job::Scan, "Scanning".to_string(), 4);
    for number in 0..90 {
        app.push_log(format!("line {number}."));
    }
    let shown = text(&app, 80, 24);
    has(&shown, "line 89.");
    has_not(&shown, "line 5.");
}

#[test]
fn the_readme_has_ccps_notice_as_the_help_does() {
    let readme =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let readme = flat(&readme);
    for text in popups::NOTICE {
        assert!(readme.contains(text), "the README lacks: {text}");
    }
}

#[test]
fn the_help_ends_with_ccps_notice_within_its_width() {
    let mut app = app(3);
    app.on_key(letter('?'));
    let notice = popups::NOTICE.join(" ");
    for (page, width) in [(false, 80), (false, 120), (true, 80), (true, 120)] {
        // Tall enough for every row, so that the whole help is on one screen.
        let seen = text_in(&app, page, width, 140);
        // The frame's top and bottom rows hold no text of the help.
        let rows: Vec<&str> = seen.lines().filter(|row| row.starts_with('│')).collect();
        for row in &rows {
            let inner = row.trim_matches('│').trim_end();
            assert!(
                text::width_of(inner) <= usize::from(width) - 2,
                "page {page}, width {width}: '{row}'"
            );
        }
        let help = flat(&rows.join("\n"));
        assert!(
            help.ends_with(&notice),
            "page {page}, width {width}: {help}"
        );
    }
}

#[test]
fn the_help_has_every_key_and_the_flags() {
    let mut app = app(3);
    app.on_key(letter('?'));
    // Tall enough for every row, so that no paragraph is cut between two screens.
    let seen = text_in(&app, false, 80, 140);
    for part in [
        "f filters",
        "v bids",
        "u scan",
        "r re-check",
        "g set the autopilot's waypoints",
        "i fetch only the items of interest of the hold, each alone or its whole region",
        "e the selected deal's items as lines to import in multibuy, which leaves out contracts \
         and a character's assets. There, c sends them",
        "reads that character's assets again as well",
        "Esc stop a scan, a re-check, i, or r on a favorite",
        "An item marked i in the details is of interest",
        "scores halve every 7 days. Only a scan finds new ones.",
        "s next sort",
        "S turn",
        "F leave flagged",
        "/ look",
        "n, N next",
        "w the warnings",
        "Tab, Shift-Tab to the other",
        "Up, Down, j, k",
        "PgUp, PgDn move a page",
        "Home, End go to the first or the last row of the pane",
        "? this help",
        "q, Ctrl-C quit",
        "not guaranteed to be the best mix",
        "S: a player structure.",
        "C: buys a public contract",
        "A: carries a character's assets, which are not bought. The mark is no warning.",
        "s structures, m market, c contracts, a assets, n contract count",
        "x it is gone",
        "= nothing changed, ~ nothing changed in the items that could be re-checked and some \
         could not, * it changed",
        "! nothing could be fetched. f and x stay until a re-check can fetch something.",
        "f it is still profitable and your filters leave it out",
    ] {
        has(&seen, part);
    }
}

#[test]
fn the_footer_of_the_page_lists_b_as_the_terminal_does() {
    let keys = footer_keys(&app(3), true);
    assert!(keys.contains("i items b both m/M fav e order"), "{keys}");
}

#[test]
fn g_is_in_the_help_and_in_the_footers_of_the_list_and_of_the_favorites_but_not_in_the_page() {
    let mut help = app(3);
    help.on_key(letter('?'));
    let shown = text_in(&help, false, 120, 100);
    has(&shown, "g set the autopilot's waypoints");
    has(&shown, "Without a login it says how to log in");
    has_not(&text_in(&help, true, 120, 100), "autopilot");
    let favorites = favorites_of(&[0]);
    for (name, view) in [("the list", app(3)), ("the favorites", favorites)] {
        let line = footer_keys(&view, false);
        assert!(line.contains(" g go "), "{name}: {line}");
        // Not cut: 80 columns, as before `g` was added.
        assert!(line.len() <= 80, "{name}: {line}");
        let drawn = footer_of(&text_in(&view, false, 80, 24));
        assert!(drawn.contains(&line), "{name}: {drawn}");
        assert!(!footer_keys(&view, true).contains(" g go"), "{name}, page");
    }
}

#[test]
fn the_footer_has_the_status_and_the_keys() {
    let mut app = app(3);
    let keys = "f filter v bids u scan r chk i items b both m/M fav e order g go spc menu ? help";
    let shown = text(&app, 80, 24);
    has(&shown, "found");
    has(&shown, keys);
    for part in "/rare".chars() {
        app.on_key(letter(part));
    }
    has(&text(&app, 80, 24), "/rare_");
    app.on_key(key(KeyCode::Esc));
    app.started(Job::Recheck, "Re-checking 2 items".to_string(), 4);
    has(&text(&app, 80, 24), "Re-checking 2 items, 0 of 4 in");
    app.rechecking.0 = 3;
    has(&text(&app, 80, 24), "Re-checking 2 items, 3 of 4 in");
    has(&text(&app, 80, 24), "Esc stops the re-check q quits");
    app.job = None;
    app.started(
        Job::Interest,
        "Fetching 9 items of interest".to_string(),
        12,
    );
    app.rechecking.0 = 5;
    has(
        &text(&app, 80, 24),
        "Fetching 9 items of interest, 5 of 12 in",
    );
    has(&text(&app, 80, 24), "Esc stops the fetch q quits");
}

#[test]
fn the_footer_counts_the_requests_of_a_favorites_fetch() {
    let mut view = favorites_of(&[0]);
    let title = "Fetching 2 region books for Source0 to Sink0";
    view.started(Job::Favorite, title.to_string(), 2);
    for page in [false, true] {
        has(
            &text_in(&view, page, 80, 24),
            &format!("{title}, 0 of 2 in"),
        );
    }
    // The first pages said how many pages the books have.
    view.rechecking = (3, 140);
    has(&text(&view, 80, 24), &format!("{title}, 3 of 140 in"));
}

#[test]
fn an_item_of_interest_is_marked_in_the_details_and_no_column_is_added_without_one() {
    let mut view = row(0);
    let starts = |text: &str, part: &str| text.lines().any(|row| row.starts_with(part));
    let plain = all_details(&view, 120);
    assert!(starts(&plain, "item ") && starts(&plain, "First Item 0 "));
    view.of_interest.insert(2);
    let wide = all_details(&view, 120);
    for part in ["  item ", "  First Item 0 ", "i Second Item 0 "] {
        assert!(
            starts(&wide, part),
            "no row starts with '{part}' in:\n{wide}"
        );
    }
    // The figures stay under their heads.
    let head = wide.lines().find(|row| row.contains("buy up to")).unwrap();
    let end = head.find("units").unwrap() + "units".len();
    for row in wide.lines().filter(|row| row.contains("1,234 ")) {
        assert_eq!(&row[end - 5..end], "1,234", "{row}");
    }
    // Where names have rows of their own, the mark is on the first.
    long_names(&mut view);
    view.of_interest = [view.deal.lines[0].type_id].into();
    let narrow = all_details(&view, 80);
    let name = &view.items[0];
    assert!(starts(&narrow, &format!("i {}", &name[..20])), "{narrow}");
}

#[test]
fn a_problem_during_a_recheck_is_not_said_with_how_far_it_is() {
    let mut app = app(2);
    app.results.as_mut().unwrap().rows[1].checked = Some(checked(State::Gone));
    app.started(Job::Recheck, "Re-checking 2 items".to_string(), 4);
    app.on_key(letter('j'));
    app.on_key(letter('e'));
    let (rows, _) = screen(&app, 80, 24);
    assert_eq!(
        rows[22].trim_end(),
        "Not exported: a re-check found it gone, and its figures are from before it"
    );
}

#[test]
fn an_order_has_its_lines_at_the_left_edge_and_the_prices_beside_them() {
    let mut view = app(3);
    let row = first_row(&mut view);
    // The window names the cost of its lines.
    row.deal.lines[0].cost = 4_000_000.0;
    row.deal.lines[1].cost = 718_526.128;
    row.deal.lines[0].units = 23_081;
    row.deal.lines[0].highest_ask = 1_090.4;
    view.on_key(letter('e'));
    for (width, height) in SIZES {
        let (rows, layout) = screen(&view, width, height);
        let rows: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
        assert!(rows[0].starts_with(" Order, cost 4,718,526.13 ISK, orders 1m old ─"));
        assert_eq!(rows[0].chars().count(), usize::from(width));
        assert_eq!(rows[1], "item           units  buy up to");
        assert_eq!(rows[2], "First Item 0   23081   1,090.40");
        assert_eq!(rows[3], "Second Item 0   1234     100.25");
        let keys = usize::from(height) - 1;
        assert!(
            rows[4..keys - 1].iter().all(|row| row.is_empty()),
            "{rows:?}"
        );
        assert_eq!(
            rows[keys],
            "c sends the lines, without prices  Up, Down, PgUp, PgDn scroll  any other closes"
        );
        assert_eq!(layout.popup, (2, usize::from(height) - 5));
        // Neither place is named, as the details are there for that.
        let shown = rows.join("\n");
        for part in ["From0", "To0", "Details", "Deals", "any (0.5"] {
            has_not(&shown, part);
        }
    }
    first_row(&mut view).deal.as_of = None;
    has(&text(&view, 80, 24), "ISK, orders of unknown age ─");
}

#[test]
fn the_order_on_screen_is_that_of_the_selected_deal() {
    let mut app = app(5);
    app.on_key(letter('S'));
    app.on_key(key(KeyCode::Home));
    app.on_key(letter('j'));
    app.on_key(letter('e'));
    let shown = text(&app, 80, 24);
    has(&shown, "Order, cost 188,000,000.00 ISK, orders 4m old");
    has(&shown, "First Item 3 1234 100.25 Second Item 3 1234 100.25");
}

/// What ends every line of an order on screen, with its header.
fn order_ends(row: &Row) -> Vec<String> {
    let mut cells = vec![("units".to_string(), "buy up to".to_string())];
    let lines = row.deal.lines.iter();
    cells.extend(lines.map(|it| (it.units.to_string(), format_number(it.highest_ask, 2))));
    let units = cells.iter().map(|it| it.0.len()).max().unwrap();
    let price = cells.iter().map(|it| it.1.len()).max().unwrap();
    cells
        .iter()
        .map(|it| format!("  {:>units$}  {:>price$}", it.0, it.1))
        .collect()
}

#[test]
fn no_name_in_an_order_reaches_into_its_figures() {
    let long = "x".repeat(50);
    let sets: [[String; 3]; 3] = [
        ["A", "B2", "C"].map(str::to_string),
        // The longest name in the static data has 89 letters.
        [1, 20, 85].map(|letters| format!("{} end", "Name ".repeat(18)[..letters].trim())),
        // Two columns a letter, which no name in the static data has.
        [
            format!("{long}{long}"),
            "漢".repeat(60),
            format!("{long}漢漢漢漢"),
        ],
    ];
    let amounts = [(1, 0.01), (23_081, 90.44), (9_999_999_999, 1.5e12)];
    for names in &sets {
        for &(units, price) in &amounts {
            let mut view = app(1);
            let row = first_row(&mut view);
            row.items = names.to_vec();
            row.deal.lines = vec![line(1, 3e6), line(2, 2e6), line(3, 1e6)];
            row.deal.lines[1].units = units;
            row.deal.lines[2].highest_ask = price;
            let ends = order_ends(row);
            view.on_key(letter('e'));
            for width in MIN_WIDTH..=160 {
                for height in [24, 40] {
                    let (rows, _) = screen(&view, width, height);
                    let room = usize::from(width) - ends[0].len();
                    let columns = |text: &str| Line::raw(text).width();
                    let widest = names.iter().map(|it| columns(it)).max().unwrap();
                    let start = widest.max(4).min(room);
                    let cut = names.iter().filter(|it| columns(it) > room).count();
                    for (at, end) in ends.iter().enumerate() {
                        // A character a column: one of two columns has an empty cell after it.
                        let shown: Vec<char> = rows[1 + at].chars().collect();
                        let figures: String = shown[start..].iter().collect();
                        assert_eq!(figures.trim_end(), end.trim_end(), "at {width}");
                        if at > 0 && columns(&names[at - 1]) <= room {
                            let name: String = shown[..start].iter().collect();
                            let solid = |text: &str| text.replace(' ', "");
                            assert_eq!(solid(&name), solid(&names[at - 1]), "at {width}");
                        }
                    }
                    let said = match cut {
                        0 => String::new(),
                        1 => "1 name is cut here with …, and c sends every name in full".into(),
                        _ => format!(
                            "{cut} names are cut here with …, and c sends every name in full"
                        ),
                    };
                    let note = rows[usize::from(height) - 4].trim_end();
                    assert_eq!(note, said, "at {width}");
                }
            }
        }
    }
}

#[test]
fn names_that_are_cut_in_an_order_differ_and_are_sent_in_full() {
    let mut view = app(1);
    let row = first_row(&mut view);
    long_names(row);
    let sent = crate::tui::order::text(row);
    for name in &row.items {
        assert!(sent.contains(&format!("{name}\t1234\n")));
    }
    view.on_key(letter('e'));
    let shown = text(&view, 80, 24);
    has(
        &shown,
        "2 names are cut here with …, and c sends every name in full",
    );
    let rows: Vec<&str> = shown.lines().collect();
    assert_ne!(rows[2], rows[3]);
    assert!(rows[2].contains('…') && rows[3].contains('…'));
    assert!(rows[2].ends_with("   1234     100.25"), "{}", rows[2]);
    has_not(&text(&view, 120, 40), "…");
}

#[test]
fn every_line_of_an_order_can_be_scrolled_to() {
    let mut view = app(1);
    many_items(first_row(&mut view), 60);
    view.on_key(letter('e'));
    for (width, height) in SIZES {
        view.popup_scroll = 0;
        let mut seen = std::collections::BTreeSet::new();
        for page in 0.. {
            assert!(page < 50, "it never ends");
            let (rows, layout) = screen(&view, width, height);
            view.set_layout(layout);
            let first = view.popup_scroll;
            let visible = usize::from(height) - 5;
            assert_eq!(layout.popup, (60, visible));
            let part = format!(", rows {} to {} of 60 ─", first + 1, first + visible);
            assert!(rows[0].contains(&part), "{part}: {}", rows[0]);
            assert!(rows[1].starts_with("item "), "the header stays");
            for (at, row) in rows[2..2 + visible].iter().enumerate() {
                let name = format!("Item {}! ", first + at);
                assert!(row.starts_with(&name), "{name}: {row}");
                let figures = format!("   {}     100.25", 1_000 + first + at);
                assert!(row.trim_end().ends_with(&figures), "{figures}: {row}");
                seen.insert(first + at);
            }
            view.on_key(key(KeyCode::PageDown));
            if view.popup_scroll == first {
                break;
            }
        }
        assert_eq!(seen.len(), 60);
    }
    // All of them are sent, wherever it is scrolled to.
    let row = view.selected_row().unwrap();
    let sent = crate::tui::order::text(row);
    assert_eq!(sent.lines().count(), 60);
    assert!(sent.starts_with("Item 0!\t1000\n") && sent.ends_with("Item 59!\t1059\n"));
}

#[test]
fn rows_are_named_only_where_an_order_does_not_fit() {
    for (count, fits) in [(19, true), (20, false)] {
        let mut view = app(1);
        many_items(first_row(&mut view), count);
        view.on_key(letter('e'));
        let (rows, _) = screen(&view, 80, 24);
        assert_eq!(rows[0].contains(", rows 1 to 19 of 20 ─"), !fits);
        assert_eq!(rows[0].contains(", rows"), !fits);
        assert!(rows[20].starts_with("Item 18! "));
    }
}

#[test]
fn what_was_sent_is_said_under_the_lines_without_moving_them() {
    let mut view = app(1);
    many_items(first_row(&mut view), 60);
    view.on_key(letter('e'));
    view.popup_scroll = 41;
    for (width, height) in SIZES {
        view.overlay = Overlay::Order(None);
        let (before, layout) = screen(&view, width, height);
        let sent = "Sent 60 lines to the clipboard through the terminal, which may block it";
        view.said_of_order(sent.to_string(), false);
        let (after, same) = screen(&view, width, height);
        assert_eq!(layout, same);
        let at = usize::from(height) - 3;
        assert_eq!(before[at].trim(), "");
        assert_eq!(after[at].trim_end(), sent);
        assert_eq!(
            (&before[..at], &before[at + 1..]),
            (&after[..at], &after[at + 1..])
        );
        view.said_of_order("The terminal could not be written to".to_string(), true);
        let (after, _) = screen(&view, width, height);
        assert_eq!(after[at].trim_end(), "The terminal could not be written to");
    }
}

#[test]
fn an_order_says_what_the_last_recheck_found() {
    for (state, said) in [
        (State::Same, "nothing changed"),
        (State::Changed, "it changed"),
        (
            State::BelowMinimum,
            "it no longer meets the minimum profit or ROI",
        ),
        (
            State::Failed,
            "nothing could be fetched, so it is as it was",
        ),
    ] {
        let mut view = app(1);
        long_names(first_row(&mut view));
        first_row(&mut view).checked = Some(checked(state));
        view.on_key(letter('e'));
        let (rows, layout) = screen(&view, 80, 24);
        let rows: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
        assert_eq!(rows[19], format!("Re-checked 12s ago: {said}"));
        assert!(rows[20].starts_with("2 names are cut here"), "{rows:?}");
        assert_eq!(layout.popup, (2, 17));
    }
    let mut view = app(1);
    view.on_key(letter('e'));
    has_not(&text(&view, 80, 24), "Re-checked");
}

/// Gives the lines of `row` that cost in all.
fn costing(row: &mut Row, cost: f64) {
    for line in &mut row.deal.lines {
        line.cost = 0.0;
    }
    row.deal.lines[0].cost = cost;
}

#[test]
fn the_figures_to_compare_with_fit_in_the_title() {
    let mut view = app(1);
    many_items(first_row(&mut view), 60);
    costing(first_row(&mut view), 99_999_999_999.99);
    first_row(&mut view).deal.as_of = Some(NOW - 59 * 60);
    view.on_key(letter('e'));
    view.popup_scroll = 41;
    has(
        &text(&view, 80, 24),
        "Order, cost 99,999,999,999.99 ISK, orders 59m old, rows 42 to 60 of 60 ─",
    );
    // The last row of the title is the first to go.
    costing(first_row(&mut view), 999_999_999_999_999.99);
    first_row(&mut view).deal.as_of = None;
    has(
        &text(&view, 80, 24),
        "Order, cost 1,000,000,000,000,000.00 ISK, orders of unknown age, rows 42",
    );
}

#[test]
fn no_line_of_keys_is_cut_at_the_smallest_width() {
    let mut views = vec![app(3), App::new(settings("60k"))];
    for opens in "?w/efv".chars() {
        let mut view = app(3);
        view.on_key(letter(opens));
        views.push(view);
    }
    for job in [Job::Scan, Job::Extend, Job::Search, Job::Recheck] {
        let mut view = app(3);
        view.started(job, "Running".to_string(), 4);
        views.push(view);
    }
    for view in &views {
        let (rows, _) = screen(view, 80, 24);
        assert!(
            !rows[23].trim().is_empty() && !rows[23].contains('…'),
            "{}",
            rows[23]
        );
    }
}

/// A re-check that could fetch nothing, 12 seconds ago, after another that found `state` 5 minutes
/// ago.
fn failed_after(state: State) -> Checked {
    let figures = Figures {
        units: 1_000,
        highest_ask: 10.0,
        lowest_bid: 20.0,
        profit: 5e6,
    };
    let change = Change {
        type_id: 1,
        before: Some(figures),
        after: None,
    };
    Checked {
        problems: vec!["Wheat: refused".to_string()],
        earlier: Some(Box::new(Checked {
            at: NOW - 300,
            changes: vec![("Wheat".to_string(), change)],
            without: match state {
                State::Filtered => without(Filter::FLAGS, true, "N"),
                _ => None,
            },
            problems: vec!["Iron: too old".to_string()],
            ..checked(state)
        })),
        ..checked(State::Failed)
    }
}

const WHEAT: &str =
    "Wheat: no longer carried, was 1,000 units, buy up to 10.00, sell down to 20.00, profit 5.00M";

#[test]
fn a_failed_recheck_of_a_deal_that_was_gone_tells_the_answers_apart() {
    for width in [80, 120] {
        let show = |state| {
            let mut view = row(0);
            view.checked = Some(failed_after(state));
            flat(&all_details(&view, width))
        };
        let heading = "As it was before the re-check, and cannot be counted on now: From From0";
        assert!(
            show(State::Gone).starts_with(&format!(
                "Re-checked 12s ago: nothing new could be fetched Last answer, 5m \
                 ago: it was gone, nothing was profitable there. What it was before is below \
                 Before: profit 50.0M, cost 200M, 1,234.0 m3. Then: gone {WHEAT} ! Iron: too old \
                 What could not be fetched 12s ago: ! Wheat: refused {heading}"
            )),
            "{}",
            show(State::Gone)
        );
        assert!(
            show(State::Filtered).starts_with(&format!(
                "Re-checked 12s ago: nothing new could be fetched Last answer, 5m \
                 ago: it was still profitable, but your filters left it out. What it was before is \
                 below Before: profit 50.0M, cost 200M, 1,234.0 m3. Then: nothing that your filters \
                 allow Left out by: flag toggle (F). Only without your filters: profit 45.0M, cost \
                 210M, 1,300.0 m3, flags N What changed in its items, only without your filters: \
                 {WHEAT} ! Iron: too old What could not be fetched 12s ago: ! Wheat: refused \
                 {heading}"
            )),
            "{}",
            show(State::Filtered)
        );
    }
}

#[test]
fn the_answers_have_the_colours_of_what_they_found() {
    let style = |state, start: &str| {
        let mut view = row(0);
        view.checked = Some(failed_after(state));
        let lines = details::lines(&view, 120, NOW, 0.0);
        let found = lines.into_iter().find(|it| it.0.starts_with(start));
        found.unwrap().1
    };
    for state in [State::Gone, State::Filtered] {
        assert_eq!(style(state, "Re-checked"), Style::new().red().bold());
        assert_eq!(style(state, "What could"), Style::new().red().bold());
    }
    assert_eq!(style(State::Gone, "Last answer"), Style::new().red().bold());
    let filtered = style(State::Filtered, "Last answer");
    assert_eq!(filtered, Style::new().yellow().bold());
}

#[test]
fn a_failed_recheck_of_a_deal_that_was_not_gone_looks_as_ever() {
    let mut view = row(0);
    let before = details::lines(&view, 80, NOW, 0.0);
    view.checked = Some(Checked {
        problems: vec!["Wheat: refused".to_string()],
        ..checked(State::Failed)
    });
    let red = Style::new().red();
    let mut expected = vec![
        (
            "Re-checked 12s ago: nothing could be fetched, so it is as it was".to_string(),
            red.bold(),
        ),
        ("! Wheat: refused".to_string(), red),
        (String::new(), Style::new()),
    ];
    expected.extend(before);
    assert_eq!(details::lines(&view, 80, NOW, 0.0), expected);
}

/// The first deal as it is listed, with the style of each of its cells.
fn listed(app: &App, width: u16, height: u16) -> Vec<(String, Style)> {
    let statics = StaticData::default();
    let info = Info {
        statics: &statics,
        stats: &stats(),
        orders_budget: None,
        orders_error_limit: ErrorLimit::Unanswered,
        now: NOW,
        page: false,
    };
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            draw(frame, app, &info);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    // Below three lines of settings, the title, and the header.
    (0..width)
        .map(|x| (buffer[(x, 5)].symbol().to_string(), buffer[(x, 5)].style()))
        .collect()
}

#[test]
fn a_deal_that_was_gone_is_listed_as_gone_after_a_failed_recheck() {
    for (width, height) in SIZES {
        let show = |checked: Option<Checked>| {
            let mut view = app(3);
            view.selected = 1;
            first_row(&mut view).checked = checked;
            listed(&view, width, height)
        };
        let struck = |row: &[(String, Style)]| {
            let crossed = ratatui::style::Modifier::CROSSED_OUT;
            row.iter().all(|(_, it)| it.add_modifier.contains(crossed))
        };
        for (state, mark, colour) in [
            (State::Gone, "x", ratatui::style::Color::DarkGray),
            (State::Filtered, "f", ratatui::style::Color::Yellow),
        ] {
            let row = show(Some(failed_after(state)));
            assert_eq!(row, show(Some(checked(state))), "{state:?} at {width}");
            assert_eq!(row[0].0, mark);
            assert_eq!(row[0].1.fg, Some(colour));
            assert!(struck(&row));
        }
        let mut failed = show(Some(checked(State::Failed)));
        assert_eq!(failed[0].0, "!");
        assert!(!struck(&failed));
        failed[0].0 = " ".to_string();
        assert_eq!(
            failed,
            show(None),
            "but for its mark as if never re-checked"
        );
    }
}

#[test]
fn a_deal_that_was_gone_fits_on_screen_with_its_last_answer() {
    for (width, height) in SIZES {
        for (state, said) in [
            (State::Gone, "it was gone"),
            (State::Filtered, "filters left it out"),
        ] {
            let mut view = app(3);
            first_row(&mut view).checked = Some(failed_after(state));
            let (rows, _) = screen(&view, width, height);
            assert!(rows[5].starts_with(if state == State::Gone { "x " } else { "f " }));
            assert!(rows[6].starts_with("  "), "another deal");
            let shown = rows.join("\n");
            has(&shown, "Re-checked 12s ago: nothing new could be fetched");
            has(&shown, said);
            has_not(&shown, "it is gone");
            has_not(&shown, "filters leave it out");
            has_not(&shown, "as it was:");
            has_not(&shown, "Now:");
        }
    }
}

/// A key of the help as the view gets it.
fn help_key(name: &str) -> KeyEvent {
    let code = match name {
        "Ctrl-C" => return control('c'),
        "Space" => KeyCode::Char(' '),
        "Esc" => KeyCode::Esc,
        "Tab" => KeyCode::Tab,
        "Shift-Tab" => KeyCode::BackTab,
        "Up" => KeyCode::Up,
        "Down" => KeyCode::Down,
        "PgUp" => KeyCode::PageUp,
        "PgDn" => KeyCode::PageDown,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        _ if name.chars().count() == 1 => KeyCode::Char(name.chars().next().unwrap()),
        _ => panic!("the help names a key '{name}' that this test does not know"),
    };
    key(code)
}

/// Whether a key does anything in the list: it asks for something, or it changes the state, with
/// nothing running or while a re-check runs.
fn does_something(event: KeyEvent) -> bool {
    let idle = app(30);
    let mut rechecking = app(30);
    rechecking.started(Job::Recheck, String::new(), 2);
    [idle, rechecking].into_iter().any(|mut app| {
        app.selected = 10;
        // Any key clears the status line.
        app.status = None;
        let before = format!("{app:?}");
        let action = app.on_key(event);
        action != Action::None || format!("{app:?}") != before
    })
}

#[test]
fn the_help_names_the_keys_the_list_handles_and_no_others() {
    let named: Vec<KeyEvent> = popups::KEYS
        .iter()
        .flat_map(|(keys, _)| keys.split(", "))
        .map(help_key)
        .collect();
    let mut candidates: Vec<KeyEvent> = (' '..='~').map(letter).collect();
    candidates.extend((' '..='~').map(control));
    candidates.extend((1..=12).map(|number| key(KeyCode::F(number))));
    candidates.extend(
        [
            KeyCode::Enter,
            KeyCode::Esc,
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Backspace,
            KeyCode::Delete,
            KeyCode::Insert,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::PageUp,
            KeyCode::PageDown,
        ]
        .map(key),
    );
    for event in &named {
        assert!(candidates.contains(event), "{event:?} is not tried");
    }
    for event in candidates {
        let in_help = named.contains(&event);
        assert_eq!(
            does_something(event),
            in_help,
            "{event:?}, in the help: {in_help}"
        );
    }
}

/// The screen as text as the page draws it (`page`) or the terminal does.
fn text_in(app: &App, page: bool, width: u16, height: u16) -> String {
    let buffer = buffer_in(app, page, width, height);
    let row = |y| -> String { (0..width).map(|x| buffer[(x, y)].symbol()).collect() };
    (0..height).map(row).collect::<Vec<_>>().join("\n")
}

/// The last two rows of a screen, which are the footer.
fn footer_of(text: &str) -> String {
    text.lines().rev().take(2).collect::<Vec<_>>().join("\n")
}

/// Every state the footer has a line for, with the line the terminal shows, and whether that line
/// names a quit.
fn footers() -> Vec<(&'static str, App, &'static str, bool)> {
    let with = |change: &dyn Fn(&mut App)| {
        let mut view = app(3);
        change(&mut view);
        view
    };
    let pressed = |key: char| with(&|view| _ = view.on_key(letter(key)));
    let mut order = app(1);
    many_items(first_row(&mut order), 3);
    order.on_key(letter('e'));
    assert!(matches!(order.overlay, Overlay::Order(_)));
    let opening = App::new(settings("60k"));
    let mut opening_scan = App::new(settings("60k"));
    opening_scan.started(Job::Scan, "Scanning".to_string(), 4);
    let list = "f filter v bids u scan r chk i items b both m/M fav e order g go spc menu ? help";
    let scroll = "Up, Down, PgUp, PgDn scroll  any other closes";
    vec![
        ("the list", app(3), list, false),
        (
            "the opening form",
            opening,
            "Tab move  Enter runs  Ctrl-U clears  Ctrl-S save  Ctrl-O load  Esc quits",
            true,
        ),
        (
            "a scan from the opening form",
            opening_scan,
            "Esc stops  q quits",
            true,
        ),
        (
            "a scan",
            with(&|view| view.started(Job::Scan, "Scanning".to_string(), 4)),
            "Esc stops  q quits",
            true,
        ),
        (
            "an extension",
            with(&|view| view.started(Job::Extend, "Extending".to_string(), 4)),
            "Esc stops  q quits",
            true,
        ),
        (
            "a re-check",
            with(&|view| view.started(Job::Recheck, "Re-checking".to_string(), 4)),
            "Esc stops the re-check  q quits",
            true,
        ),
        (
            "a fetch of the items of interest",
            with(&|view| view.started(Job::Interest, "Fetching".to_string(), 4)),
            "Esc stops the fetch  q quits",
            true,
        ),
        (
            "the filters over results",
            pressed('f'),
            "Tab move  Enter runs  Ctrl-U clears  Ctrl-S save  Ctrl-O load  Esc closes",
            false,
        ),
        (
            "the name of a preset",
            with(&|view| {
                view.on_key(letter('f'));
                view.on_key(control('s'));
            }),
            "Enter saves  Esc cancels  Ctrl-U clears",
            false,
        ),
        (
            "the question before overwriting a preset",
            with(&|view| {
                view.on_key(letter('f'));
                view.presets.put(Preset::new("A", []));
                view.on_key(control('s'));
                view.on_key(letter('A'));
                view.on_key(key(KeyCode::Enter));
            }),
            "y overwrites  n or Esc keeps the old one",
            false,
        ),
        (
            "the list of presets",
            with(&|view| {
                view.on_key(letter('f'));
                view.presets.put(Preset::new("A", []));
                view.on_key(control('o'));
            }),
            "Up, Down move  Enter loads  d deletes  Esc closes",
            false,
        ),
        (
            "the display form",
            pressed('v'),
            "Tab, Up, Down move  Enter searches  Ctrl-U clears  Esc closes",
            false,
        ),
        (
            "the find prompt",
            pressed('/'),
            "Enter looks  Esc closes  Ctrl-U clears",
            false,
        ),
        ("the help", pressed('?'), scroll, false),
        ("the warnings", pressed('w'), scroll, false),
        (
            "the order",
            order,
            "c sends the lines, without prices  Up, Down, PgUp, PgDn scroll  any other closes",
            false,
        ),
        (
            "the favorites",
            pressed('M'),
            "M deals Enter list r chk e order g go c/C name d/m del K/J move spc menu ? help",
            false,
        ),
        (
            "a fetch for a favorite",
            with(&|view| view.started(Job::Favorite, "Fetching".to_string(), 4)),
            "Esc stops the fetch  q quits",
            true,
        ),
        (
            "the character dialog",
            with(&|view| view.open_characters(dialog())),
            "Up, Down select  g, Enter set the route or ask again  G set it anyway  Esc close",
            false,
        ),
    ]
}

/// A character dialog: one in game with its jumps, one not in game, one whose login could not be
/// reached, one whose location ESI refused, and one still being asked.
fn dialog() -> Dialog {
    let reached = "the login could not be reached, w has the log".to_string();
    let pilot = |name: &str, jumps, online| Pilot {
        name: name.to_string(),
        jumps,
        online,
    };
    let both = |shortest, safe| Known::Is(Jumps { shortest, safe });
    Dialog {
        to: "Jita".to_string(),
        pilots: vec![
            pilot("In Game", both(Some(2), Some(5)), Known::Is(true)),
            pilot("Away Pilot", both(Some(12), None), Known::Is(false)),
            pilot(
                "Unreached Pilot With A Long Long Name",
                Known::Unknown(reached.clone()),
                Known::Unknown(reached),
            ),
            pilot(
                "No Location",
                Known::Unknown("ESI answered 403: --login again".to_string()),
                Known::Is(true),
            ),
            pilot("Asked", Known::Asking, Known::Asking),
        ],
        selected: 1,
    }
}

#[test]
fn the_character_dialog_lists_each_character_with_its_jumps_and_dims_one_not_in_game() {
    for (width, height) in SIZES {
        let mut view = app(3);
        view.open_characters(dialog());
        let (rows, layout) = screen(&view, width, height);
        let shown = rows.join("\n");
        has(&shown, "Characters");
        // Wrapped, not cut.
        has(&shown, "Jumps to Jita, the first waypoint's system: by the");
        has(&shown, "through 0.5.. only.");
        has(&shown, "# Character Shortest 0.5.. In game");
        has(&shown, "1 In Game 2 5 yes");
        has(&shown, "> 2 Away Pilot 12 none no");
        has(&shown, "5 Asked ... ... ...");
        // The reasons, whole, within 80 columns; one line where both are the same.
        has(&shown, "? the login could not be reached, w has the log");
        has(&shown, "? location: ESI answered 403: --login again");
        has_not(&shown, "? in game");
        let reasons = rows
            .iter()
            .filter(|row| row.contains("? the") || row.contains("? location"));
        let cut: Vec<&String> = reasons.filter(|row| row.contains('…')).collect();
        assert!(cut.is_empty(), "{width}x{height}: {cut:?}");
        assert!(layout.popup.0 >= 10, "{:?}", layout.popup);
        // The character not in game is dimmed, in the dark gray of the log.
        let terminal = {
            let statics = world(&[(1, 0.9, 1)], &[]);
            let info = Info {
                statics: &statics,
                stats: &stats(),
                orders_budget: None,
                orders_error_limit: ErrorLimit::Unanswered,
                now: NOW,
                page: false,
            };
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| _ = draw(frame, &view, &info))
                .unwrap();
            terminal
        };
        let buffer = terminal.backend().buffer();
        let style_of = |name: &str| {
            let y = rows.iter().position(|row| row.contains(name)).unwrap();
            let x = rows[y]
                .chars()
                .position(|letter| letter == name.chars().next().unwrap());
            buffer[(x.unwrap() as u16, y as u16)].style()
        };
        assert_eq!(
            style_of("Away Pilot").fg,
            Some(ratatui::style::Color::DarkGray)
        );
        assert_ne!(
            style_of("In Game").fg,
            Some(ratatui::style::Color::DarkGray)
        );
    }
}

#[test]
fn the_keys_of_the_character_dialog_select_send_ask_again_and_close() {
    let mut view = app(3);
    view.open_characters(dialog());
    // Enter on the dimmed one asks again, and the dialog stays.
    assert_eq!(view.on_key(key(KeyCode::Enter)), Action::AskAgain(1));
    assert_eq!(view.on_key(letter('g')), Action::AskAgain(1));
    assert_eq!(
        view.on_key(letter('G')),
        Action::Route {
            at: 1,
            anyway: true
        }
    );
    assert_eq!(view.overlay, Overlay::Characters);
    // The last is still being asked: g says so and sends nothing.
    view.on_key(key(KeyCode::End));
    assert_eq!(view.on_key(letter('g')), Action::None);
    assert!(
        view.status
            .as_ref()
            .unwrap()
            .0
            .starts_with("Still asking ESI whether Asked")
    );
    // One whose status could not be read is sent to, as one in game, and the dialog closes.
    view.on_key(key(KeyCode::Up));
    view.on_key(key(KeyCode::Up));
    assert_eq!(
        view.on_key(letter('g')),
        Action::Route {
            at: 2,
            anyway: false
        }
    );
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.dialog, None);
    view.open_characters(dialog());
    view.on_key(key(KeyCode::Home));
    assert_eq!(
        view.on_key(key(KeyCode::Enter)),
        Action::Route {
            at: 0,
            anyway: false
        }
    );
    view.open_characters(dialog());
    assert_eq!(view.on_key(key(KeyCode::Esc)), Action::CloseCharacters);
    assert_eq!(view.overlay, Overlay::None);
}

#[test]
fn the_help_says_what_the_keys_of_the_character_dialog_do() {
    let mut help = app(3);
    help.on_key(letter('?'));
    let shown = text_in(&help, false, 120, 100);
    for part in [
        "It opens a dialog of the characters",
        "by the shortest route and through 0.5.. only",
        "one that is not is dimmed",
        "Up and Down select",
        "g or Enter sets the route for the character and closes the dialog",
        "on a dimmed one, asks ESI again",
        "G sets it whatever ESI says",
        "Esc closes it and sends nothing",
    ] {
        has(&shown, part);
    }
}

#[test]
fn every_footer_line_of_the_page_leaves_quitting_out_and_the_terminal_keeps_it() {
    let states = footers();
    assert_eq!(states.iter().filter(|state| state.3).count(), 7);
    assert!(
        states.iter().all(|(_, _, line, _)| line.len() <= 80),
        "in 80 columns"
    );
    for (name, mut view, native, quits) in states {
        assert_eq!(footer_keys(&view, false), native, "{name}, in the terminal");
        let in_terminal = footer_of(&text_in(&view, false, 100, 30));
        // The page does not offer presets (ADR 0033): its view is set up so, and says so once.
        view.offers_presets = false;
        let on_page = footer_keys(&view, true);
        assert_eq!(native.contains("quit"), quits, "{name}: the table");
        assert!(
            !on_page.contains("quit") && !on_page.contains("Ctrl-C"),
            "{name}, in the page: {on_page}"
        );
        // The page offers no presets (ADR 0033), so its filters lines keep the full move pair and
        // lack the keys of the presets.
        let page_only = match name {
            "the opening form" => Some("Tab, Up, Down move  Enter runs  Ctrl-U clears"),
            "the filters over results" => {
                Some("Tab, Up, Down move  Enter runs  Ctrl-U clears  Esc closes")
            }
            _ => None,
        };
        match page_only {
            Some(line) => assert_eq!(on_page, line, "{name}, in the page"),
            // Where the terminal's line has no quit, the page's is the same line, but for the pair
            // of `g`, which the page leaves out.
            None if !quits => assert_eq!(on_page, native.replace(" g go", ""), "{name}"),
            None => {}
        }
        // Drawn.
        let in_page = footer_of(&text_in(&view, true, 100, 30));
        assert!(in_page.contains(&on_page), "{name}: {in_page}");
        assert!(!in_page.contains("quit"), "{name}: {in_page}");
        assert!(in_terminal.contains(native), "{name}: {in_terminal}");
    }
}

#[test]
fn the_page_help_leaves_the_quit_row_and_the_rows_of_a_and_g_out_and_the_terminal_help_keeps_them()
{
    assert_eq!(popups::listed(false).count(), popups::KEYS.len());
    // The quit row, `a`, which adds what the fetch between scans found, and `g`, which sets the
    // waypoints through a login: the page has none of them.
    assert_eq!(popups::listed(true).count(), popups::KEYS.len() - 3);
    assert!(popups::listed(false).any(|(keys, _)| *keys == "a"));
    assert!(popups::listed(true).all(|(keys, _)| *keys != "a"));
    assert!(popups::listed(false).any(|(keys, _)| *keys == "g"));
    assert!(popups::listed(true).all(|(keys, _)| *keys != "g"));
    assert!(popups::listed(false).any(|row| *row == ("q, Ctrl-C", "quit")));
    assert!(popups::listed(true).all(|(keys, _)| !keys.contains("Ctrl-C")));
    // Drawn, tall enough for every row.
    let mut help = app(3);
    help.on_key(letter('?'));
    let in_terminal = text_in(&help, false, 120, 100);
    let in_page = text_in(&help, true, 120, 100);
    has(&in_terminal, "q, Ctrl-C quit");
    has(&in_page, "? this help");
    has(&in_page, "both ways");
    has(&in_terminal, "both ways");
    has(&in_terminal, "a add the contracts the fetch between scans");
    has_not(&in_page, "add the contracts");
    has_not(&in_page, "Ctrl-C");
    has_not(&in_page, "quit");
}

/// The screen as the page draws it (`page`) or the terminal does, cell by cell.
fn buffer_in(app: &App, page: bool, width: u16, height: u16) -> ratatui::buffer::Buffer {
    let statics = StaticData::default();
    let info = Info {
        statics: &statics,
        stats: &stats(),
        orders_budget: None,
        orders_error_limit: ErrorLimit::Unanswered,
        now: NOW,
        page,
    };
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            draw(frame, app, &info);
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

/// The cells of the rows of the screen that have `text`, with the symbols that are not spaces.
fn cells_of(buffer: &ratatui::buffer::Buffer, text: &str) -> Vec<ratatui::buffer::Cell> {
    let rows = 0..buffer.area.height;
    let line = |y| -> String {
        (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect()
    };
    let found = rows.filter(|y| line(*y).contains(text)).collect::<Vec<_>>();
    assert_eq!(found.len(), 1, "one row has {text}");
    // Inside the window's frame.
    (1..buffer.area.width - 1)
        .map(|x| buffer[(x, found[0])].clone())
        .filter(|cell| cell.symbol() != " ")
        .collect()
}

#[test]
fn a_deal_whose_stations_are_a_favorite_has_a_plus_before_it() {
    // The three rows of the table, which have the volume the details repeat further down.
    let listed = |view: &App, width, height| -> Vec<String> {
        let (rows, _) = screen(view, width, height);
        let table = rows.into_iter().filter(|row| row.contains("1.23k"));
        table.take(3).collect()
    };
    let mut view = with_favorites(&[1]);
    let rows = listed(&view, 80, 24);
    assert!(rows[0].starts_with("   From0"), "{}", rows[0]);
    assert!(rows[1].starts_with(" + From1"), "{}", rows[1]);
    assert!(rows[2].starts_with("   From2"), "{}", rows[2]);
    // The mark of a re-check comes first, and a deal that is gone keeps both.
    first_row(&mut view).checked = Some(checked(State::Gone));
    view.results.as_mut().unwrap().rows[1].checked = Some(checked(State::Changed));
    let rows = listed(&view, 120, 40);
    assert!(rows[0].starts_with("x  From0"), "{}", rows[0]);
    assert!(rows[1].starts_with("*+ From1"), "{}", rows[1]);
    // A pair that is only another place to deliver to is not marked.
    let mut other = with_favorites(&[]);
    let mut elsewhere = favorite(0);
    elsewhere.to = other.results.as_ref().unwrap().rows[0].deal.others[0].to;
    other.favorites.mark(elsewhere);
    assert!(
        listed(&other, 80, 24)
            .iter()
            .all(|row| row.starts_with("   "))
    );
}

/// The view of [`with_favorites`] with the favorites shown.
fn favorites_of(ranks: &[usize]) -> App {
    let mut view = with_favorites(ranks);
    view.on_key(letter('M'));
    assert_eq!(view.listing, Listing::Favorites);
    view
}

/// The rows of the table on screen, which have the volume the details repeat further down, as
/// many as there are `rows`.
fn table_rows(view: &App, width: u16, height: u16, rows: usize) -> Vec<String> {
    let (shown, _) = screen(view, width, height);
    let table = shown.into_iter().filter(|row| row.contains("1.23k"));
    table.take(rows).collect()
}

#[test]
fn the_favorites_are_the_list_in_their_order_with_the_deals_found() {
    let mut view = favorites_of(&[2, 0]);
    view.favorites.mark(favorite(5));
    let answer = Answer {
        row: row(5),
        covered: true,
    };
    view.answers.insert(answer.pair(), answer);
    for page in [false, true] {
        let shown = text_in(&view, page, 120, 40);
        has(&shown, "Favorites, 1 of 3");
        has_not(&shown, "Deals by");
        let first = flat(&shown).find("From2 VIII").expect("the first");
        let second = flat(&shown).find("From0 VIII").expect("the second");
        let third = flat(&shown).find("From5 VIII").expect("the third");
        assert!(first < second && second < third);
        // The figures of each deal, as the list gives them, and its items in the details.
        has(&shown, "2 0.5 1.23k 192M 48.0M 24.0M 25.0% 3m");
        has(&shown, "2 0.5 1.23k 180M 45.0M 22.5M 25.0% 6m");
        has(&shown, "First Item 2");
        has(&shown, "Second Item 2");
    }
    let rows = table_rows(&view, 80, 24, 3);
    for row in &rows {
        assert!(row.starts_with(" + From"), "{row}");
    }
}

#[test]
fn the_favorites_say_when_there_are_none() {
    let view = favorites_of(&[]);
    let (rows, layout) = screen(&view, 80, 24);
    let shown = rows.join("\n");
    has(&shown, "Favorites");
    has(
        &shown,
        "There are no favorites. m in the search's list marks the selected deal's two stations, \
         and M goes back to it",
    );
    assert_eq!(layout.table, 0);
}

#[test]
fn a_favorite_that_is_gone_is_red_and_crossed_out_in_the_terminal_and_in_the_page() {
    use ratatui::style::{Color, Modifier};
    let mut view = favorites_of(&[0, 1, 2]);
    // Found gone by a search; its row is the deal from before.
    view.favorites.edit(1).gone = true;
    for page in [false, true] {
        let buffer = buffer_in(&view, page, 120, 40);
        let kept = |text| cells_of(&buffer, text);
        let cells = kept(" + From1");
        assert!(cells.len() >= 15);
        for cell in cells {
            let crossed = cell.modifier.contains(Modifier::CROSSED_OUT);
            assert!(crossed && cell.fg == Color::Red, "{cell:?}, page {page}");
        }
        // Another favorite is neither red nor crossed out.
        for cell in kept(" + From2") {
            assert!(!cell.modifier.contains(Modifier::CROSSED_OUT));
            assert_ne!(cell.fg, Color::Red);
        }
        let first = kept(" + From0");
        assert!(
            first
                .iter()
                .all(|cell| cell.modifier.contains(Modifier::REVERSED))
        );
    }
    // The details say so first.
    view.on_key(letter('j'));
    let shown = text_in(&view, false, 120, 40);
    has(
        &shown,
        "Gone: the last search that covered these two stations found no deal between them",
    );
}

#[test]
fn a_gone_favorite_that_is_selected_is_crossed_out_and_reversed() {
    use ratatui::style::Modifier;
    let mut view = favorites_of(&[0]);
    view.favorites.edit(0).gone = true;
    for page in [false, true] {
        let buffer = buffer_in(&view, page, 120, 40);
        for cell in cells_of(&buffer, " + From0") {
            let both = Modifier::CROSSED_OUT | Modifier::REVERSED;
            assert!(cell.modifier.contains(both), "{cell:?}");
        }
    }
}

#[test]
fn a_favorite_the_last_search_did_not_cover_is_marked_and_says_what_r_does() {
    let mut view = favorites_of(&[0, 1]);
    fn answer(view: &mut App) -> &mut Answer {
        view.answers.get_mut(&row(1).pair()).unwrap()
    }
    answer(&mut view).covered = false;
    let rows = table_rows(&view, 80, 24, 2);
    assert!(rows[0].starts_with(" + From0"), "{}", rows[0]);
    assert!(rows[1].starts_with("?+ From1"), "{}", rows[1]);
    // Its row is the deal last found, and the details say what r does.
    view.on_key(letter('j'));
    let shown = text_in(&view, false, 120, 40);
    has(&shown, "Not covered by the last search");
    has(
        &shown,
        "r fetches the books it lacks, whole, and finds the deal between them",
    );
    has(&shown, "First Item 1");
    // The mark of a re-check gives way to it, and comes back once it is covered.
    answer(&mut view).row.checked = Some(checked(State::Changed));
    assert!(table_rows(&view, 80, 24, 2)[1].starts_with("?+ From1"));
    answer(&mut view).covered = true;
    assert!(table_rows(&view, 80, 24, 2)[1].starts_with("*+ From1"));
    has_not(&text_in(&view, false, 120, 40), "Not covered");
    // The help says what ? is.
    view.on_key(letter('?'));
    has(
        &text_in(&view, false, 120, 100),
        "In the favorites, ? in its place says the last search did not cover the favorite's two \
         stations.",
    );
}

#[test]
fn a_favorite_with_its_figures_alone_shows_them_with_no_cost_and_no_items() {
    let mut view = with_favorites(&[]);
    view.favorites.mark(favorite(4));
    view.on_key(letter('M'));
    let shown = text_in(&view, false, 120, 40);
    has(&shown, "?+ Source4 Sink4 2 ? 1.23k ? 46.0M 23.0M ? 5h");
    has(&shown, "From Source4");
    has(&shown, "To Sink4");
    has(
        &shown,
        "Last seen 5h ago: profit 46.0M (23.0M per jump), 1,234.0 m3. No deal between them is in \
         memory, so there are no items",
    );
    has_not(&shown, "Route");
}

#[test]
fn an_age_from_a_hand_edited_file_does_not_overflow() {
    for (seen, now_shown) in [(i64::MIN, false), (i64::MAX, true)] {
        let mut view = with_favorites(&[]);
        let mut kept = favorite(0);
        kept.figures.seen = seen;
        view.favorites.mark(kept);
        view.on_key(letter('M'));
        // A time in the future shows as 0s; against the far past the difference saturates.
        let shown = text_in(&view, false, 120, 40);
        assert_eq!(
            flat(&shown).contains("Last seen 0s ago"),
            now_shown,
            "{shown}"
        );
        has(&shown, "Last seen");
    }
}

#[test]
fn a_control_character_in_a_name_from_the_file_is_replaced_before_it_is_drawn() {
    let mut view = with_favorites(&[]);
    let mut changed = favorite(0);
    changed.from_name = "Evil\u{1b}[2J\u{1b}]52;c;AAAA\u{7}".to_string();
    changed.to_name = "Tab\there\r\n\u{85}x".to_string();
    view.favorites.mark(changed);
    view.on_key(letter('M'));
    for page in [false, true] {
        let buffer = buffer_in(&view, page, 120, 40);
        let symbols: String = buffer.content().iter().map(|cell| cell.symbol()).collect();
        assert!(
            !symbols.chars().any(char::is_control),
            "page {page}: {symbols:?}"
        );
        assert!(symbols.contains("Evil\u{fffd}[2J\u{fffd}]52;c;AAAA\u{fffd}"));
        assert!(symbols.contains("Tab\u{fffd}here\u{fffd}\u{fffd}\u{fffd}x"));
    }
}

#[test]
fn a_favorite_without_a_name_is_shown_by_its_system_and_id() {
    let mut view = with_favorites(&[]);
    let mut kept = favorite(0);
    kept.from_name.clear();
    view.favorites.mark(kept);
    view.on_key(letter('M'));
    let shown = text_in(&view, false, 120, 40);
    has(&shown, "From system 0 (station 60000000)");
}

#[test]
fn the_favorites_scroll_to_the_selected_one_and_report_their_size() {
    let mut view = app(6);
    for number in 0..30 {
        let mut favorite = favorite(0);
        favorite.from.location += 1_000_000 * number;
        favorite.from_name = format!("Source{number}");
        view.favorites.mark(favorite);
    }
    view.on_key(letter('M'));
    let (rows, layout) = screen(&view, 80, 24);
    assert!(layout.table > 0 && layout.table < 30, "{layout:?}");
    has(&rows.join("\n"), "Favorites, 1 of 30");
    has(&rows.join("\n"), "Source0 ");
    has_not(&rows.join("\n"), "Source29 ");
    view.on_key(key(KeyCode::End));
    let (rows, _) = screen(&view, 80, 24);
    has(&rows.join("\n"), "Favorites, 30 of 30");
    has(&rows.join("\n"), "Source29 ");
    has_not(&rows.join("\n"), "Source0 ");
}

#[test]
fn the_help_lists_the_favorite_keys() {
    let mut help = app(3);
    help.on_key(letter('?'));
    for page in [false, true] {
        let shown = text_in(&help, page, 120, 100);
        has(
            &shown,
            "m mark the selected deal's two stations as a favorite",
        );
        has(
            &shown,
            "M the favorites in place of this list, and M again comes back",
        );
        has(
            &shown,
            "One the last search did not cover is marked ? and keeps what was seen last",
        );
        has(
            &shown,
            "There, Tab, e, r, c, C, /, n, N and the moves do as here",
        );
        has(&shown, "m and d remove it; K and J move it up and down");
        has(&shown, "f, v, u, s, S, F, b and i come back to this list");
        has(&shown, "Esc stop a scan, a re-check, i, or r on a favorite");
        has(
            &shown,
            "A + after that mark says the deal's two stations are a favorite.",
        );
    }
    assert!(HELP_KEYS.iter().any(|(keys, _)| *keys == "m"));
    assert!(HELP_KEYS.iter().any(|(keys, _)| *keys == "M"));
    // The sort keys stay in the help, though the footer gave their place up.
    has(&text_in(&help, true, 120, 100), "s next sort");
    has(&text_in(&help, true, 120, 100), "S turn the list round");
}

/// The color each character of a footer line has to be drawn in: the keys yellow, the words and
/// what stands between the pairs in the default one.
fn footer_colors(line: &Footer) -> Vec<(char, ratatui::style::Color)> {
    use ratatui::style::Color;
    let mut colors = Vec::new();
    for (at, (key, words)) in line.pairs.iter().enumerate() {
        if at > 0 {
            colors.extend(line.gap.chars().map(|c| (c, Color::Reset)));
        }
        colors.extend(key.chars().map(|c| (c, Color::Yellow)));
        colors.extend(format!(" {words}").chars().map(|c| (c, Color::Reset)));
    }
    colors
}

/// What the last row of the screen has to look like at `width`: the line cut as `cut` cuts it,
/// with the colors of the characters that are left.
fn expected_footer(line: &Footer, width: usize) -> Vec<(char, ratatui::style::Color)> {
    let mut colors = footer_colors(line);
    if colors.len() > width {
        // The ellipsis has the style of the character it replaces.
        let replaced = colors[width - 1].1;
        colors.truncate(width - 1);
        colors.push(('…', replaced));
    }
    colors
}

/// The last row of the footer drawn alone in `width` columns, which `draw` never gives less than
/// `MIN_WIDTH`.
fn footer_row(view: &App, page: bool, width: u16) -> Vec<(char, ratatui::style::Color)> {
    let mut terminal = Terminal::new(TestBackend::new(width, 2)).unwrap();
    terminal
        .draw(|frame| draw_footer(frame, frame.area(), view, page))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..width)
        .map(|x| {
            let cell = &buffer[(x, 1)];
            (cell.symbol().chars().next().unwrap_or(' '), cell.fg)
        })
        .collect()
}

#[test]
fn every_footer_line_draws_its_keys_in_yellow_and_its_words_in_white() {
    use ratatui::style::Color;
    for (name, view, _, _) in footers() {
        for page in [true, false] {
            let line = footer_line(&view, page);
            let expected = expected_footer(&line, 100);
            let row = footer_row(&view, page, 100);
            assert_eq!(row[..expected.len()], expected[..], "{name}, page {page}");
            assert!(
                row.iter().all(|cell| cell.1 != Color::DarkGray),
                "{name}, page {page}: dark gray"
            );
            assert!(
                expected.iter().any(|c| c.1 == Color::Yellow)
                    && expected.iter().any(|c| c.1 == Color::Reset && c.0 != ' '),
                "{name}: the line has keys and words"
            );
            let text: String = expected.iter().map(|c| c.0).collect();
            assert_eq!(text, line.text(), "{name}: the text is the pairs'");
        }
    }
}

#[test]
fn a_footer_line_cut_at_a_narrow_width_keeps_the_styles_of_what_is_left() {
    for (name, view, _, _) in footers() {
        for page in [true, false] {
            let line = footer_line(&view, page);
            for width in [10_u16, 23, 40] {
                let mut expected = expected_footer(&line, usize::from(width));
                expected.resize(usize::from(width), (' ', ratatui::style::Color::Reset));
                let row = footer_row(&view, page, width);
                if footer_colors(&line).len() > usize::from(width) {
                    assert_eq!(expected.last().map(|c| c.0), Some('…'));
                }
                assert_eq!(row, expected, "{name}, page {page}, {width} columns");
            }
        }
    }
}

#[test]
fn the_status_line_above_the_keys_keeps_its_colors() {
    use ratatui::style::{Color, Modifier};
    let mut view = app(3);
    let first = |view: &App| {
        let buffer = buffer_in(view, false, 80, 30);
        let cell = buffer[(0, 28)].clone();
        (cell.symbol().to_string(), cell.fg, cell.modifier)
    };
    view.status = Some(("Plain".to_string(), false));
    assert_eq!(first(&view).1, Color::Cyan);
    view.status = Some(("Broken".to_string(), true));
    assert_eq!(first(&view).1, Color::Red);
    view.status = None;
    for part in "/rare".chars() {
        view.on_key(letter(part));
    }
    let (symbol, _, modifier) = first(&view);
    assert_eq!(symbol, "/");
    assert!(modifier.contains(Modifier::BOLD));
}

// Presets of the filters form (ADR 0033).

/// The filters form over results, with presets of these names saved.
fn with_presets(names: &[&str]) -> App {
    let mut view = app(3);
    view.on_key(letter('f'));
    for name in names {
        view.presets.put(Preset::new(name, []));
    }
    view
}

#[test]
fn the_name_prompt_shows_what_is_typed_over_the_form() {
    for (width, height) in SIZES {
        let mut view = with_presets(&[]);
        view.on_key(control('s'));
        let shown = text(&view, width, height);
        has(&shown, "Save the filters as a preset");
        has(&shown, "Name: _");
        has(
            &shown,
            "Saves the 20 fields of the filters as they are typed",
        );
        has(&shown, "Filters: what is fetched and carried");
        for it in "Jita run".chars() {
            view.on_key(letter(it));
        }
        has(&text(&view, width, height), "Name: Jita run_");
        // A name with control characters is cleaned, and one that is too long keeps its end.
        view.on_key(control('u'));
        for it in "a\u{1b}[2Jb".chars() {
            view.on_key(letter(it));
        }
        let shown = text(&view, width, height);
        has(&shown, "Name: a\u{fffd}[2Jb_");
        assert!(!shown.contains('\u{1b}'));
    }
}

/// The filters form after loading a preset that lacks the least return of a unit and the contract
/// count.
fn with_two_fields_marked() -> App {
    let mut view = with_presets(&[]);
    let values = crate::presets::FIELDS
        .iter()
        .filter(|field| !matches!(field, Field::MinItemRoi | Field::ContractScanCount))
        .map(|&field| match field.is_flag() {
            true => (field, crate::presets::Value::Flag(false)),
            false => (field, crate::presets::Value::Text("1".into())),
        });
    view.presets.put(Preset::new("Old", values));
    view.on_key(control('o'));
    view.on_key(key(KeyCode::Enter));
    view
}

/// The colour of the first cell of the first row that holds `part`.
fn colour_of(app: &App, width: u16, height: u16, part: &str) -> ratatui::style::Color {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let statics = world(&[(1, 0.9, 1)], &[]);
    let stats = stats();
    let info = Info {
        statics: &statics,
        stats: &stats,
        orders_budget: None,
        orders_error_limit: ErrorLimit::Left {
            errors: 98,
            resets_in: 41,
        },
        now: NOW,
        page: false,
    };
    terminal.draw(|frame| _ = draw(frame, app, &info)).unwrap();
    let buffer = terminal.backend().buffer();
    for y in 0..height {
        let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
        if let Some(at) = row.find(part) {
            return buffer[(row[..at].chars().count() as u16, y)].fg;
        }
    }
    panic!("no row of {part}");
}

#[test]
fn the_fields_a_preset_lacks_have_red_labels_and_a_note_at_80_by_24_and_120_by_40() {
    for (width, height) in [(80, 24), (120, 40)] {
        let view = with_two_fields_marked();
        let (rows, _) = screen(&view, width, height);
        let note = "Not in the preset, kept as they were: Min item ROI %, Contract count. \
                    Ctrl-S saves them into it.";
        assert!(flat(&rows.join("\n")).contains(note), "{rows:#?}");
        let at = |part: &str| rows.iter().position(|row| row.contains(part));
        assert_eq!(at("From "), Some(1));
        if height == 24 {
            // The note wraps to two rows, pinned above the focused field's hint; the fields
            // scroll (P15-2), the focus being on the first.
            assert_eq!(at("Not in the preset"), Some(18), "{rows:#?}");
            assert_eq!(at("saves them into it."), Some(19), "{rows:#?}");
            assert_eq!(at("From: any"), Some(20), "{rows:#?}");
            assert!(rows[21].starts_with('└'), "{rows:#?}");
            assert!(at("↓ 5 more").is_some(), "{rows:#?}");
            continue;
        }
        assert_eq!(at("Contract count"), Some(20), "{rows:#?}");
        for (label, red) in [
            ("Min item ROI %", true),
            ("Contract count", true),
            ("Min ROI %", false),
            ("Structures", false),
        ] {
            let colour = colour_of(&view, width, height, label);
            assert_eq!(
                colour == ratatui::style::Color::Red,
                red,
                "{label} at {width}x{height}"
            );
        }
    }
}

#[test]
fn a_preset_with_every_field_shows_no_note_and_a_typed_field_loses_its_mark() {
    let mut view = with_presets(&[]);
    view.on_key(control('s'));
    for it in "Whole".chars() {
        view.on_key(letter(it));
    }
    view.on_key(key(KeyCode::Enter));
    view.on_key(control('o'));
    view.on_key(key(KeyCode::Enter));
    assert!(view.form.as_ref().unwrap().unsaved().is_empty());
    has_not(&text(&view, 80, 24), "Not in the preset");
    let mut view = with_two_fields_marked();
    view.form.as_mut().unwrap().focus = Field::MinItemRoi;
    view.on_key(letter('5'));
    let shown = text(&view, 80, 24);
    has(&shown, "kept as they were: Contract count. Ctrl-S");
    assert_ne!(
        colour_of(&view, 80, 24, "Min item ROI %"),
        ratatui::style::Color::Red
    );
}

#[test]
fn a_mistake_still_reads_as_one_beside_a_marked_field() {
    let statics = world(&[(1, 0.9, 1)], &[]);
    let mut view = with_two_fields_marked();
    let form = view.form.as_mut().unwrap();
    let typed = form_with(form, Field::MinItemRoi, "x");
    // Typing took the mark; mark the fields again, then show a mistake beside one of them.
    form.load(&Preset::new("none", []));
    form.set_mistakes(Options::parse(&typed, &statics, true).unwrap_err());
    assert!(form.is_unsaved(Field::MinItemRoi));
    assert!(form.mistake(Field::MinItemRoi).is_some());
    assert_eq!(
        colour_of(&view, 120, 40, "Min item ROI %"),
        ratatui::style::Color::Red
    );
    assert_eq!(
        colour_of(&view, 120, 40, "'x' is not"),
        ratatui::style::Color::Red
    );
    has(&text(&view, 120, 40), "'x' is not a percentage above zero");
    // A marked field without a mistake has its label red and its hint grey.
    assert_eq!(
        colour_of(&view, 120, 40, "Contract count"),
        ratatui::style::Color::Red
    );
}

#[test]
fn the_overwrite_question_names_the_preset() {
    let mut view = with_presets(&["Hauler"]);
    view.on_key(control('s'));
    for it in "Hauler".chars() {
        view.on_key(letter(it));
    }
    view.on_key(key(KeyCode::Enter));
    for (width, height) in SIZES {
        let shown = text(&view, width, height);
        has(&shown, "Overwrite the preset?");
        has(
            &shown,
            "A preset named 'Hauler' is saved. Overwrite it with the",
        );
        has(&shown, "fields as they are now?");
        has(&shown, "y overwrites n or Esc keeps the old one");
    }
}

#[test]
fn the_overwrite_question_cleans_the_name() {
    let odd = "a\u{1b}[31mb";
    let mut view = with_presets(&[odd]);
    view.on_key(control('s'));
    for it in odd.chars() {
        view.on_key(letter(it));
    }
    view.on_key(key(KeyCode::Enter));
    assert!(matches!(view.overlay, Overlay::Overwrite(_)));
    let shown = text(&view, 80, 24);
    assert!(!shown.contains('\u{1b}'));
    has(&shown, "'a\u{fffd}[31mb' is saved");
}

#[test]
fn the_list_shows_the_presets_in_order_with_the_selected_one_marked() {
    let mut view = with_presets(&["Zed", "Amy", "a\u{1b}[31mb"]);
    view.on_key(control('o'));
    view.on_key(key(KeyCode::Down));
    for (width, height) in SIZES {
        let rows = screen(&view, width, height).0;
        let shown = rows.join("\n");
        has(&shown, "Presets");
        assert!(!shown.contains('\u{1b}'));
        let at = |name: &str| rows.iter().position(|row| row.contains(name)).unwrap();
        let (zed, amy, odd) = (at("Zed"), at("Amy"), at("a\u{fffd}[31mb"));
        assert!(zed < amy && amy < odd, "in the order saved");
        assert!(rows[amy].contains("> Amy") && rows[zed].contains("  Zed"));
        assert!(!rows[odd].contains('>'));
    }
    // The selected row is the one in yellow.
    let buffer = buffer_in(&view, false, 80, 24);
    let colour = |name: &str| {
        let rows = 0..buffer.area.height;
        let rows = rows.map(|y| {
            let row: String = (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect();
            (y, row)
        });
        let (y, row) = rows
            .into_iter()
            .find(|(_, row)| row.contains(name))
            .unwrap();
        let x = row
            .chars()
            .position(|letter| letter == name.chars().next().unwrap());
        buffer[(x.unwrap() as u16, y)].fg
    };
    assert_eq!(colour("> Amy"), ratatui::style::Color::Yellow);
    assert_ne!(colour("  Zed"), ratatui::style::Color::Yellow);
    // The selected name is cleaned too.
    view.on_key(key(KeyCode::Down));
    let shown = text(&view, 80, 24);
    assert!(!shown.contains('\u{1b}'));
    has(&shown, "> a\u{fffd}[31mb");
}

#[test]
fn a_long_list_scrolls_to_keep_the_selected_preset_in_view() {
    let names: Vec<String> = (0..40)
        .map(|number| format!("Preset {number:02}"))
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut view = with_presets(&refs);
    view.on_key(control('o'));
    let shown = text(&view, 80, 24);
    has(&shown, "Presets, rows 1 to 20 of 40");
    has(&shown, "> Preset 00");
    has_not(&shown, "Preset 21");
    view.on_key(key(KeyCode::End));
    let shown = text(&view, 80, 24);
    has(&shown, "Presets, rows 21 to 40 of 40");
    has(&shown, "> Preset 39");
    has_not(&shown, "Preset 00");
    // Past the first screen, the selected one is the last visible.
    view.on_key(key(KeyCode::Home));
    for _ in 0..25 {
        view.on_key(key(KeyCode::Down));
    }
    let shown = text(&view, 80, 24);
    has(&shown, "> Preset 25");
    has(&shown, "Presets, rows 7 to 26 of 40");
}

#[test]
fn the_help_has_the_presets_in_the_terminal_and_not_in_the_page() {
    let mut help = app(3);
    help.on_key(letter('?'));
    let in_terminal = text_in(&help, false, 120, 100);
    help.offers_presets = false;
    let in_page = text_in(&help, true, 120, 100);
    has(
        &in_terminal,
        "Ctrl-S asks for a name and saves the form's fields as typed",
    );
    has(&in_terminal, "--preset NAME starts with one");
    has_not(&in_page, "Ctrl-S");
    has_not(&in_page, "--preset");
    has(&in_page, "? this help");
}

#[test]
fn pgdn_in_the_list_of_presets_moves_the_rows_of_its_window() {
    let names: Vec<String> = (0..40)
        .map(|number| format!("Preset {number:02}"))
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    for (height, visible) in [(24, 20), (40, 36)] {
        let mut view = with_presets(&refs);
        view.on_key(control('o'));
        let (_, layout) = screen(&view, 80, height);
        assert_eq!(layout.popup, (40, visible), "rows and the rows on screen");
        view.set_layout(layout);
        view.on_key(key(KeyCode::PageDown));
        assert_eq!(view.overlay, Overlay::Presets(visible));
        view.on_key(key(KeyCode::PageUp));
        assert_eq!(view.overlay, Overlay::Presets(0));
    }
}

// Extra costs (ADR 0034).

/// A row of 200M of goods earning 50M over 2 jumps, with 2M for the haul and 1.5M a jump taken off.
fn with_extra_costs() -> Row {
    let mut row = row(0);
    row.deal.extra = crate::deals::Extra {
        fixed: 2e6,
        per_jump: 1.5e6,
    };
    row.deal.profit -= 5e6;
    row
}

#[test]
fn the_cost_column_has_the_extra_and_the_details_each_part() {
    let mut app = app(1);
    first_row(&mut app).deal = with_extra_costs().deal;
    for (width, height) in SIZES {
        // 45M on 205M.
        has(
            &text(&app, width, height),
            "2 0.5 1.23k 205M 45.0M 22.5M 22.0%",
        );
    }
    for width in [80, 120] {
        let text = all_details(&with_extra_costs(), width);
        has(&text, "Profit 45.0M (22.5M per jump), cost 205M, ROI 22.0%");
        let lines: Vec<&str> = text.lines().collect();
        let at = lines
            .iter()
            .position(|line| line.starts_with("Profit "))
            .unwrap();
        assert_eq!(
            lines[at + 1..at + 4],
            [
                "Goods 200M",
                "Fixed extra 2.00M",
                "Per-jump extra 3.00M (2 jumps at 1.50M)"
            ],
            "{text}"
        );
        let plain = all_details(&row(0), width);
        has(&plain, "cost 200M");
        has_not(&plain, "Goods");
        has_not(&plain, "extra");
        // Either amount alone is an extra cost.
        let mut per_jump = row(0);
        per_jump.deal.extra.per_jump = 1e6;
        let text = all_details(&per_jump, width);
        has(&text, "Goods 200M");
        has(&text, "Fixed extra 0.00");
        has(&text, "Per-jump extra 2.00M (2 jumps at 1.00M)");
    }
}

#[test]
fn the_extra_costs_on_screen_are_those_of_the_deals() {
    let mut app = app(1);
    let results = app.results.as_mut().unwrap();
    results.settings.set(Field::ExtraCost, Some("2M"));
    results.settings.set(Field::ExtraCostPerJump, Some("150k"));
    has(
        &text(&app, 120, 40),
        "60k m3, extra 2M, extra/jump 150k, min profit 1M, accounting 0",
    );
}

#[test]
fn a_refused_least_return_of_a_unit_is_shown_in_full_at_80_by_24_with_a_note() {
    let statics = world(&[(1, 0.9, 1)], &[]);
    for typed in ["0", "x", "-1", "1e3"] {
        let mut app = App::new(settings("60k"));
        let form = app.form.as_mut().unwrap();
        let typed_settings = form_with(form, Field::MinItemRoi, typed);
        form.set_mistakes(Options::parse(&typed_settings, &statics, true).unwrap_err());
        form.note = Some("The saved settings are not used".to_string());
        let (rows, _) = screen(&app, 80, 24);
        let at = |part: &str| rows.iter().position(|row| row.contains(part));
        assert!(at("> Min item ROI %").unwrap() < 17, "{rows:#?}");
        assert_eq!(at("The saved settings are not used"), Some(19));
        let said =
            format!("Min item ROI %: '{typed}' is not a percentage above zero, such as 5 or 2.5");
        assert_eq!(at(&said), Some(20), "{rows:#?}");
        assert!(at("more").is_some(), "{rows:#?}");
        assert!(rows[21].starts_with('└'), "{rows:#?}");
    }
}

#[test]
fn the_hint_of_the_focused_field_is_said_under_the_form_at_every_size() {
    let mut app = App::new(settings("60k"));
    let form = app.form.as_mut().unwrap();
    form.focus = Field::MinItemRoi;
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        has(&shown, "of each unit carried. Blank: none");
        // Beside the field and under the form, with an empty row before it (ADR 0035).
        has(&shown, "Min item ROI %: of each unit carried. Blank: none");
        let (rows, _) = screen(&app, width, height);
        let last = rows.iter().position(|row| row.contains("Contract count"));
        assert!(rows[last.unwrap() + 1].trim_matches(['│', ' ']).is_empty());
        assert!(rows[last.unwrap() + 2].contains("Min item ROI %: of each"));
    }
}

#[test]
fn a_refused_contract_count_is_shown_in_full_at_80_by_24_with_a_note() {
    let statics = world(&[(1, 0.9, 1)], &[]);
    for typed in ["0", "50001", "x", "1.5", "-3"] {
        let mut app = App::new(settings("60k"));
        let form = app.form.as_mut().unwrap();
        let typed = form_with(form, Field::ContractScanCount, typed);
        form.set_mistakes(Options::parse(&typed, &statics, true).unwrap_err());
        form.note = Some("The saved settings are not used".to_string());
        let (rows, _) = screen(&app, 80, 24);
        let at = |part: &str| rows.iter().position(|row| row.contains(part));
        assert!(at("> Contract count").is_some(), "{rows:#?}");
        assert_eq!(at("The saved settings are not used"), Some(19));
        let said = "Contract count: takes a whole number from 1 to 50,000, not '";
        assert_eq!(at(said), Some(20), "{rows:#?}");
        assert!(rows[21].starts_with('└'), "{rows:#?}");
    }
}

/// The place and the style of the rows of `lines` that start with each of `names`.
fn colours_of(lines: &[(String, Style)], names: &[&str]) -> Vec<(usize, Style)> {
    names
        .iter()
        .map(|name| {
            let at = lines.iter().position(|(text, _)| text.starts_with(name));
            let at = at.unwrap_or_else(|| panic!("no row of {name}"));
            (at, lines[at].1)
        })
        .collect()
}

#[test]
fn a_contract_is_named_in_the_details_with_its_figures_and_its_two_volumes() {
    let row = with_contract();
    for width in [80, 120] {
        let text = all_details(&row, width);
        has(
            &text,
            "Contract 7654321 for 150M, \"Cheap ships\", issuer 2112000001, expires in 2d",
        );
        has(
            &text,
            "120.0 m3 pays its price and the minimum profit, 2,500.0 m3 in all",
        );
        has(
            &text,
            "Carries 90.0 m3, which sells for 6.00M, profit 25.0M after its price",
        );
        has(&text, "units carried sells for m3 flags use");
        // The market goods come first, then the contract, then the route.
        let at = |part: &str| text.find(part).unwrap_or_else(|| panic!("{part}"));
        assert!(at("First Item 0") < at("Contract 7654321"));
        assert!(at("Contract 7654321") < at("Route"));
    }
    // What a contract may lack is left out, and one past its time says so.
    let mut bare = with_contract();
    bare.deal.lots[0].title = Some("  ".to_string());
    bare.deal.lots[0].issuer_id = None;
    bare.deal.lots[0].expires = NOW - 1;
    let text = all_details(&bare, 120);
    has(&text, "Contract 7654321 for 150M, expired");
    bare.deal.lots[0].expires = NOW;
    has(
        &all_details(&bare, 120),
        "Contract 7654321 for 150M, expired",
    );
    bare.deal.lots[0].expires = NOW + 1;
    has(
        &all_details(&bare, 120),
        "Contract 7654321 for 150M, expires in 1s",
    );
    has_not(&text, "issuer");
    has_not(&text, "\"");
}

#[test]
fn a_contracts_volume_that_pays_names_the_minimums_when_a_least_return_is_set() {
    let row = with_contract();
    let (old, new) = (
        "120.0 m3 pays its price and the minimum profit, 2,500.0 m3 in all",
        "120.0 m3 pays its price and the minimums, 2,500.0 m3 in all",
    );
    for least in [false, true] {
        let lines = details::lines(&row, 80, NOW, if least { 0.003 } else { 0.0 });
        let text: Vec<String> = lines.into_iter().map(|(text, _)| text).collect();
        let text = text.join("\n");
        has(&text, if least { new } else { old });
        has_not(&text, if least { old } else { new });
    }
    // The view takes it from the options that the rows were searched with.
    for share in [0.0, 0.3] {
        let mut view = app(1);
        *first_row(&mut view) = with_contract();
        view.results.as_mut().unwrap().options.params.min_item_roi = share;
        let (screen, _) = screen(&view, 120, 70);
        let screen = screen.join("\n");
        let (shown, hidden) = match share > 0.0 {
            true => (
                "pays its price and the minimums,",
                "and the minimum profit,",
            ),
            false => (
                "pays its price and the minimum profit,",
                "and the minimums,",
            ),
        };
        has(&screen, shown);
        has_not(&screen, hidden);
    }
    // A deal filled again under a least return to meet the minimum return holds its contracts to
    // it, though none was asked for (ADR 0035).
    let mut raised = with_contract();
    raised.deal.min_item_roi = 0.0451;
    let lines = details::lines(&raised, 80, NOW, 0.0);
    let text: Vec<String> = lines.into_iter().map(|(text, _)| text).collect();
    has(&text.join("\n"), new);
}

#[test]
fn a_deal_filled_again_says_the_least_return_it_was_found_with() {
    let said = "Min item ROI raised to 4.51% to meet min ROI";
    let text = |found_with: f64, least: f64| {
        let mut row = with_contract();
        row.deal.min_item_roi = found_with;
        let lines = details::lines(&row, 80, NOW, least);
        let rows: Vec<String> = lines.into_iter().map(|(text, _)| text).collect();
        rows.join("\n")
    };
    has(&text(0.0451, 0.0), said);
    has(&text(0.0451, 0.04), said);
    // Found with the option's own, or with none, it says nothing of it.
    has_not(&text(0.0451, 0.0451), "raised");
    has_not(&text(0.0, 0.0), "raised");
    has_not(&text(0.04, 0.04), "raised");
    // On the screen, from the options the rows were searched with.
    let mut view = app(1);
    first_row(&mut view).deal.min_item_roi = 0.0451;
    view.results.as_mut().unwrap().options.params.min_item_roi = 0.04;
    let (screen, _) = screen(&view, 120, 40);
    has(&screen.join("\n"), said);
}

#[test]
fn a_contracts_items_are_listed_in_order_in_two_colours_and_dimmed() {
    use ratatui::style::Color;
    let row = with_contract();
    let names = [
        "Alpha Module",
        "Beta Charge",
        "Gamma Ore",
        "Abyssal Module",
        "Alpha Blueprint (blueprint copy)",
    ];
    for width in [120, 40] {
        let lines = details::lines(&row, width, NOW, 0.0);
        let found = colours_of(&lines, &names);
        // In the order of the contract, whether with their figures or those on the row below.
        let places: Vec<usize> = found.iter().map(|(at, _)| *at).collect();
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "{places:?}"
        );
        let colours: Vec<Style> = found.iter().map(|(_, style)| *style).collect();
        let [needed, carried, left] = [Color::Green, Color::Cyan, Color::DarkGray];
        let expected = [needed, carried, left, left, left].map(|color| Style::new().fg(color));
        assert_eq!(colours, expected, "width {width}");
    }
    let text = all_details(&row, 120);
    has(&text, "Alpha Module 10 10 5.00M 15.0 needed");
    has(&text, "Beta Charge 100 50 1.00M 75.0 carried");
    has(&text, "Gamma Ore 20 0 0.00 0.0 no room");
    has(&text, "Abyssal Module 1 0 0.00 0.0 no buy order");
    has(
        &text,
        "Alpha Blueprint (blueprint copy) 1 0 0.00 0.0 blueprint copy",
    );
}

#[test]
fn an_item_left_behind_shows_no_sign_and_says_why_in_the_terminal_the_page_and_at_80_columns() {
    let view = contract_list(0);
    for page in [false, true] {
        let text = text_in(&view, page, 120, 40);
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for part in [
            "Gamma Ore 20 0 0.00 0.0 no room",
            "Abyssal Module 1 0 0.00 0.0 no buy order",
            "Alpha Blueprint (blueprint copy) 1 0 0.00 0.0 blueprint copy",
            // Some units carried and some left: the use is the carried one.
            "Beta Charge 100 50 1.00M 75.0 carried",
        ] {
            assert!(flat.contains(part), "{part}\n{text}");
        }
        assert!(
            !text.contains("left behind") && !text.contains("-0"),
            "{text}"
        );
    }
    let row = with_contract();
    for width in [80, 120] {
        let text = all_details(&row, width);
        has_not(&text, "-0");
        has(&text, "no buy order");
    }
}

/// The contract of `with_contract` where its first item is a ship, its second is another ship, and
/// its third is a rig taken as fitted.
fn contract_with_assembled(selected: usize) -> App {
    use crate::deals::Left;
    let mut view = contract_list(selected);
    let row = first_row(&mut view);
    let lot = &mut row.deal.lots[0];
    lot.items[0].assembled = 10;
    lot.items[1].assembled = 100;
    lot.items[2].left = Some(Left::RigLost);
    row.lot_items[0][0] = "Rattlesnake".to_string();
    row.lot_items[0][2] = "Small Hull Rig".to_string();
    view
}

#[test]
fn a_ship_and_a_rig_taken_as_fitted_say_so_in_the_terminal_the_page_and_at_80_columns() {
    let view = contract_with_assembled(0);
    for page in [false, true] {
        let text = text_in(&view, page, 120, 40);
        for part in [
            "Rattlesnake (may be assembled: repackage at the source) 10 10 5.00M 15.0 needed",
            "Beta Charge (may be assembled: repackage at the source) 100 50 1.00M 75.0 carried",
            "Small Hull Rig 20 0 0.00 0.0 rig, taken as fitted: lost when repackaged",
        ] {
            has(&text, part);
        }
        // The other items say nothing of it.
        assert_eq!(flat(&text).matches("assembled").count(), 2, "{text}");
    }
    let row = first_row(&mut contract_with_assembled(0)).clone();
    for width in [80, 120] {
        let text = all_details(&row, width);
        has(
            &text,
            "Rattlesnake (may be assembled: repackage at the source)",
        );
        has(
            &text,
            "Beta Charge (may be assembled: repackage at the source)",
        );
        has(&text, "rig, taken as fitted: lost when repackaged");
    }
}

#[test]
fn a_contracts_items_are_on_one_row_when_they_fit_exactly_and_under_their_names_when_not() {
    let row = with_contract();
    let lines = details::lines(&row, 200, NOW, 0.0);
    let head = lines
        .iter()
        .find(|(text, _)| text.starts_with("item ") && text.contains("carried"));
    let head = head.expect("the title of the items").0.clone();
    let fits = head.chars().count();
    // Exactly as wide as the table: every item is one row, and one column less puts each name on
    // rows of its own, with its figures below, indented under the title.
    let together = details::lines(&row, fits, NOW, 0.0);
    let alpha = together
        .iter()
        .find(|(text, _)| text.starts_with("Alpha Module"));
    assert!(alpha.is_some_and(|(text, _)| text.contains("needed")));
    let apart = details::lines(&row, fits - 1, NOW, 0.0);
    assert!(apart.iter().any(|(text, _)| text == "Alpha Module"));
    let title = apart
        .iter()
        .find(|(text, _)| text.trim_start().starts_with("units"));
    assert!(
        title.is_some_and(|(text, _)| text.starts_with("  units")),
        "{apart:?}"
    );
    // A name longer than the width goes on over rows indented by 4.
    let narrow = details::lines(&row, 24, NOW, 0.0);
    let at = narrow
        .iter()
        .position(|(text, _)| text.starts_with("Alpha Blueprint"));
    let next = &narrow[at.expect("the name") + 1].0;
    assert!(
        next.starts_with("    ") && !next.starts_with("     "),
        "{next:?}"
    );
    assert!(next.contains("copy)"), "{next:?}");
}

#[test]
fn a_contracts_items_have_the_same_colours_in_the_terminals_buffer_and_the_pages() {
    use ratatui::style::{Color, Modifier};
    let mut view = app(1);
    *first_row(&mut view) = with_contract();
    let expected = [
        ("Alpha Module", Color::Green),
        ("Beta Charge", Color::Cyan),
        ("Gamma Ore", Color::DarkGray),
        ("Abyssal Module", Color::DarkGray),
        ("Alpha Blueprint", Color::DarkGray),
    ];
    for page in [false, true] {
        let buffer = buffer_in(&view, page, 120, 70);
        for (name, color) in expected {
            let cells = cells_of(&buffer, name);
            assert!(cells.len() > name.len(), "{name} has its figures too");
            for cell in cells {
                assert_eq!(cell.fg, color, "{name}, page {page}: {cell:?}");
            }
        }
        // The contract's line is bold, as the market goods' title is.
        let head = cells_of(&buffer, "Contract 7654321");
        assert!(
            head.iter()
                .all(|cell| cell.modifier.contains(Modifier::BOLD))
        );
    }
}

#[test]
fn a_deal_of_contracts_alone_is_a_deal_with_its_items_found_by_their_names() {
    let mut row = with_contract();
    row.deal.lines.clear();
    row.items.clear();
    assert!(row.has_deal());
    assert!(row.matches("abyssal"));
    assert!(!row.matches("kestrel"));
    let text = all_details(&row, 120);
    has(&text, "Contract 7654321 for 150M");
    has(&text, "Alpha Module 10 10 5.00M 15.0 needed");
    has_not(&text, "buy up to");
    has_not(&text, "Last seen");
    // With nothing at all it is a favorite's figures.
    row.deal.lots.clear();
    row.lot_items.clear();
    assert!(!row.has_deal());
}

#[test]
fn a_contracts_text_from_esi_is_made_printable_in_the_details() {
    let mut row = with_contract();
    row.deal.lots[0].title = Some("A\u{1b}[2Jb\nc".to_string());
    let lines = details::lines(&row, 120, NOW, 0.0);
    for (text, _) in &lines {
        assert!(!text.chars().any(char::is_control), "{text:?}");
    }
    has(&all_details(&row, 120), "\"A\u{fffd}[2Jb\u{fffd}c\"");
}

fn lot_figures(profit: f64, items: &[(i32, bool, u64)]) -> crate::deals::change::LotFigures {
    use crate::deals::change::{LotFigures, LotItemFigures};
    LotFigures {
        profit,
        items: items
            .iter()
            .map(|&(type_id, blueprint_copy, carried)| LotItemFigures {
                type_id,
                blueprint_copy,
                carried,
                bids: Vec::new(),
            })
            .collect(),
    }
}

#[test]
fn a_rechecks_contract_changes_are_in_the_details_as_the_line_changes_are() {
    use crate::deals::change::LotChange;
    use std::collections::BTreeMap;
    let before = lot_figures(25e6, &[(11, false, 10), (12, false, 50)]);
    let after = lot_figures(20e6, &[(11, false, 8), (12, false, 50), (15, true, 1)]);
    // An item carried once is named, one not carried is not.
    let new = lot_figures(25e6, &[(11, false, 10), (13, false, 0), (15, true, 1)]);
    let mut view = row(0);
    view.checked = Some(Checked {
        lots: vec![
            LotChange {
                contract_id: 7,
                before: Some(before.clone()),
                after: Some(after),
            },
            LotChange {
                contract_id: 8,
                before: Some(before.clone()),
                after: None,
            },
            LotChange {
                contract_id: 9,
                before: None,
                after: Some(new),
            },
            LotChange {
                contract_id: 10,
                before: Some(before.clone()),
                after: Some(lot_figures(25e6, &[(11, false, 10), (12, false, 50)])),
            },
        ],
        lot_names: BTreeMap::from([
            (11, "Alpha Module".to_string()),
            (12, "Beta Charge".to_string()),
            (13, "Gamma Ore".to_string()),
            (15, "Alpha Blueprint".to_string()),
        ]),
        ..checked(State::Changed)
    });
    for width in [80, 120] {
        let text = all_details(&view, width);
        has(&text, "Re-checked 12s ago: it changed");
        has(
            &text,
            "Contract 7: profit 25.0M to 20.0M, Alpha Module units 10 to 8, Alpha Blueprint \
             (blueprint copy) units 0 to 1",
        );
        has(
            &text,
            "Contract 8: no longer in the deal, was profit 25.0M, carrying Alpha Module 10, \
             Beta Charge 50",
        );
        has(
            &text,
            "Contract 9: new, profit 25.0M, carrying Alpha Module 10, Alpha Blueprint \
             (blueprint copy) 1",
        );
        has_not(&text, "Gamma Ore");
        has(&text, "Contract 10: by less than is shown");
    }
    // A contract whose units are the same and whose bids moved says so.
    let mut moved = lot_figures(25e6, &[(11, false, 10), (12, false, 50)]);
    moved.items[1].bids = vec![crate::deals::fill::Sold {
        order_id: 4,
        units: 50,
        price: 3.0,
    }];
    view.checked.as_mut().unwrap().lots = vec![LotChange {
        contract_id: 7,
        before: Some(before),
        after: Some(moved),
    }];
    has(
        &all_details(&view, 120),
        "Contract 7: Beta Charge sells to other orders",
    );
    // Filtered out, what changed is said to be that without the filters, contracts too.
    let mut filtered = checked(State::Filtered);
    filtered.lots = view.checked.as_ref().unwrap().lots.clone();
    filtered.lot_names = view.checked.as_ref().unwrap().lot_names.clone();
    filtered.without = Some(Without {
        by: Filter::FLAGS,
        totals: [1e6, 2e6, 3.0],
        meets_minimums: true,
        flags: String::new(),
    });
    view.checked = Some(filtered);
    has(
        &all_details(&view, 120),
        "What changed in its items, only without your filters:",
    );
}

#[test]
fn the_progress_of_the_contract_item_requests_is_on_the_scan_screen() {
    let mut app = App::new(settings("60k"));
    app.started(Job::Scan, "Scanning 80 region books".to_string(), 4);
    for (width, height) in SIZES {
        has_not(&text(&app, width, height), "Contracts");
    }
    app.on_step(Step::Contracts {
        done: 12,
        total: 500,
    });
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        has(&shown, "Contracts 12 of 500 item lists asked for");
        has(&shown, "Now Asking for the items of contracts");
    }
    app.on_step(Step::Contracts {
        done: 1_200,
        total: 1_500,
    });
    has(
        &text(&app, 80, 24),
        "Contracts 1,200 of 1,500 item lists asked for",
    );
    // A scan after it starts with none.
    app.started(Job::Scan, "Scanning 2 region books".to_string(), 2);
    has_not(&text(&app, 80, 24), "Contracts");
}

#[test]
fn the_settings_line_says_with_contracts() {
    let mut app = app(1);
    has_not(&text(&app, 120, 40), "with contracts");
    let results = app.results.as_mut().unwrap();
    results.settings.set_flag(Field::Contracts, true);
    has(&text(&app, 120, 40), "route 0.5, with contracts");
}

/// The title of a contract in Chinese and in Japanese, longer than a row, with an accent that
/// takes no column of its own: nearly every character takes two columns.
const WIDE_TITLE: &str =
    "便宜的飞船出售 全部包含货舱和装备 ミサイルとドローンの大量セール 絶対にお買い得 ア\u{301}";

#[test]
fn a_contract_with_a_wide_title_fits_its_rows_and_keeps_its_issuer_and_expiry() {
    use unicode_width::UnicodeWidthStr;
    let mut row = with_contract();
    row.deal.lots[0].title = Some(WIDE_TITLE.to_string());
    assert!(WIDE_TITLE.width() > 80);
    for width in [80, 120] {
        // `all_details` checks every row by its display width.
        let text = all_details(&row, width);
        has(&text, "issuer 2112000001, expires in 2d");
        let head = text.lines().find(|row| row.contains("Contract")).unwrap();
        assert!(head.width() <= width, "{head}");
        // No character of the title is left out.
        let solid = |text: &str| text.split_whitespace().collect::<String>();
        assert!(solid(&text).contains(&solid(WIDE_TITLE)), "{text}");
    }
    // On the screen the details are drawn by display width as well.
    let mut app = app(1);
    app.results.as_mut().unwrap().rows[0] = row;
    for (width, height) in SIZES {
        let text = text(&app, width, height);
        has(&text, "issuer 2112000001");
        has(&text, "expires in 2d");
    }
}

#[test]
fn a_contract_only_deal_has_one_empty_row_before_its_first_contract() {
    let mut row = with_contract();
    row.deal.lines.clear();
    row.items.clear();
    let lines = details::lines(&row, 120, NOW, 0.0);
    let at = lines
        .iter()
        .position(|(text, _)| text.starts_with("Contract 7654321"))
        .unwrap();
    assert!(lines[at - 1].0.is_empty(), "{lines:?}");
    assert!(!lines[at - 2].0.is_empty(), "{lines:?}");
}

#[test]
fn the_figures_of_the_items_stay_in_their_columns_under_a_name_of_wide_characters() {
    use unicode_width::UnicodeWidthStr;
    let mut row = with_contract();
    row.lot_items[0][0] = "便宜的模块便宜的模块便宜的模块便宜的模块".to_string();
    let text = all_details(&row, 120);
    let table: Vec<&str> = text
        .lines()
        .skip_while(|row| !(row.starts_with("item") && row.contains("carried")))
        .take(6)
        .collect();
    assert!(
        table
            .iter()
            .any(|row| row.contains("便宜的模块便宜的模块便宜的模块便宜的模块")),
        "{text}"
    );
    let widths: Vec<usize> = table.iter().map(|row| row.width()).collect();
    // The name's 40 columns and the 50 of the figures and the last column, with no more room than that.
    assert_eq!(widths[0], 90);
    assert!(
        widths.windows(2).all(|pair| pair[0] == pair[1]),
        "{widths:?}\n{text}"
    );
}

/// The list with its first row a deal that buys a contract and the others not.
fn contract_list(selected: usize) -> App {
    let mut view = app(3);
    *first_row(&mut view) = with_contract();
    view.selected = selected;
    view
}

#[test]
fn the_list_marks_a_deal_that_buys_a_contract_with_c_at_80_and_120_columns() {
    let mut view = contract_list(1);
    // All four flags and the C fit the column, which has the width of its title.
    first_row(&mut view).deal.flags = Flags {
        price: true,
        single: true,
        new: true,
        structure: true,
    };
    for (width, height) in SIZES {
        let (rows, _) = screen(&view, width, height);
        let listed: Vec<&String> = rows.iter().filter(|row| row.contains("1.23k")).collect();
        assert_eq!(listed.len(), 3, "{rows:#?}");
        assert!(listed[0].trim_end().ends_with("P1NSC  1m"), "{}", listed[0]);
        // The flags are after the return, and the station names have C of their own.
        assert!(
            listed[1..]
                .iter()
                .all(|row| !row.rsplit('%').next().unwrap().contains('C'))
        );
        has(
            &rows.join("\n"),
            "jumps sec m3 cost profit /jump ROI flags age",
        );
    }
}

#[test]
fn the_row_of_a_deal_with_a_contract_is_magenta_in_the_terminal_and_in_the_page() {
    use ratatui::style::Color;
    let view = contract_list(1);
    for page in [false, true] {
        let buffer = buffer_in(&view, page, 120, 40);
        let marked = cells_of(&buffer, "   From0 ");
        assert!(marked.len() > 30, "{}", marked.len());
        assert!(marked.iter().all(|cell| cell.fg == Color::Magenta));
        for other in ["   From1 ", "   From2 "] {
            let cells = cells_of(&buffer, other);
            assert!(
                cells.iter().all(|cell| cell.fg != Color::Magenta),
                "{other}"
            );
        }
    }
}

#[test]
fn a_selected_deal_with_a_contract_is_reversed_and_purple_and_the_others_are_not() {
    use ratatui::style::{Color, Modifier};
    let view = contract_list(0);
    for page in [false, true] {
        let buffer = buffer_in(&view, page, 120, 40);
        let marked = cells_of(&buffer, "   From0 ");
        assert!(marked.iter().all(|cell| {
            cell.fg == Color::Magenta && cell.modifier.contains(Modifier::REVERSED)
        }));
        let second = cells_of(&buffer, "   From1 ");
        assert!(
            second
                .iter()
                .all(|cell| !cell.modifier.contains(Modifier::REVERSED))
        );
    }
}

#[test]
fn a_row_with_a_contract_keeps_the_colour_and_the_strike_of_a_lost_one_and_a_gone_favorite() {
    use ratatui::style::{Color, Modifier};
    for (state, mark, colour) in [
        (State::Gone, "x", Color::DarkGray),
        (State::Filtered, "f", Color::Yellow),
        (State::BelowMinimum, "-", Color::Red),
    ] {
        let mut view = contract_list(1);
        first_row(&mut view).checked = Some(checked(state));
        let cells = cells_of(
            &buffer_in(&view, false, 120, 40),
            &format!("{mark}  From0 "),
        );
        assert!(cells.iter().all(|cell| cell.fg == colour), "{state:?}");
        let crossed = state != State::BelowMinimum;
        assert!(
            cells
                .iter()
                .all(|cell| cell.modifier.contains(Modifier::CROSSED_OUT) == crossed),
            "{state:?}"
        );
    }
    // A re-check that found it the same leaves it purple.
    let mut view = contract_list(1);
    first_row(&mut view).checked = Some(checked(State::Same));
    let cells = cells_of(&buffer_in(&view, false, 120, 40), "=  From0 ");
    assert!(cells.iter().all(|cell| cell.fg == Color::Magenta));
    // A favorite that is gone is red and crossed out, as without a contract.
    let mut view = favorites_of(&[0, 1]);
    let lots = with_contract().deal.lots;
    view.answers.get_mut(&row(1).pair()).unwrap().row.deal.lots = lots;
    view.favorites.edit(1).gone = true;
    for page in [false, true] {
        let cells = cells_of(&buffer_in(&view, page, 120, 40), " + From1");
        assert!(cells.iter().all(|cell| {
            cell.fg == Color::Red && cell.modifier.contains(Modifier::CROSSED_OUT)
        }));
    }
}

#[test]
fn the_line_of_the_fetch_says_how_many_contracts_it_found_and_offers_a() {
    let mut app = app(1);
    app.background = Some("Contract items: 1,200 left, 40 asked for, 1 gone, 2 failed".to_string());
    for (width, height) in SIZES {
        let shown = text(&app, width, height);
        assert!(!shown.contains("found since the scan"), "{shown}");
    }
    app.found = 12;
    // The count and the key come first, so that even the narrowest terminal shows them.
    for (width, height) in SIZES {
        has(
            &text(&app, width, height),
            "Contract items: 12 found since the scan, a to add; 1,200 left",
        );
    }
    has(
        &text(&app, 120, 40),
        "Contract items: 12 found since the scan, a to add; 1,200 left, 40 asked for, 1 gone, 2 \
         failed",
    );
    // Without a report there is no line, and no count.
    app.background = None;
    has_not(&text(&app, 120, 40), "found since the scan");
}

#[test]
fn the_fetch_between_scans_shows_above_the_list_and_not_while_it_has_nothing_to_say() {
    let mut app = app(1);
    for (width, height) in SIZES {
        let text = text(&app, width, height);
        assert!(!text.contains("Contract items"), "{text}");
    }
    app.background = Some("Contract items: 1,200 left to fetch".to_string());
    for (width, height) in SIZES {
        has(
            &text(&app, width, height),
            "Contract items: 1,200 left to fetch",
        );
    }
}

// Forms that scroll where their fields and notes do not fit (ADR 0035, P15-2).

/// The row of `field`'s label inside a drawn form, if it is shown.
fn field_row(rows: &[String], field: Field) -> Option<usize> {
    let label = format!("{:<16}", crate::tui::form::label(field));
    rows.iter().position(|row| {
        let inside = row.trim_start_matches('│');
        inside.get(2..).is_some_and(|rest| rest.starts_with(&label))
            && matches!(inside.chars().next(), Some('>' | ' '))
    })
}

/// How many fields of `kind` are shown, and the numbers the two lines of hidden ones give.
fn shown_and_hidden(rows: &[String], kind: FormKind) -> (usize, usize, usize) {
    let shown = kind
        .fields()
        .iter()
        .filter(|&&field| field_row(rows, field).is_some())
        .count();
    let number = |arrow: &str| {
        rows.iter()
            .find_map(|row| row.find(arrow).map(|at| &row[at + arrow.len()..]))
            .map(|rest| rest.split_whitespace().next().unwrap().parse().unwrap())
            .unwrap_or(0)
    };
    (shown, number("↑ "), number("↓ "))
}

/// The filters form with a note and a mistake on the To field.
fn filters_with_note_and_mistake() -> App {
    let statics = world(&[(1, 0.9, 1)], &[]);
    let mut app = App::new(settings("60k"));
    let form = app.form.as_mut().unwrap();
    let typed = form_with(form, Field::To, "A Place That Is Not There At All");
    form.set_mistakes(Options::parse(&typed, &statics, true).unwrap_err());
    form.note = Some("The saved settings are not used".to_string());
    app
}

/// Checks a form drawn at 80x24: the focus in view and marked, and the shown fields and the
/// numbers in the two lines adding up to every field.
fn check_scrolled(rows: &[String], form: &Form) {
    let kind = form.kind;
    let at = field_row(rows, form.focus).unwrap_or_else(|| panic!("focus out of view {rows:#?}"));
    assert!(
        rows[at].trim_start_matches('│').starts_with('>'),
        "{rows:#?}"
    );
    let (shown, above, below) = shown_and_hidden(rows, kind);
    assert_eq!(shown + above + below, kind.fields().len(), "{rows:#?}");
    assert_eq!(above > 0, rows[1].contains("↑ "), "{rows:#?}");
    assert!(rows[21].starts_with('└'), "{rows:#?}");
}

#[test]
fn the_filters_form_scrolls_at_80_by_24_with_a_note_and_a_mistake() {
    let mut app = filters_with_note_and_mistake();
    let fields = FormKind::Filters.fields();
    let at = |rows: &[String], part: &str| rows.iter().position(|row| row.contains(part));
    for (name, focus) in [
        ("the first", fields[0]),
        ("a middle one", Field::ExtraCostPerJump),
        ("the last", *fields.last().unwrap()),
    ] {
        app.form.as_mut().unwrap().focus = focus;
        let (rows, _) = screen(&app, 80, 24);
        check_scrolled(&rows, app.form.as_ref().unwrap());
        // Pinned at the bottom: an empty row, the note, the mistake.
        assert_eq!(
            at(&rows, "The saved settings are not used"),
            Some(19),
            "{name}"
        );
        assert!(
            rows[20].starts_with(&format!("│{}: ", crate::tui::form::label(focus))),
            "{rows:#?}"
        );
        assert!(rows[18].trim_matches(['│', ' ']).is_empty(), "{rows:#?}");
        match name {
            "the first" => {
                assert_eq!(field_row(&rows, focus), Some(1), "{rows:#?}");
                assert_eq!(at(&rows, "↓ 4 more"), Some(17), "{rows:#?}");
                assert!(at(&rows, "↑").is_none());
            }
            "the last" => {
                assert_eq!(field_row(&rows, focus), Some(17), "{rows:#?}");
                assert_eq!(at(&rows, "↑ 4 more"), Some(1), "{rows:#?}");
                assert!(at(&rows, "↓").is_none());
            }
            _ => {
                assert_eq!(at(&rows, "↑ "), Some(1), "{rows:#?}");
                assert_eq!(at(&rows, "↓ "), Some(17), "{rows:#?}");
            }
        }
    }
}

#[test]
fn moving_the_focus_keeps_it_in_view_and_wraps_round_both_ways() {
    let mut app = filters_with_note_and_mistake();
    let count = FormKind::Filters.fields().len();
    let moves: [(&str, KeyCode); 4] = [
        ("Tab", KeyCode::Tab),
        ("Down", KeyCode::Down),
        ("Shift-Tab", KeyCode::BackTab),
        ("Up", KeyCode::Up),
    ];
    for (name, code) in moves {
        for step in 0..2 * count + 2 {
            let (rows, _) = screen(&app, 80, 24);
            check_scrolled(&rows, app.form.as_ref().unwrap());
            assert!(rows[19].contains("The saved settings"), "{name} {step}");
            app.on_key(key(code));
        }
    }
    // From the last to the first and back.
    app.form.as_mut().unwrap().focus = *FormKind::Filters.fields().last().unwrap();
    app.on_key(key(KeyCode::Tab));
    let (rows, _) = screen(&app, 80, 24);
    assert!(rows[1].contains("> From"), "{rows:#?}");
    assert!(!rows.join("\n").contains('↑'), "{rows:#?}");
    app.on_key(key(KeyCode::BackTab));
    let (rows, _) = screen(&app, 80, 24);
    assert!(rows[17].contains("> Contract count"), "{rows:#?}");
    assert!(rows[1].contains("↑ 4 more"), "{rows:#?}");
}

#[test]
fn the_bids_form_pins_its_notes_and_keeps_the_focus_in_view_at_80_by_24() {
    let mut app = app(3);
    app.on_key(letter('v'));
    // A note and a mistake with the explanatory text: all fit and nothing is hidden.
    let form = app.form.as_mut().unwrap();
    form.focus = Field::Depth;
    form.clear();
    form.type_char('x');
    let statics = world(&[(1, 0.9, 1)], &[]);
    let typed = form.settings(&Settings::default());
    form.set_mistakes(Options::parse(&typed, &statics, true).unwrap_err());
    form.note = Some("The saved settings are not used".to_string());
    let (rows, _) = screen(&app, 80, 24);
    let (shown, above, below) = shown_and_hidden(&rows, FormKind::Display);
    assert_eq!((shown, above, below), (7, 0, 0), "{rows:#?}");
    has(&rows.join("\n"), "The saved settings are not used");
    has(&rows.join("\n"), "Depth: ");
    has(&rows.join("\n"), "Nothing else here fetches anything.");
    // A long note leaves the fields three rows: the focused one with the lines for the hidden, the
    // notes cut from their end.
    app.form.as_mut().unwrap().note = Some("word ".repeat(150));
    for _ in 0..FormKind::Display.fields().len() + 1 {
        let (rows, _) = screen(&app, 80, 24);
        let form = app.form.as_ref().unwrap();
        let (shown, above, below) = shown_and_hidden(&rows, FormKind::Display);
        assert!((1..=2).contains(&shown), "{rows:#?}");
        assert_eq!(shown + above + below, 7);
        assert!(field_row(&rows, form.focus).is_some(), "{rows:#?}");
        assert!(rows[4].trim_matches(['│', ' ']).is_empty(), "{rows:#?}");
        assert!(rows[5].starts_with("│word word"), "{rows:#?}");
        assert!(rows[21].starts_with('└'), "{rows:#?}");
        app.on_key(key(KeyCode::Tab));
    }
}

#[test]
fn the_marks_of_a_loaded_preset_are_pinned_while_the_filters_scroll_at_80_by_24() {
    let fields = FormKind::Filters.fields();
    for focus in [fields[0], Field::MinProfit, *fields.last().unwrap()] {
        let mut view = with_two_fields_marked();
        view.form.as_mut().unwrap().focus = focus;
        let (rows, _) = screen(&view, 80, 24);
        check_scrolled(&rows, view.form.as_ref().unwrap());
        assert!(
            rows[18].contains("Not in the preset, kept as they were"),
            "{rows:#?}"
        );
        assert!(rows[19].contains("saves them into it."), "{rows:#?}");
        assert!(rows[20].starts_with(&format!("│{}: ", crate::tui::form::label(focus))));
    }
}

#[test]
fn nothing_scrolls_at_120_by_40_and_the_empty_row_and_hint_are_shown() {
    let mut view = with_two_fields_marked();
    view.form.as_mut().unwrap().note = Some("The saved settings are not used".to_string());
    let fields = FormKind::Filters.fields();
    for focus in [fields[0], Field::MinProfit, *fields.last().unwrap()] {
        view.form.as_mut().unwrap().focus = focus;
        let (rows, _) = screen(&view, 120, 40);
        let count = fields.len();
        assert_eq!(shown_and_hidden(&rows, FormKind::Filters), (count, 0, 0));
        assert!(!rows.join("\n").contains("more"), "{rows:#?}");
        assert!(
            rows[count + 1].trim_matches(['│', ' ']).is_empty(),
            "{rows:#?}"
        );
        assert!(rows[count + 2].contains("The saved settings"), "{rows:#?}");
        assert!(
            rows[count + 4].starts_with(&format!("│{}: ", crate::tui::form::label(focus))),
            "{rows:#?}"
        );
    }
    let mut bids = app(3);
    bids.on_key(letter('v'));
    let (rows, _) = screen(&bids, 120, 40);
    assert_eq!(shown_and_hidden(&rows, FormKind::Display), (7, 0, 0));
    assert!(!rows.join("\n").contains("more"), "{rows:#?}");
}

// The space menu (ADR 0036).

/// The view after these keys, one char each.
fn pressed_keys(mut view: App, keys: &str) -> App {
    keys.chars().for_each(|c| _ = view.on_key(letter(c)));
    view
}

fn said_of_menu(view: &App) -> Option<String> {
    match &view.overlay {
        Overlay::Menu(menu) => menu.said.clone(),
        _ => None,
    }
}

fn menu_path(view: &App) -> Option<String> {
    match &view.overlay {
        Overlay::Menu(menu) => Some(menu.path.iter().collect()),
        _ => None,
    }
}

#[test]
fn space_in_the_list_and_in_the_favorites_opens_the_popup_of_the_top_level() {
    for name in ["the list", "the favorites"] {
        for (width, height) in SIZES {
            let view = match name {
                "the list" => app(3),
                _ => favorites_of(&[0]),
            };
            let shown = pressed_keys(view, " ");
            assert_eq!(menu_path(&shown), Some(String::new()), "{name}");
            let text = text(&shown, width, height);
            for part in ["f filters", "v bids", "p presets", "Esc leaves the menu"] {
                has(&text, part);
            }
            has_not(&text, "Space opens the form");
        }
    }
}

#[test]
fn a_letter_shows_the_popup_of_its_group() {
    for (width, height) in SIZES {
        let filters = pressed_keys(app(3), " f");
        assert_eq!(menu_path(&filters).as_deref(), Some("f"));
        let shown = text(&filters, width, height);
        for part in [
            "Space opens the form, whole",
            "f from >",
            "t to >",
            "w way >",
            "h hold >",
            "c costs >",
            "p profit",
            "r ROI >",
            "s sources >",
            "Tab/Backspace up a level",
        ] {
            has(&shown, part);
        }
        has_not(&shown, "p profit >");
        let roi = pressed_keys(app(3), " fr");
        let shown = text(&roi, width, height);
        for part in ["d deal", "i item", "Space opens its fields together"] {
            has(&shown, part);
        }
        let bids = pressed_keys(app(3), " v");
        let shown = text(&bids, width, height);
        for part in ["b bids >", "m market >", "d depth"] {
            has(&shown, part);
        }
        let market = pressed_keys(app(3), " vm");
        let shown = text(&market, width, height);
        for part in ["v min volume", "s max spread", "i min imbalance"] {
            has(&shown, part);
        }
        has_not(&shown, "depth");
    }
}

#[test]
fn space_at_f_and_at_v_opens_the_form_as_f_and_v_do() {
    for (keys, plain) in [(" f ", "f"), (" v ", "v")] {
        let by_menu = pressed_keys(app(3), keys);
        let by_key = pressed_keys(app(3), plain);
        assert_eq!(by_menu.overlay, Overlay::None);
        assert_eq!(by_menu.form, by_key.form, "{keys:?}");
        assert!(by_menu.form.is_some());
    }
    let bids = pressed_keys(app(3), " v ");
    assert_eq!(bids.form.as_ref().unwrap().kind, FormKind::Display);
}

/// The form a view has open, without the menu it goes back to.
fn without_back(view: &App) -> Option<Form> {
    let mut form = view.form.clone()?;
    form.take_back();
    Some(form)
}

/// The kind and fields of the dialog a view has open, or `None` where none is.
fn dialog_of(view: &App) -> Option<(FormKind, Vec<Field>)> {
    let form = view.form.as_ref()?;
    form.is_part().then_some(())?;
    Some((form.kind, form.fields().to_vec()))
}

#[test]
fn a_field_leaf_opens_a_dialog_with_its_field_alone() {
    for (keys, kind, field) in [
        (" ffp", FormKind::Filters, Field::From),
        (" fws", FormKind::Filters, Field::RouteSecurity),
        (" fhv", FormKind::Filters, Field::Cargo),
        (" fcj", FormKind::Filters, Field::ExtraCostPerJump),
        (" fri", FormKind::Filters, Field::MinItemRoi),
        (" fca", FormKind::Filters, Field::Accounting),
        (" fss", FormKind::Filters, Field::Structures),
        (" fsm", FormKind::Filters, Field::Market),
        (" fsc", FormKind::Filters, Field::Contracts),
        (" fsa", FormKind::Filters, Field::Assets),
        (" fsn", FormKind::Filters, Field::ContractScanCount),
        (" vbs", FormKind::Display, Field::SkipBids),
        (" vbn", FormKind::Display, Field::IncludeNpcOrders),
        (" vd", FormKind::Display, Field::Depth),
    ] {
        let view = pressed_keys(app(3), keys);
        assert_eq!(dialog_of(&view), Some((kind, vec![field])), "{keys:?}");
        assert_eq!(view.form.as_ref().unwrap().focus, field, "{keys:?}");
        assert_eq!(view.overlay, Overlay::None, "{keys:?}");
    }
}

#[test]
fn every_field_leaf_is_titled_with_its_label_and_shows_its_note_at_both_sizes() {
    let mut leaves = Vec::new();
    for (path, level) in crate::tui::menu::levels(true) {
        for item in level.items(true) {
            if let Then::Do(Leaf::Field(_, field)) = item.then {
                let keys: String = path.iter().chain([&item.key]).collect();
                leaves.push((format!(" {keys}"), field));
            }
        }
    }
    assert_eq!(leaves.len(), 27);
    for (keys, field) in leaves {
        let view = pressed_keys(app(3), &keys);
        let form = view.form.as_ref().unwrap_or_else(|| panic!("{keys:?}"));
        assert_eq!(form.fields(), [field], "{keys:?}");
        assert_eq!(form.title().as_deref(), Some(label(field)), "{keys:?}");
        for (width, height) in SIZES {
            let shown = text(&view, width, height);
            has(&shown, &format!(" {} ", label(field)));
            has(&shown, &format!("{}: {}", label(field), hint(field)));
        }
    }
}

#[test]
fn the_dialog_shows_the_field_alone_with_its_value_over_the_list() {
    let mut settings = app(3);
    settings.settings.set(Field::RouteSecurity, Some("0.7"));
    let view = pressed_keys(settings, " fws");
    for (width, height) in SIZES {
        let (rows, _) = screen(&view, width, height);
        let shown = rows.join("\n");
        let field = rows.iter().find(|row| row.contains("> Route security"));
        assert!(field.is_some_and(|row| row.contains("0.7_")), "{shown}");
        for other in ["From security", "Min profit", "Cargo m3", "Accounting"] {
            has_not(&shown, other);
        }
        // The list stays under it, and the footer names the dialog's keys.
        has(&shown, "Deals by profit per jump");
        let footer = footer_keys(&view, false);
        assert_eq!(
            footer,
            "Tab back  Ctrl-U clears  Enter applies and searches  Esc discards"
        );
        assert!(width_of(&footer) <= 80, "{footer}");
        has(&shown, &flat(&footer));
        assert!(rows.iter().all(|row| width_of(row) <= usize::from(width)));
    }
    // Blank, its note says what blank means.
    let blank = text(&pressed_keys(app(3), " fws"), 80, 24);
    has(
        &blank,
        "Route security: lowest on the way, or any. Blank: 0.5",
    );
}

#[test]
fn a_group_followed_by_space_opens_its_fields_together_and_only_those() {
    for (keys, kind, fields) in [
        (
            " fw ",
            FormKind::Filters,
            vec![Field::RouteSecurity, Field::MaxJumps],
        ),
        (
            " fc ",
            FormKind::Filters,
            vec![Field::ExtraCost, Field::ExtraCostPerJump, Field::Accounting],
        ),
        (
            " fr ",
            FormKind::Filters,
            vec![Field::MinRoi, Field::MinItemRoi],
        ),
        (
            " fh ",
            FormKind::Filters,
            vec![Field::Cargo, Field::Budget, Field::Collateral],
        ),
        (
            " ff ",
            FormKind::Filters,
            vec![Field::From, Field::FromSecurity],
        ),
        (
            " vm ",
            FormKind::Display,
            vec![Field::MinVolume, Field::MaxSpread, Field::MinImbalance],
        ),
        (
            " vb ",
            FormKind::Display,
            vec![Field::SkipBids, Field::MinBids, Field::IncludeNpcOrders],
        ),
    ] {
        let view = pressed_keys(app(3), keys);
        assert_eq!(dialog_of(&view), Some((kind, fields.clone())), "{keys:?}");
        assert_eq!(view.form.as_ref().unwrap().focus, fields[0], "{keys:?}");
        for (width, height) in SIZES {
            let shown = text(&view, width, height);
            for field in &fields {
                has(&shown, label(*field));
            }
            for other in kind.fields().iter().filter(|it| !fields.contains(it)) {
                // A label is at the start of a row, after the mark, and "From" starts others.
                let row = format!("  {:<16}", label(*other));
                assert!(!shown.contains(&row), "{keys:?} shows {}", label(*other));
            }
        }
    }
    // Tab goes round the group only.
    let mut view = pressed_keys(app(3), " fc ");
    for field in [Field::ExtraCostPerJump, Field::Accounting, Field::ExtraCost] {
        view.on_key(key(KeyCode::Tab));
        assert_eq!(view.form.as_ref().unwrap().focus, field);
    }
    view.on_key(key(KeyCode::BackTab));
    assert_eq!(view.form.as_ref().unwrap().focus, Field::Accounting);
    assert_eq!(
        footer_keys(&view, false),
        "Tab next field  Ctrl-U clears  Enter applies and searches  Esc discards"
    );
}

#[test]
fn space_at_f_and_at_v_still_open_the_whole_form() {
    for (keys, kind) in [(" f ", FormKind::Filters), (" v ", FormKind::Display)] {
        let view = pressed_keys(app(3), keys);
        let form = view.form.as_ref().unwrap();
        assert!(!form.is_part(), "{keys:?}");
        assert_eq!(form.fields(), kind.fields(), "{keys:?}");
    }
}

#[test]
fn a_flag_dialog_toggles_with_space_as_its_form_does() {
    for (keys, field) in [
        (" fss", Field::Structures),
        (" fsc", Field::Contracts),
        (" vbn", Field::IncludeNpcOrders),
    ] {
        let mut view = pressed_keys(app(3), keys);
        assert_eq!(
            footer_keys(&view, false),
            "Tab back  Space toggles  Enter applies and searches  Esc discards"
        );
        has(&text(&view, 80, 24), "[ ] no");
        // Another key changes nothing; Space turns it on, and again off.
        view.on_key(letter('x'));
        assert!(!view.form.as_ref().unwrap().is_on(field), "{keys:?}");
        view.on_key(letter(' '));
        assert!(view.form.as_ref().unwrap().is_on(field), "{keys:?}");
        has(&text(&view, 80, 24), "[x] yes");
        view.on_key(letter(' '));
        assert!(!view.form.as_ref().unwrap().is_on(field), "{keys:?}");
    }
}

#[test]
fn the_market_dialog_starts_on_and_toggles_with_space() {
    let mut view = pressed_keys(app(3), " fsm");
    assert_eq!(
        footer_keys(&view, false),
        "Tab back  Space toggles  Enter applies and searches  Esc discards"
    );
    has(&text(&view, 80, 24), "[x] yes");
    view.on_key(letter('x'));
    assert!(view.form.as_ref().unwrap().is_on(Field::Market));
    view.on_key(letter(' '));
    assert!(!view.form.as_ref().unwrap().is_on(Field::Market));
    has(&text(&view, 80, 24), "[ ] no");
    view.on_key(letter(' '));
    assert!(view.form.as_ref().unwrap().is_on(Field::Market));
}

#[test]
fn esc_discards_a_dialog_and_ctrl_s_and_ctrl_o_do_nothing_in_it() {
    let mut view = app(3);
    let before = view.settings.clone();
    view.presets.put(Preset::new("one", []));
    let mut view = pressed_keys(view, " fhv");
    view.on_key(letter('9'));
    assert_eq!(view.form.as_ref().unwrap().text(Field::Cargo), "60k9");
    view.on_key(control('s'));
    view.on_key(control('o'));
    assert_eq!(view.overlay, Overlay::None);
    assert!(view.form.is_some());
    view.on_key(key(KeyCode::Esc));
    assert!(view.form.is_none());
    assert_eq!(view.settings, before);
    // The list is as it was: its keys work again, and a new dialog starts from the settings.
    has(&text(&view, 80, 24), "Deals by profit per jump");
    let view = pressed_keys(view, " fhv");
    let cargo = before.get(Field::Cargo).unwrap_or("");
    assert_eq!(view.form.as_ref().unwrap().text(Field::Cargo), cargo);
}

#[test]
fn the_page_has_the_same_dialogs() {
    let mut page = app(3);
    page.offers_presets = false;
    let view = pressed_keys(page, " fws");
    for (width, height) in SIZES {
        let shown = text_in(&view, true, width, height);
        has(&shown, "Route security");
        has(&shown, "Enter applies and searches");
    }
}

#[test]
fn p_o_and_p_s_act_as_ctrl_o_and_ctrl_s_in_the_filters_form() {
    let mut by_menu = app(3);
    by_menu.presets.put(Preset::new("one", []));
    let mut by_keys = app(3);
    by_keys.presets.put(Preset::new("one", []));
    let by_menu = pressed_keys(by_menu, " po");
    by_keys.on_key(letter('f'));
    by_keys.on_key(control('o'));
    assert_eq!(by_menu.overlay, Overlay::Presets(0));
    assert_eq!(by_menu.overlay, by_keys.overlay);
    assert_eq!(by_menu.form, by_keys.form);
    let stored = pressed_keys(app(3), " ps");
    assert_eq!(stored.overlay, Overlay::PresetName(String::new()));
    assert_eq!(stored.form.as_ref().unwrap().kind, FormKind::Filters);
    has(&text(&stored, 80, 24), "Save the filters as a preset");
    // With no preset saved, as Ctrl-O says so, with the form open.
    let none = pressed_keys(app(3), " po");
    assert!(none.form.is_some() && none.overlay == Overlay::None);
    let said = &none.status.as_ref().unwrap().0;
    assert!(said.contains("There are no presets"), "{said}");
}

#[test]
fn esc_leaves_the_menu_with_nothing_changed_at_any_level() {
    for keys in [" ", " f", " fs", " vm", " p"] {
        let mut view = pressed_keys(app(3), keys);
        assert!(menu_path(&view).is_some(), "{keys:?}");
        // A wrong key said something in the popup, which leaving takes away.
        view.on_key(letter('q'));
        view.on_key(key(KeyCode::Esc));
        let before = app(3);
        assert_eq!(view.overlay, Overlay::None, "{keys:?}");
        assert_eq!(format!("{view:?}"), format!("{before:?}"), "{keys:?}");
    }
    // The favorites stay shown.
    let mut favorites = pressed_keys(favorites_of(&[0]), " f");
    favorites.on_key(key(KeyCode::Esc));
    assert_eq!(favorites.listing, Listing::Favorites);
    assert!(favorites.form.is_none());
}

#[test]
fn a_key_that_is_not_in_the_level_is_said_and_the_popup_stays() {
    for (keys, wrong) in [(" ", 'q'), (" f", 'z'), (" fs", 'x'), (" p", 'f')] {
        let mut view = pressed_keys(app(3), keys);
        let level = menu_path(&view);
        let status = view.status.clone();
        view.on_key(letter(wrong));
        assert_eq!(menu_path(&view), level, "{keys:?}");
        assert_eq!(
            said_of_menu(&view),
            Some(format!("'{wrong}' is not in this menu"))
        );
        assert_eq!(view.status, status, "the footer's status is left");
        let shown = text(&view, 80, 24);
        has(&shown, "Esc leaves the menu");
        has(&shown, &format!("'{wrong}' is not in this menu"));
    }
    // Space at the top has no whole to open, and other keys are not letters.
    let mut view = pressed_keys(app(3), " ");
    view.on_key(letter(' '));
    assert_eq!(menu_path(&view), Some(String::new()));
    assert_eq!(
        said_of_menu(&view).as_deref(),
        Some("Space is not in this menu")
    );
    view.on_key(key(KeyCode::Enter));
    assert_eq!(
        said_of_menu(&view).as_deref(),
        Some("That key is not in this menu")
    );
    assert_eq!(menu_path(&view), Some(String::new()));
    view.on_key(control('f'));
    assert_eq!(menu_path(&view), Some(String::new()));
    // The menu does not time out: a letter after any wait still goes on.
    assert_eq!(menu_path(&pressed_keys(view, "f")), Some("f".to_string()));
}

#[test]
fn space_is_typed_in_the_text_fields_of_the_forms() {
    let mut opening = App::new(settings("60k"));
    for c in ['a', ' ', 'b'] {
        opening.on_key(letter(c));
    }
    assert_eq!(opening.form.as_ref().unwrap().text(Field::From), "a b");
    assert_eq!(opening.overlay, Overlay::None);
    let mut over = pressed_keys(app(3), "f");
    over.on_key(letter(' '));
    assert_eq!(over.overlay, Overlay::None);
    assert!(over.form.as_ref().unwrap().text(Field::From).ends_with(' '));
    let mut bids = pressed_keys(app(3), "v");
    bids.on_key(letter(' '));
    assert_eq!(bids.overlay, Overlay::None);
    assert!(bids.form.is_some());
}

#[test]
fn the_menu_from_the_favorites_opens_the_form_over_the_list_as_f_does() {
    let by_menu = pressed_keys(favorites_of(&[0]), " f ");
    let by_key = pressed_keys(favorites_of(&[0]), "f");
    assert_eq!(by_menu.listing, Listing::Deals);
    assert_eq!(by_menu.listing, by_key.listing);
    assert_eq!(by_menu.form, by_key.form);
    assert!(by_menu.form.is_some());
}

#[test]
fn a_dialog_from_the_favorites_is_drawn_over_the_favorites_and_esc_returns_to_them() {
    let mut view = pressed_keys(favorites_of(&[0, 1]), " vd");
    assert!(view.form.as_ref().is_some_and(Form::is_part));
    assert_eq!(view.listing, Listing::Favorites);
    let shown = text(&view, 80, 24);
    has(&shown, "Favorites, 1 of 2");
    has_not(&shown, "Deals by profit per jump");
    view.on_key(KeyEvent::from(KeyCode::Esc));
    assert!(view.form.is_none());
    assert_eq!(view.listing, Listing::Favorites);
    has(&text(&view, 80, 24), "Favorites, 1 of 2");
}

#[test]
fn tab_in_a_one_field_dialog_goes_back_to_its_menu_level_and_drops_the_value() {
    let mut view = pressed_keys(app(3), " fws");
    let before = view.settings.clone();
    view.on_key(letter('0'));
    view.on_key(key(KeyCode::Tab));
    assert!(view.form.is_none());
    assert_eq!(menu_path(&view), Some("fw".to_string()));
    let shown = text(&view, 80, 24);
    has(&shown, "s security");
    has(&shown, "j max jumps");
    assert_eq!(view.settings, before);
    // The value is gone: the form opened by `f` has the field as it was.
    view.on_key(key(KeyCode::Esc));
    let view = pressed_keys(view, "f");
    let cargo_before = before.get(Field::RouteSecurity).unwrap_or("");
    assert_eq!(
        view.form.as_ref().unwrap().text(Field::RouteSecurity),
        cargo_before
    );
}

#[test]
fn tab_in_a_dialog_found_by_the_search_goes_back_to_it_with_query_and_selection() {
    let mut view = pressed_keys(app(3), " /way jumps");
    view.on_key(key(KeyCode::Enter));
    assert!(view.form.as_ref().is_some_and(Form::can_go_back));
    view.on_key(key(KeyCode::Tab));
    assert!(view.form.is_none());
    let Overlay::Menu(menu) = &view.overlay else {
        panic!("no menu");
    };
    let search = menu.search.as_ref().unwrap();
    assert_eq!((search.query.as_str(), search.selected), ("way jumps", 0));
    has(&text(&view, 80, 24), "way jumps");
}

#[test]
fn esc_in_a_one_field_dialog_still_closes_and_tab_in_a_group_still_moves() {
    let mut view = pressed_keys(app(3), " fws");
    view.on_key(key(KeyCode::Esc));
    assert!(view.form.is_none());
    assert_eq!(view.overlay, Overlay::None);
    let mut group = pressed_keys(app(3), " fc ");
    group.on_key(key(KeyCode::Tab));
    assert_eq!(group.form.as_ref().unwrap().focus, Field::ExtraCostPerJump);
    assert_eq!(group.overlay, Overlay::None);
    assert!(!footer_keys(&group, false).contains("Tab back"));
    // A whole form keeps Tab as well.
    let mut whole = pressed_keys(app(3), "f");
    let first = whole.form.as_ref().unwrap().focus;
    whole.on_key(key(KeyCode::Tab));
    assert_ne!(whole.form.as_ref().unwrap().focus, first);
}

#[test]
fn tab_in_a_dialog_from_the_favorites_goes_back_over_the_favorites() {
    let mut view = pressed_keys(favorites_of(&[0, 1]), " vd");
    view.on_key(key(KeyCode::Tab));
    assert!(view.form.is_none());
    assert!(matches!(view.overlay, Overlay::Menu(_)));
    assert_eq!(view.listing, Listing::Favorites);
    has(&text(&view, 80, 24), "Favorites, 1 of 2");
}

#[test]
fn a_running_job_stands_in_the_way_of_the_form_as_it_does_for_f() {
    let mut busy = app(3);
    busy.job = Some(Job::Recheck);
    let by_menu = pressed_keys(busy, " f ");
    assert!(by_menu.form.is_none());
    assert_eq!(by_menu.overlay, Overlay::None);
    let (said, problem) = by_menu.status.unwrap();
    assert!(said.contains("A re-check is running") && problem, "{said}");
}

#[test]
fn the_page_has_no_p_in_the_popup_or_the_tree() {
    let mut page = app(3);
    page.offers_presets = false;
    let top = pressed_keys(page, " ");
    let shown = text(&top, 80, 24);
    has(&shown, "f filters");
    has(&shown, "v bids");
    has_not(&shown, "p presets");
    let mut wrong = top;
    wrong.on_key(letter('p'));
    assert_eq!(menu_path(&wrong), Some(String::new()));
    assert!(said_of_menu(&wrong).is_some());
    assert!(wrong.form.is_none());
}

#[test]
fn the_help_lists_the_tree_and_the_page_leaves_p_out() {
    let mut help = app(3);
    help.on_key(letter('?'));
    let shown = text_in(&help, false, 120, 140);
    for (keys, part) in [
        ("Space", "open menu >"),
        (
            "Space f",
            "filters: Space opens the form, whole. f from, t to, w way, h hold,",
        ),
        (
            "Space f f",
            "from: Space opens its fields together. p place, s security",
        ),
        (
            "Space f w",
            "way: Space opens its fields together. s security, j max jumps",
        ),
        (
            "Space f h",
            "hold: Space opens its fields together. v volume, b budget, c collateral",
        ),
        (
            "Space f c",
            "costs: Space opens its fields together. f fixed, j per jump, a accounting",
        ),
        (
            "Space f r",
            "ROI: Space opens its fields together. d deal, i item",
        ),
        (
            "Space v",
            "bids dialog: Space opens the form, whole. b bids, m market, d depth",
        ),
        (
            "Space v b",
            "bids: Space opens its fields together. s skip, m min bids, n NPC buy orders",
        ),
        (
            "Space v m",
            "market: Space opens its fields together. v min volume, s max spread,",
        ),
        ("Space p", "presets: o open, s store"),
        ("Space /", "search: type to list the actions"),
    ] {
        has(&shown, &format!("{keys} {part}"));
    }
    // Nothing of the earlier tree is left.
    for old in [
        "Space f x ",
        "Space f m ",
        "Space f o ",
        "Space f a ",
        "Space f p ",
    ] {
        has_not(&shown, old);
    }
    help.offers_presets = false;
    let page = text_in(&help, true, 120, 140);
    has(&page, "Space f filters");
    has_not(&page, "Space p presets");
}

#[test]
fn the_footers_of_the_list_and_the_favorites_name_the_menu_within_80_columns() {
    for (name, view) in [("the list", app(3)), ("the favorites", favorites_of(&[0]))] {
        let line = footer_keys(&view, false);
        assert!(line.contains("spc menu"), "{name}: {line}");
        assert!(line.len() <= 80, "{name}: {line}");
        let drawn = footer_of(&text_in(&view, false, 80, 24));
        assert!(drawn.contains(&line), "{name}: {drawn}");
        assert!(
            footer_keys(&view, true).contains("spc menu"),
            "{name}, page"
        );
        // The lines have no quit, which the help names as `q`.
        assert!(!line.contains("quit"), "{name}: {line}");
    }
    let mut help = app(3);
    help.on_key(letter('?'));
    has(&text_in(&help, false, 120, 140), "q, Ctrl-C quit");
    let open = pressed_keys(app(3), " ");
    let line = footer_keys(&open, false);
    assert_eq!(
        line, "a letter goes on  / searches  Tab/Backspace close  Esc leaves",
        "the top has no whole to open"
    );
    let group = pressed_keys(app(3), " f");
    let line = footer_keys(&group, false);
    assert_eq!(
        line,
        "a letter goes on  Space opens this level  Tab/Backspace up a level  Esc leaves"
    );
}

// The menu's way back and its search (ADR 0036, P18-3).

fn query_of(view: &App) -> Option<String> {
    match &view.overlay {
        Overlay::Menu(menu) => menu.search.as_ref().map(|search| search.query.clone()),
        _ => None,
    }
}

fn selected_of(view: &App) -> Option<usize> {
    match &view.overlay {
        Overlay::Menu(menu) => menu.search.as_ref().map(|search| search.selected),
        _ => None,
    }
}

#[test]
fn tab_and_backspace_go_up_one_level_and_at_the_top_close_the_menu() {
    for back in [KeyCode::Tab, KeyCode::Backspace] {
        let mut view = pressed_keys(app(3), " fr");
        assert_eq!(menu_path(&view).as_deref(), Some("fr"));
        view.on_key(key(back));
        assert_eq!(menu_path(&view).as_deref(), Some("f"), "{back:?}");
        has(&text(&view, 80, 24), "r ROI >");
        view.on_key(key(back));
        assert_eq!(menu_path(&view), Some(String::new()), "{back:?}");
        has(&text(&view, 80, 24), "v bids >");
        view.on_key(key(back));
        assert_eq!(view.overlay, Overlay::None, "{back:?}");
        assert_eq!(format!("{view:?}"), format!("{:?}", app(3)), "{back:?}");
    }
    // A wrong key's message goes with the level it was said at.
    let mut view = pressed_keys(app(3), " fq");
    assert!(said_of_menu(&view).is_some());
    view.on_key(key(KeyCode::Tab));
    assert_eq!(said_of_menu(&view), None);
    // Tab in a dialog still moves to the next field.
    let mut dialog = pressed_keys(app(3), " fc ");
    dialog.on_key(key(KeyCode::Tab));
    assert_eq!(dialog.form.as_ref().unwrap().focus, Field::ExtraCostPerJump);
}

#[test]
fn the_popups_footer_names_tab_and_backspace_and_fits_80_columns() {
    for keys in [" ", " f", " fr", " vm"] {
        let view = pressed_keys(app(3), keys);
        let line = footer_keys(&view, false);
        assert!(line.contains("Tab/Backspace"), "{keys:?}: {line}");
        assert!(line.len() <= 80, "{keys:?}: {line}");
        assert!(footer_of(&text(&view, 80, 24)).contains(&line), "{keys:?}");
    }
}

fn searching(keys: &str) -> App {
    pressed_keys(app(3), &format!(" /{keys}"))
}

#[test]
fn slash_at_the_top_opens_the_search_with_every_action_and_not_below() {
    for (width, height) in SIZES {
        let view = searching("");
        assert_eq!(query_of(&view).as_deref(), Some(""));
        let shown = text(&view, width, height);
        has(&shown, "/ _");
        has(&shown, "spc f filters > f from > p place");
        has(&shown, "Up, Down select");
        has(&shown, "Tab back");
        let first = text(&pressed_keys(app(3), " "), width, height);
        has(&first, "/ search");
    }
    // Below the top, `/` is a key the level does not have.
    let view = pressed_keys(app(3), " f/");
    assert_eq!(query_of(&view), None);
    assert_eq!(
        said_of_menu(&view).as_deref(),
        Some("'/' is not in this menu")
    );
}

#[test]
fn the_query_narrows_the_entries_at_each_key() {
    for (width, height) in SIZES {
        let item = text(&searching("ro item"), width, height);
        has(&item, "/ ro item_");
        has(&item, "spc f filters > r ROI > i item");
        has_not(&item, "d deal");
        let way = searching("way");
        let shown = text(&way, width, height);
        has(&shown, "spc f filters > w way > s security");
        has(&shown, "spc f filters > w way > j max jumps");
        has_not(&shown, "r ROI >");
        let jumps = pressed_keys(way, " jumps");
        let shown = text(&jumps, width, height);
        has(&shown, "spc f filters > w way > j max jumps");
        has_not(&shown, "w way > s security");
        let none = text(&searching("zzz"), width, height);
        has(&none, "Nothing matches 'zzz'");
        has_not(&none, "spc f");
    }
}

#[test]
fn letters_in_the_query_are_not_menu_keys_and_asterisk_is_plain() {
    // `f` and `v` would go down a level in the menu, and Space would say it is not in it.
    let view = searching("fv q");
    assert_eq!(query_of(&view).as_deref(), Some("fv q"));
    assert!(view.form.is_none());
    has(
        &text(&searching("RO ITEM"), 80, 24),
        "spc f filters > r ROI > i item",
    );
    has(&text(&searching("w*y"), 80, 24), "Nothing matches 'w*y'");
}

#[test]
fn up_and_down_select_and_enter_opens_the_entry_as_its_letters_do() {
    let mut view = searching("way");
    assert_eq!(selected_of(&view), Some(0));
    has(&text(&view, 80, 24), "> spc f filters > w way > s security");
    view.on_key(key(KeyCode::Down));
    assert_eq!(selected_of(&view), Some(1));
    has(
        &text(&view, 80, 24),
        "> spc f filters > w way > j max jumps",
    );
    view.on_key(key(KeyCode::Down));
    assert_eq!(selected_of(&view), Some(1), "the last stays");
    view.on_key(key(KeyCode::Up));
    view.on_key(key(KeyCode::Up));
    assert_eq!(selected_of(&view), Some(0), "the first stays");
    view.on_key(key(KeyCode::Down));
    view.on_key(key(KeyCode::Enter));
    let by_letters = pressed_keys(app(3), " fwj");
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(without_back(&view), without_back(&by_letters));
    assert_eq!(
        dialog_of(&view),
        Some((FormKind::Filters, vec![Field::MaxJumps]))
    );
    // Typing again selects the first entry of the new matches.
    let mut again = searching("way");
    again.on_key(key(KeyCode::Down));
    again.on_key(letter(' '));
    assert_eq!(selected_of(&again), Some(0));
}

#[test]
fn enter_opens_a_field_or_a_preset_action_as_its_letters_do() {
    for (query, keys) in [
        ("ro item", " fri"),
        ("depth", " vd"),
        ("npc", " vbn"),
        ("p profit", " fp"),
    ] {
        let mut by_search = searching(query);
        by_search.on_key(key(KeyCode::Enter));
        let by_letters = pressed_keys(app(3), keys);
        assert_eq!(
            without_back(&by_search),
            without_back(&by_letters),
            "{query}"
        );
        assert!(by_search.form.is_some(), "{query}");
    }
    let mut stored = app(3);
    stored.presets.put(Preset::new("one", []));
    let mut by_search = pressed_keys(stored, " /presets > o");
    by_search.on_key(key(KeyCode::Enter));
    assert_eq!(by_search.overlay, Overlay::Presets(0));
    let mut store = searching("store");
    store.on_key(key(KeyCode::Enter));
    assert_eq!(store.overlay, Overlay::PresetName(String::new()));
}

#[test]
fn enter_with_no_match_does_nothing_and_the_search_stays() {
    let mut view = searching("zzz");
    view.on_key(key(KeyCode::Enter));
    assert_eq!(query_of(&view).as_deref(), Some("zzz"));
    assert!(view.form.is_none());
}

#[test]
fn backspace_edits_the_query_and_on_an_empty_one_goes_back_to_the_top_level() {
    let mut view = searching("zzz");
    for left in ["zz", "z", ""] {
        view.on_key(key(KeyCode::Backspace));
        assert_eq!(query_of(&view).as_deref(), Some(left));
    }
    assert_eq!(selected_of(&view), Some(0));
    view.on_key(key(KeyCode::Backspace));
    assert_eq!(query_of(&view), None);
    assert_eq!(menu_path(&view), Some(String::new()));
    let shown = text(&view, 80, 24);
    has(&shown, "f filters >");
    has(&shown, "/ search");
    // Tab goes back at once, whatever is typed, and again closes.
    let mut view = searching("way");
    view.on_key(key(KeyCode::Tab));
    assert_eq!(query_of(&view), None);
    assert_eq!(menu_path(&view), Some(String::new()));
    view.on_key(key(KeyCode::Tab));
    assert_eq!(view.overlay, Overlay::None);
}

#[test]
fn esc_leaves_the_search_with_nothing_changed() {
    let mut view = searching("way");
    view.on_key(key(KeyCode::Esc));
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(format!("{view:?}"), format!("{:?}", app(3)));
}

#[test]
fn the_search_has_its_own_footer_and_it_fits_80_columns() {
    let view = searching("way");
    let line = footer_keys(&view, false);
    assert_eq!(
        line,
        "type narrows  Up, Down select  Enter opens  Tab back  Esc leaves"
    );
    assert!(footer_of(&text_in(&view, false, 80, 24)).contains(&line));
}

#[test]
fn a_long_list_scrolls_to_keep_the_selected_entry_in_view() {
    // 29 actions and the query line do not fit in 22 rows at 80x24.
    let mut view = searching("");
    has(&text(&view, 80, 24), "> spc f filters > f from > p place");
    for _ in 0..28 {
        view.on_key(key(KeyCode::Down));
    }
    assert_eq!(selected_of(&view), Some(28));
    let (rows, _) = screen(&view, 80, 24);
    let shown = rows.join("\n");
    has(&shown, "> spc p presets > s store");
    has(&shown, "29 of 29");
    has(&shown, "/ _");
    assert!(rows.iter().all(|row| width_of(row) <= 80));
    has_not(&shown, "spc f filters > f from > p place");
    // With the terminal tall enough, nothing scrolls.
    let tall = text(&searching(""), 120, 40);
    has(&tall, "spc f filters > f from > p place");
    has(&tall, "spc p presets > s store");
}

#[test]
fn the_page_search_lists_no_preset() {
    let mut page = app(3);
    page.offers_presets = false;
    let view = pressed_keys(page, " /");
    let shown = text(&view, 80, 24);
    has(&shown, "spc f filters");
    has_not(&shown, "presets");
    let mut page = app(3);
    page.offers_presets = false;
    let none = text(&pressed_keys(page, " /preset"), 80, 24);
    has(&none, "Nothing matches 'preset'");
}

#[test]
fn the_search_opens_from_the_favorites_as_the_letters_do() {
    let mut view = pressed_keys(favorites_of(&[0]), " /ro item");
    view.on_key(key(KeyCode::Enter));
    assert_eq!(view.listing, Listing::Favorites);
    assert_eq!(
        dialog_of(&view),
        Some((FormKind::Filters, vec![Field::MinItemRoi]))
    );
}

#[test]
fn the_help_row_of_space_reads_open_menu() {
    let space = popups::KEYS.iter().find(|(keys, _)| *keys == "Space");
    assert_eq!(space.map(|(_, text)| *text), Some("open menu >"));
}

/// A list whose first row is a deal with the market goods and a character's assets.
fn assets_list(selected: usize) -> App {
    let mut view = app(3);
    *first_row(&mut view) = with_assets();
    view.selected = selected;
    view
}

#[test]
fn the_list_marks_a_deal_with_assets_with_a_after_every_other_letter_at_80_and_120_columns() {
    // Alone, after the flags' letters, and after C where the deal buys a contract too.
    let mut view = assets_list(1);
    first_row(&mut view).deal.flags = Flags {
        price: true,
        new: true,
        ..Flags::default()
    };
    for (width, height) in SIZES {
        let (rows, _) = screen(&view, width, height);
        let listed: Vec<&String> = rows.iter().filter(|row| row.contains("1.23k")).collect();
        assert_eq!(listed.len(), 3, "{rows:#?}");
        assert!(listed[0].trim_end().ends_with("PNA  1m"), "{}", listed[0]);
        // The other deals have no letter of it, and the station names have an A of their own.
        let letters = |row: &str| row.rsplit('%').next().unwrap().trim().to_string();
        assert_eq!(letters(listed[1]), "2m");
    }
    // Every letter at once: the four flags, C and A fit the column at 80 columns, whole.
    let mut view = assets_list(1);
    let row = first_row(&mut view);
    row.deal.lots = with_contract().deal.lots;
    row.lot_items = with_contract().lot_items;
    row.deal.flags = Flags {
        price: true,
        single: true,
        new: true,
        structure: true,
    };
    assert_eq!(row.deal.letters(), "P1NSCA");
    for (width, height) in SIZES {
        let (rows, _) = screen(&view, width, height);
        let head = rows.iter().find(|row| row.contains("flags")).unwrap();
        let listed = rows.iter().find(|row| row.contains("P1NSCA")).unwrap();
        // The title and the six letters end at the same column, and the age follows.
        let at = head.find("flags").unwrap();
        assert!(listed[..].contains("P1NSCA  1m"), "{listed}");
        assert!(listed.len() >= at, "{listed}");
        assert!(rows.iter().all(|row| width_of(row) <= usize::from(width)));
    }
}

#[test]
fn the_row_of_a_deal_with_assets_is_cyan_where_nothing_else_colours_it_and_a_contracts_purple_wins()
{
    use ratatui::style::{Color, Modifier};
    let view = assets_list(1);
    let buffer = buffer_in(&view, false, 120, 40);
    let marked = cells_of(&buffer, "   From0 ");
    assert!(marked.len() > 30, "{}", marked.len());
    assert!(marked.iter().all(|cell| cell.fg == Color::Cyan));
    for other in ["   From1 ", "   From2 "] {
        let cells = cells_of(&buffer, other);
        assert!(cells.iter().all(|cell| cell.fg != Color::Cyan), "{other}");
    }
    // Selected, it is reversed and cyan.
    let view = assets_list(0);
    let cells = cells_of(&buffer_in(&view, false, 120, 40), "   From0 ");
    assert!(
        cells
            .iter()
            .all(|cell| { cell.fg == Color::Cyan && cell.modifier.contains(Modifier::REVERSED) })
    );
    // A colour the row has for another reason wins over cyan, as it does over purple.
    for (state, mark, colour) in [
        (State::Gone, "x", Color::DarkGray),
        (State::Filtered, "f", Color::Yellow),
        (State::BelowMinimum, "-", Color::Red),
    ] {
        let mut view = assets_list(1);
        first_row(&mut view).checked = Some(checked(state));
        let text = format!("{mark}  From0 ");
        let cells = cells_of(&buffer_in(&view, false, 120, 40), &text);
        assert!(cells.iter().all(|cell| cell.fg == colour), "{state:?}");
    }
    // A re-check that found it the same leaves it cyan.
    let mut view = assets_list(1);
    first_row(&mut view).checked = Some(checked(State::Same));
    let cells = cells_of(&buffer_in(&view, false, 120, 40), "=  From0 ");
    assert!(cells.iter().all(|cell| cell.fg == Color::Cyan));
    // With a contract as well, purple wins.
    let mut view = assets_list(1);
    first_row(&mut view).deal.lots = with_contract().deal.lots;
    let cells = cells_of(&buffer_in(&view, false, 120, 40), "   From0 ");
    assert!(cells.iter().all(|cell| cell.fg == Color::Magenta));
}

#[test]
fn the_details_name_the_character_and_list_each_asset_with_its_units_cost_and_sale() {
    let row = with_assets();
    let shown = all_details(&row, 120);
    let at = shown.find("Assets of Pilot").expect(&shown);
    let block: Vec<&str> = shown[at..].lines().take(5).collect();
    // The first line of the block is the heading, wrapped at the width.
    // 650 at 12.50, 3 of 1,200 at 0, and 1 at 7.25; sold at 20 each: 13,000, 60, 20.
    assert_eq!(
        block,
        [
            "Assets of Pilot, held at the source and not bought. They count as costing 8.13k, the best bid there after tax, which is",
            "  not paid, and sell for 13.1k, profit 4.95k",
            "item                units cost at source sells for profit    m3 flags",
            "Gamma Rig             650          8.12k     13.0k  4.88k 325.0      ",
            "Delta Ore      3 of 1,200           0.00     60.00  60.00   1.5      ",
        ]
    );
}

#[test]
fn the_details_of_assets_fit_80_columns_and_flag_what_a_line_is_flagged_with() {
    let mut row = with_assets();
    row.deal.assets.as_mut().unwrap().lines[2].flags.price = true;
    let shown = all_details(&row, 80);
    for part in [
        "Assets of Pilot, held at the source and not bought.",
        "Gamma Rig",
        "3 of 1,200",
        "Epsilon Filter",
    ] {
        has(&shown, part);
    }
    let rows: Vec<&str> = shown.lines().collect();
    let flagged = rows
        .iter()
        .find(|row| row.trim_end().ends_with(" P"))
        .unwrap();
    assert!(flagged.contains("1  "), "{flagged}");
    // A deal without assets has none of it.
    has_not(&all_details(&row_without_assets(), 80), "Assets of");
}

fn row_without_assets() -> Row {
    row(0)
}

#[test]
fn a_recheck_says_what_changed_in_the_assets_whether_fewer_gone_or_new() {
    use crate::deals::change::{AssetChange, AssetFigures};
    let figures = |units: u64, held: u64, value: f64| AssetFigures {
        units,
        held,
        value,
        lowest_bid: 20.0,
        profit: 1_000.0,
    };
    let mut view = with_assets();
    let mut found = checked(State::Changed);
    found.assets = vec![
        (
            "Gamma Rig".to_string(),
            AssetChange {
                type_id: 21,
                before: Some(figures(650, 650, 12.5)),
                after: Some(AssetFigures {
                    profit: 300.0,
                    ..figures(100, 100, 12.5)
                }),
            },
        ),
        (
            "Delta Ore".to_string(),
            AssetChange {
                type_id: 22,
                before: Some(figures(3, 1_200, 0.0)),
                after: None,
            },
        ),
        (
            "Epsilon Filter".to_string(),
            AssetChange {
                type_id: 23,
                before: None,
                after: Some(figures(1, 1, 7.25)),
            },
        ),
        (
            "Zeta".to_string(),
            AssetChange {
                type_id: 24,
                before: Some(figures(2, 2, 1.0)),
                after: Some(figures(2, 2, 1.001)),
            },
        ),
    ];
    view.checked = Some(found);
    let shown = all_details(&view, 200);
    for line in [
        "Asset Gamma Rig: units 650 to 100, held 650 to 100, profit 1.00k to 300",
        "Asset Delta Ore: no longer carried, was 3 of 1,200 units, cost at source 0.00, sell down to 20.00, profit 1.00k",
        "Asset Epsilon Filter: new, 1 unit, cost at source 7.25, sell down to 20.00, profit 1.00k",
        "Asset Zeta: by less than is shown",
    ] {
        assert!(
            shown.lines().any(|row| row.contains(line)),
            "{line}\n{shown}"
        );
    }
}

#[test]
fn assets_that_could_not_be_read_again_are_a_problem_line_of_the_details() {
    let mut view = with_assets();
    let mut found = checked(State::Partly);
    found.assets_problem = Some("The assets of Pilot could not be read again: refused".to_string());
    view.checked = Some(found);
    has(
        &all_details(&view, 120),
        "! The assets of Pilot could not be read again: refused",
    );
}

#[test]
fn the_scan_screen_says_how_many_characters_assets_were_read_and_which_failed() {
    use crate::engine::{AssetScan, CharacterRead};
    let read = |name: &str| (name.to_string(), Ok(CharacterRead::default()));
    let failed = |name: &str| (name.to_string(), Err("it was refused".to_string()));
    let mut view = App::new(settings("60k"));
    view.started(Job::Scan, "Scanning 80 region books".to_string(), 4);
    for (width, height) in SIZES {
        has_not(&text(&view, width, height), "Assets");
    }
    let mut scan = AssetScan {
        characters: vec![read("Alpha"), failed("Beta")],
        units: 650,
        places: 2,
        ..AssetScan::default()
    };
    view.on_step(Step::Assets(scan.clone()));
    for (width, height) in SIZES {
        let shown = text(&view, width, height);
        has(
            &shown,
            "Assets read for 1 of 2 characters, 650 units at 2 places at the sources",
        );
        has(&shown, "the assets of Beta were not read: it was refused");
        has_not(&shown, "Alpha");
    }
    // One character, one failed: 0 of 1.
    scan.characters = vec![failed("Beta")];
    scan.units = 0;
    scan.places = 0;
    view.on_step(Step::Assets(scan));
    has(
        &text(&view, 120, 40),
        "Assets read for 0 of 1 character, 0 units at 0 places at the sources",
    );
    // No character logged in: none were read, and why.
    let none = AssetScan {
        no_login: Some(crate::engine::NO_CHARACTER.to_string()),
        ..AssetScan::default()
    };
    view.on_step(Step::Assets(none));
    let shown = text(&view, 120, 40);
    has(&shown, "Assets none were read");
    has(
        &shown,
        "no character is logged in. eve_trader --login logs one in",
    );
    // A scan after it starts with none.
    view.started(Job::Scan, "Scanning 2 region books".to_string(), 2);
    has_not(&text(&view, 80, 24), "Assets");
}

#[test]
fn the_settings_line_says_with_assets() {
    let mut app = app(1);
    has_not(&text(&app, 120, 40), "with assets");
    let results = app.results.as_mut().unwrap();
    results.settings.set_flag(Field::Assets, true);
    has(&text(&app, 120, 40), "route 0.5, with assets");
    let results = app.results.as_mut().unwrap();
    results.settings.set_flag(Field::Contracts, true);
    has(
        &text(&app, 120, 40),
        "route 0.5, with contracts, with assets",
    );
}

#[test]
fn the_order_window_of_a_deal_with_assets_says_it_left_them_out() {
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0] = with_assets();
    view.on_key(letter('e'));
    assert_eq!(view.overlay, Overlay::Order(None));
    for (width, height) in SIZES {
        has(
            &text(&view, width, height),
            "3 assets are left out: multibuy cannot buy what a character holds. The details \
             list them",
        );
    }
}
