use super::*;
use crate::favorites::Figures;
use crate::presets::Value;
use crate::tui::keys::KeyEventState;
use crate::tui::row::{Answer, State};
use crate::tui::test_support::{
    NOW, app, checked, control, favorite, key, letter, results, row, settings, with_favorites,
};

fn press(app: &mut App, letters: &str) -> Vec<Action> {
    letters
        .chars()
        .map(|it| app.on_key(letter(it)))
        .filter(|action| *action != Action::None)
        .collect()
}

fn selected(app: &App) -> &str {
    &app.selected_row().unwrap().from_system
}

#[test]
fn the_view_starts_with_the_filters_and_the_settings_in_them() {
    let mut settings = Settings::default();
    settings.set(Field::From, Some("Jita"));
    let mut app = App::new(settings);
    let form = app.form.as_ref().unwrap();
    assert_eq!(form.kind, FormKind::Filters);
    assert_eq!(form.text(Field::From), "Jita");
    assert!(app.results.is_none() && app.job.is_none());
    assert_eq!(app.on_key(key(KeyCode::Enter)), Action::Apply);
    assert_eq!(press(&mut app, "q"), [], "a letter in a form");
    assert_eq!(app.form.as_ref().unwrap().text(Field::From), "Jitaq");
    assert_eq!(app.on_key(key(KeyCode::Esc)), Action::Quit);
}

#[test]
fn control_c_quits_everywhere() {
    let mut view = app(3);
    for overlay in [
        Overlay::None,
        Overlay::Help,
        Overlay::Warnings,
        Overlay::Find(String::new()),
        Overlay::Order(None),
    ] {
        view.overlay = overlay;
        assert_eq!(view.on_key(control('c')), Action::Quit);
    }
    view.overlay = Overlay::None;
    view.on_key(letter('M'));
    assert_eq!(view.listing, Listing::Favorites);
    assert_eq!(view.on_key(control('c')), Action::Quit);
    for job in [Job::Scan, Job::Extend, Job::Search, Job::Recheck] {
        let mut view = app(3);
        view.started(job, String::new(), 4);
        assert_eq!(view.on_key(control('c')), Action::Quit);
    }
    assert_eq!(
        App::new(Settings::default()).on_key(control('c')),
        Action::Quit
    );
}

#[test]
fn a_key_that_is_let_go_does_nothing() {
    let mut app = app(3);
    let mut released = letter('q');
    released.kind = KeyEventKind::Release;
    released.state = KeyEventState::NONE;
    assert_eq!(app.on_key(released), Action::None);
}

#[test]
fn a_form_is_moved_in_edited_and_closed() {
    let mut app = app(3);
    press(&mut app, "f");
    let focus = |app: &App| app.form.as_ref().unwrap().focus;
    assert_eq!(focus(&app), Field::From);
    app.on_key(key(KeyCode::Tab));
    app.on_key(key(KeyCode::Down));
    assert_eq!(focus(&app), Field::FromSecurity);
    app.on_key(key(KeyCode::BackTab));
    app.on_key(key(KeyCode::Up));
    assert_eq!(focus(&app), Field::From);
    press(&mut app, "Jitax");
    app.on_key(key(KeyCode::Backspace));
    assert_eq!(app.form.as_ref().unwrap().text(Field::From), "Jita");
    app.on_key(control('x'));
    assert_eq!(app.form.as_ref().unwrap().text(Field::From), "Jita");
    app.on_key(control('u'));
    assert_eq!(app.form.as_ref().unwrap().text(Field::From), "");
    assert_eq!(app.on_key(key(KeyCode::Esc)), Action::None);
    assert!(app.form.is_none(), "closed, with what was on screen behind");
    press(&mut app, "v");
    assert_eq!(app.form.as_ref().unwrap().kind, FormKind::Display);
    assert_eq!(app.on_key(key(KeyCode::Enter)), Action::Apply);
}

#[test]
fn the_list_is_moved_in_and_stops_at_its_ends() {
    let mut app = app(30);
    app.layout.table = 8;
    let mut at = |code| {
        app.on_key(key(code));
        app.selected
    };
    assert_eq!(at(KeyCode::Up), 0);
    assert_eq!(at(KeyCode::Down), 1);
    assert_eq!(at(KeyCode::Char('j')), 2);
    assert_eq!(at(KeyCode::Char('k')), 1);
    assert_eq!(at(KeyCode::PageDown), 9);
    assert_eq!(at(KeyCode::End), 29);
    assert_eq!(at(KeyCode::Down), 29);
    assert_eq!(at(KeyCode::PageUp), 21);
    assert_eq!(at(KeyCode::Home), 0);
    assert_eq!(at(KeyCode::PageUp), 0);
}

#[test]
fn tab_moves_between_the_panes_and_the_details_scroll() {
    let mut app = app(5);
    app.layout.details = (40, 10);
    press(&mut app, "j");
    app.on_key(key(KeyCode::Tab));
    assert_eq!(app.focus, Pane::Details);
    press(&mut app, "jj");
    assert_eq!((app.selected, app.detail_scroll), (1, 2));
    app.on_key(key(KeyCode::PageDown));
    assert_eq!(app.detail_scroll, 12);
    app.on_key(key(KeyCode::End));
    assert_eq!(app.detail_scroll, 30, "the last row is the last on screen");
    app.on_key(key(KeyCode::PageUp));
    assert_eq!(app.detail_scroll, 20);
    app.on_key(key(KeyCode::Tab));
    press(&mut app, "j");
    assert_eq!((app.selected, app.detail_scroll), (2, 0), "another deal");
    app.on_key(key(KeyCode::Tab));
    press(&mut app, "jj");
    app.set_layout(Layout {
        details: (11, 10),
        ..Layout::default()
    });
    assert_eq!(app.detail_scroll, 1, "not past what there is");
}

#[test]
fn sort_goes_through_every_key_and_searches() {
    let mut app = app(3);
    let mut sorts = Vec::new();
    for _ in 0..4 {
        assert_eq!(press(&mut app, "s"), [Action::Search]);
        sorts.push(app.settings.get(Field::Sort).unwrap().to_string());
    }
    assert_eq!(sorts, ["profit", "roi", "m3", "jump"]);
}

#[test]
fn turning_the_list_round_keeps_the_deal_and_searches_nothing() {
    let mut app = app(5);
    press(&mut app, "j");
    assert_eq!(selected(&app), "From1");
    assert_eq!(press(&mut app, "S"), []);
    assert_eq!((app.selected, selected(&app)), (3, "From1"));
    assert_eq!(app.selected_index(), Some(1));
    assert_eq!(app.row_at(0).unwrap().from_system, "From4");
    assert!(app.row_at(5).is_none());
    press(&mut app, "S");
    assert_eq!((app.selected, selected(&app)), (1, "From1"));
}

#[test]
fn flagged_items_are_hidden_and_let_in_again() {
    let mut app = app(3);
    assert_eq!(press(&mut app, "F"), [Action::Search]);
    assert!(app.settings.has(Field::HideFlagged));
    assert_eq!(press(&mut app, "F"), [Action::Search]);
    assert!(!app.settings.has(Field::HideFlagged));
}

#[test]
fn a_search_finds_stations_systems_and_items_and_goes_round() {
    let mut app = app(5);
    app.results.as_mut().unwrap().rows[3].items[1] = "Rare Thing".to_string();
    app.results.as_mut().unwrap().rows[1].to = "Jita IV - Rare Station".to_string();
    press(&mut app, "/rARE");
    assert_eq!(app.overlay, Overlay::Find("rARE".to_string()));
    assert_eq!(app.on_key(key(KeyCode::Enter)), Action::None);
    assert_eq!((app.selected, &app.overlay), (1, &Overlay::None));
    assert_eq!(
        app.status,
        Some(("Match 1 of 2 for 'rare'".to_string(), false))
    );
    press(&mut app, "n");
    assert_eq!(app.selected, 3);
    press(&mut app, "n");
    assert_eq!(app.selected, 1, "round to the first");
    press(&mut app, "N");
    assert_eq!(app.selected, 3, "and back to the last");
    press(&mut app, "N");
    assert_eq!(app.selected, 1);
    press(&mut app, "/from4");
    app.on_key(key(KeyCode::Enter));
    assert_eq!(selected(&app), "From4");
    app.on_key(key(KeyCode::Char('/')));
    press(&mut app, "q?x");
    app.on_key(key(KeyCode::Backspace));
    app.on_key(control('x'));
    assert_eq!(app.overlay, Overlay::Find("q?".to_string()), "only text");
    app.on_key(control('u'));
    assert_eq!(app.overlay, Overlay::Find(String::new()));
    app.on_key(key(KeyCode::Esc));
    assert_eq!((&app.overlay, app.find.as_str()), (&Overlay::None, "from4"));
}

#[test]
fn a_search_that_finds_nothing_says_so_and_stays() {
    let mut app = app(5);
    press(&mut app, "jjn");
    assert!(app.status.as_ref().unwrap().1, "nothing to look for yet");
    press(&mut app, "/nowhere");
    app.on_key(key(KeyCode::Enter));
    assert_eq!(app.selected, 2);
    let (text, problem) = app.status.clone().unwrap();
    assert!(text.contains("nowhere") && problem);
}

#[test]
fn a_search_follows_the_order_on_screen() {
    let mut app = app(5);
    press(&mut app, "S");
    press(&mut app, "/first item");
    app.on_key(key(KeyCode::Home));
    app.on_key(key(KeyCode::Enter));
    app.on_key(key(KeyCode::Home));
    assert_eq!(selected(&app), "From4");
    press(&mut app, "n");
    assert_eq!(selected(&app), "From3");
}

#[test]
fn a_match_is_looked_for_from_the_selected_deal_on() {
    let mut app = app(5);
    press(&mut app, "jj/item");
    app.on_key(key(KeyCode::Enter));
    assert_eq!(app.selected, 2);
    press(&mut app, "N");
    assert_eq!(app.selected, 1);
}

#[test]
fn popups_scroll_and_close_on_any_other_key() {
    let mut app = app(3);
    press(&mut app, "?");
    assert_eq!(app.overlay, Overlay::Help);
    app.layout.popup = (30, 10);
    press(&mut app, "jjk");
    assert_eq!(app.popup_scroll, 1);
    app.on_key(key(KeyCode::PageDown));
    app.on_key(key(KeyCode::PageDown));
    assert_eq!(app.popup_scroll, 20);
    app.on_key(key(KeyCode::PageUp));
    assert_eq!(app.popup_scroll, 10);
    assert_eq!(press(&mut app, "q"), [], "it closes, and the view does not");
    assert_eq!(app.overlay, Overlay::None);
    press(&mut app, "w");
    assert_eq!((&app.overlay, app.popup_scroll), (&Overlay::Warnings, 0));
}

#[test]
fn keys_ask_for_a_scan_a_recheck_and_the_end() {
    let mut view = app(3);
    assert_eq!(press(&mut view, "u"), [Action::Scan]);
    assert_eq!(press(&mut view, "r"), [Action::Recheck]);
    assert_eq!(press(&mut view, "b"), [Action::Both]);
    assert_eq!(press(&mut view, "q"), [Action::Quit]);
    let mut none = app(0);
    assert_eq!(press(&mut none, "r"), [], "nothing to re-check");
    assert_eq!(
        press(&mut none, "b"),
        [Action::Both],
        "the session restores, or does nothing with no deal"
    );
    assert_eq!(press(&mut none, "jknN"), []);
    assert_eq!(press(&mut none, "S"), []);
    assert_eq!(none.selected, 0);
}

#[test]
fn a_running_scan_can_only_be_stopped() {
    for job in [Job::Scan, Job::Extend] {
        let mut app = app(3);
        app.started(job, "Scanning".to_string(), 4);
        assert!(app.shows_progress());
        assert_eq!(press(&mut app, "surfFvb/?jS"), []);
        assert_eq!((app.selected, app.reversed), (0, false));
        assert_eq!(app.on_key(key(KeyCode::Esc)), Action::Cancel);
        assert_eq!(press(&mut app, "q"), [Action::Quit]);
    }
}

#[test]
fn a_running_recheck_lets_the_list_be_read_and_nothing_else_be_started() {
    let mut app = app(3);
    app.started(Job::Recheck, "Re-checking".to_string(), 4);
    assert!(!app.shows_progress());
    for busy in "surfFvb".chars() {
        assert_eq!(press(&mut app, &busy.to_string()), [], "{busy}");
        assert!(app.status.as_ref().unwrap().0.contains("Esc"), "{busy}");
        assert!(app.form.is_none());
    }
    assert_eq!(app.settings, results(3).settings, "s and F changed nothing");
    press(&mut app, "jS");
    assert_eq!(app.selected, 1);
    assert_eq!(app.on_key(key(KeyCode::Esc)), Action::Cancel);
    app.stopped("Stopped".to_string(), false);
    assert_eq!(app.status, Some(("Stopped".to_string(), false)));
    assert!(app.form.is_none() && app.job.is_none());
    assert_eq!(app.selected, 1, "what was on screen is");
}

#[test]
fn i_fetches_the_items_of_interest_and_nothing_else_starts_while_it_runs() {
    let mut app = app(3);
    assert_eq!(press(&mut app, "i"), [Action::Interest]);
    app.started(Job::Interest, "Fetching 5 items of interest".to_string(), 9);
    assert!(!app.shows_progress());
    assert_eq!(app.rechecking, (0, 9));
    assert_eq!(
        app.status,
        Some(("Fetching 5 items of interest".to_string(), false))
    );
    for busy in "surfFvbi".chars() {
        assert_eq!(press(&mut app, &busy.to_string()), [], "{busy}");
        let said = &app.status.as_ref().unwrap().0;
        assert_eq!(
            said,
            "The items of interest are being fetched. Esc stops it"
        );
        assert!(app.form.is_none());
    }
    assert_eq!(app.settings, results(3).settings, "s and F changed nothing");
    press(&mut app, "j");
    assert_eq!(app.selected, 1, "the list can be read");
    assert_eq!(app.on_key(key(KeyCode::Esc)), Action::Cancel);
    // Nothing else is started by i while another job runs.
    app.stopped("Stopped".to_string(), false);
    app.started(Job::Recheck, "Re-checking".to_string(), 4);
    assert_eq!(press(&mut app, "i"), []);
    app.job = None;
    app.started(Job::Search, "Searching".to_string(), 0);
    assert_eq!(press(&mut app, "i"), []);
}

#[test]
fn i_needs_a_list() {
    let mut app = App::new(settings("60k"));
    app.form = None;
    assert_eq!(press(&mut app, "i"), []);
}

#[test]
fn a_running_search_can_be_replaced_by_another_only() {
    let mut app = app(3);
    press(&mut app, "s");
    app.started(Job::Search, "Searching".to_string(), 4);
    assert_eq!(press(&mut app, "urfv"), []);
    assert_eq!(press(&mut app, "sF"), [Action::Search, Action::Search]);
    assert_eq!(app.settings.get(Field::Sort), Some("roi"), "two on");
}

#[test]
fn new_results_replace_the_old_and_start_at_the_top() {
    let mut app = app(9);
    press(&mut app, "jjj");
    app.detail_scroll = 4;
    app.started(Job::Search, String::new(), 4);
    let mut new = results(4);
    new.settings.set(Field::Sort, Some("roi"));
    app.finished(new.clone(), "in 0.07 s".to_string());
    assert_eq!(app.results.as_ref(), Some(&new));
    assert_eq!(app.settings, new.settings);
    assert_eq!((app.selected, app.detail_scroll, app.job), (0, 0, None));
    assert_eq!(app.status, Some(("in 0.07 s".to_string(), false)));
}

#[test]
fn a_recheck_changes_its_own_row_wherever_the_selection_is() {
    let mut app = app(5);
    app.started(Job::Recheck, String::new(), 4);
    press(&mut app, "jjj");
    let mut changed = row(1);
    changed.deal.profit = 1.0;
    app.rechecked(changed.clone(), "Re-checked".to_string(), true);
    let rows = &app.results.as_ref().unwrap().rows;
    assert_eq!(rows[1], changed);
    assert!((0..5).filter(|it| *it != 1).all(|it| rows[it] == row(it)));
    assert_eq!((app.selected, app.job), (3, None));
    assert_eq!(app.status, Some(("Re-checked".to_string(), true)));
}

#[test]
fn a_stopped_scan_goes_back_to_the_form_with_what_was_typed() {
    let mut app = app(3);
    press(&mut app, "f");
    press(&mut app, "Amarr");
    app.settings = app.form.as_ref().unwrap().settings(&app.settings);
    app.started(Job::Scan, "Scanning".to_string(), 4);
    assert!(app.form.is_none());
    app.stopped("Stopped".to_string(), false);
    assert_eq!(app.form.as_ref().unwrap().text(Field::From), "Amarr");
    assert_eq!(app.form.as_ref().unwrap().note, None);
    assert_eq!(
        app.settings,
        results(3).settings,
        "the list was not found with what was typed"
    );
    app.on_key(key(KeyCode::Esc));
    assert!(app.form.is_none() && app.results.is_some());
    // A scan without a form goes back to the list.
    app.started(Job::Scan, "Scanning".to_string(), 4);
    app.stopped("Nothing could be fetched".to_string(), true);
    assert!(app.form.is_none());
    assert_eq!(
        app.status,
        Some(("Nothing could be fetched".to_string(), true))
    );
}

#[test]
fn a_first_scan_that_fails_says_why_on_the_form() {
    let mut app = App::new(Settings::default());
    app.started(Job::Scan, "Scanning".to_string(), 4);
    assert!(app.form.is_none());
    app.stopped("Nothing could be fetched".to_string(), true);
    let form = app.form.as_ref().unwrap();
    assert_eq!(form.note.as_deref(), Some("Nothing could be fetched"));
    assert_eq!(form.kind, FormKind::Filters);
}

#[test]
fn a_finished_scan_forgets_the_form_it_was_started_from() {
    let mut app = app(3);
    press(&mut app, "f");
    app.started(Job::Scan, String::new(), 4);
    app.finished(results(2), String::new());
    assert!(app.form.is_none());
    app.started(Job::Recheck, String::new(), 4);
    app.stopped("Stopped".to_string(), false);
    assert!(app.form.is_none());
}

#[test]
fn steps_of_a_scan_add_up() {
    let mut app = App::new(Settings::default());
    app.started(Job::Scan, "Scanning 4 region books".to_string(), 4);
    assert_eq!(app.scan.counting, (0, 4));
    app.on_step(Step::Scan(Progress::Counting { done: 2, total: 4 }));
    assert_eq!(app.scan.counting, (2, 4));
    let plan = Progress::Planned {
        pages: 9,
        tokens: 18,
        budget: None,
    };
    app.on_step(Step::Scan(plan.clone()));
    assert_eq!(
        (app.scan.plan.clone(), app.scan.pages),
        (Some(plan), (0, 9))
    );
    app.on_step(Step::Scan(Progress::Fetching { done: 3, total: 9 }));
    assert_eq!(app.scan.pages, (3, 9));
    let again = |region| Progress::Again {
        region,
        side: crate::esi::markets::Side::Sell,
        pages: 2,
    };
    app.on_step(Step::Scan(again(1)));
    app.on_step(Step::Scan(again(2)));
    assert_eq!(app.scan.again, [again(1), again(2)]);
    app.on_step(Step::Averages);
    assert_eq!(app.scan.step, Some(Step::Averages));
    // The next scan starts over.
    app.started(Job::Scan, "Again".to_string(), 4);
    assert_eq!(
        app.scan,
        Scan {
            title: "Again".to_string(),
            counting: (0, 4),
            ..Scan::default()
        }
    );
}

#[test]
fn the_log_keeps_the_newest_lines() {
    let mut app = app(1);
    for number in 0..150 {
        app.push_log(number.to_string());
    }
    assert_eq!(app.log.len(), LOG);
    assert_eq!(app.log.back().unwrap(), "149");
}

#[test]
fn a_key_clears_what_was_said() {
    let mut app = app(3);
    assert!(app.status.is_some());
    press(&mut app, "j");
    assert_eq!(app.status, None);
}

#[test]
fn an_order_opens_scrolls_sends_and_closes_like_another_popup() {
    let mut view = app(3);
    view.popup_scroll = 9;
    assert_eq!(press(&mut view, "e"), []);
    assert_eq!(
        (&view.overlay, view.popup_scroll),
        (&Overlay::Order(None), 0)
    );
    assert_eq!(view.status, None);
    view.layout.popup = (30, 10);
    press(&mut view, "jjk");
    assert_eq!(view.popup_scroll, 1);
    view.on_key(key(KeyCode::PageDown));
    view.on_key(key(KeyCode::PageDown));
    assert_eq!(view.popup_scroll, 20, "the last line is the last on screen");
    view.on_key(key(KeyCode::PageUp));
    assert_eq!((view.popup_scroll, view.selected), (10, 0));
    assert_eq!(press(&mut view, "cc"), [Action::Send, Action::Send]);
    view.said_of_order("Sent 2 lines".to_string(), false);
    let said = Overlay::Order(Some(("Sent 2 lines".to_string(), false)));
    press(&mut view, "jc");
    assert_eq!((&view.overlay, view.popup_scroll), (&said, 11));
    for closing in [
        key(KeyCode::Esc),
        letter('e'),
        letter('q'),
        letter('C'),
        key(KeyCode::Enter),
    ] {
        assert_eq!(view.on_key(closing), Action::None, "the view stays");
        assert_eq!(view.overlay, Overlay::None, "{closing:?}");
        press(&mut view, "e");
        assert_eq!(view.overlay, Overlay::Order(None), "nothing is sent yet");
    }
    press(&mut view, "q");
    let names = [Action::SendName(End::From), Action::SendName(End::To)];
    assert_eq!(press(&mut view, "cC"), names, "the list's own keys");
}

#[test]
fn a_key_that_is_let_go_sends_nothing() {
    let mut view = app(3);
    press(&mut view, "e");
    let mut released = letter('c');
    released.kind = KeyEventKind::Release;
    assert_eq!(view.on_key(released), Action::None);
}

#[test]
fn there_is_an_order_only_where_a_deal_is_on_screen() {
    let mut none = app(0);
    assert_eq!(press(&mut none, "e"), []);
    assert_eq!(none.overlay, Overlay::None);
    let said = "There is no deal to order".to_string();
    assert_eq!(none.status, Some((said, true)));
    // In a form and in the text to look for it is a letter.
    let mut form = app(3);
    press(&mut form, "fe");
    assert_eq!(form.form.as_ref().unwrap().text(Field::From), "e");
    assert_eq!(form.overlay, Overlay::None);
    let mut finding = app(3);
    press(&mut finding, "/e");
    assert_eq!(finding.overlay, Overlay::Find("e".to_string()));
    let mut first = App::new(Settings::default());
    first.form = None;
    assert_eq!(press(&mut first, "e"), []);
    assert_eq!((first.overlay, first.status), (Overlay::None, None));
    for job in [Job::Scan, Job::Extend] {
        let mut view = app(3);
        view.started(job, "Scanning".to_string(), 4);
        assert_eq!(press(&mut view, "ec"), []);
        assert_eq!((&view.overlay, view.job), (&Overlay::None, Some(job)));
    }
}

#[test]
fn an_order_is_open_while_a_search_or_a_recheck_runs_and_starts_nothing() {
    for job in [Job::Search, Job::Recheck] {
        let mut view = app(3);
        view.started(job, "Running".to_string(), 4);
        assert_eq!(press(&mut view, "e"), []);
        assert_eq!(view.overlay, Overlay::Order(None));
        assert_eq!(press(&mut view, "c"), [Action::Send]);
        assert_eq!(view.on_key(key(KeyCode::Esc)), Action::None, "it closes");
        assert_eq!((&view.overlay, view.job), (&Overlay::None, Some(job)));
    }
}

#[test]
fn a_deal_that_is_gone_or_filtered_says_why_it_has_no_order() {
    for (state, opens) in [
        (State::Same, true),
        (State::Changed, true),
        (State::BelowMinimum, true),
        (State::Failed, true),
        (State::Filtered, false),
        (State::Gone, false),
    ] {
        let mut view = app(3);
        view.results.as_mut().unwrap().rows[1].checked = Some(checked(state));
        press(&mut view, "je");
        match opens {
            true => assert_eq!(view.overlay, Overlay::Order(None), "{state:?}"),
            false => {
                assert_eq!(view.overlay, Overlay::None, "{state:?}");
                let (said, problem) = view.status.clone().unwrap();
                assert!(said.starts_with("Not exported: ") && problem, "{said}");
            }
        }
        view.overlay = Overlay::None;
        press(&mut view, "ke");
        assert_eq!(view.overlay, Overlay::Order(None), "another deal");
        view.results.as_mut().unwrap().rows[0].checked = Some(checked(state));
        view.results.as_mut().unwrap().rows[1].checked = None;
        press(&mut view, "qSe");
        assert_eq!(view.selected, 2, "the same deal in the list turned round");
        assert_eq!(view.overlay == Overlay::Order(None), opens, "{state:?}");
        view.overlay = Overlay::None;
        view.selected = 0;
        press(&mut view, "e");
        assert_eq!(view.overlay, Overlay::Order(None), "the last of the list");
    }
}

#[test]
fn an_order_window_closes_when_its_deal_is_replaced_and_no_other_popup_does() {
    let closed = |said: &str| format!("Order window closed. {said}");
    let finish = |view: &mut App| view.finished(results(4), "found".to_string());
    let recheck = |view: &mut App, index| {
        view.rechecked(row(index), "checked".to_string(), true);
    };
    let mut view = app(3);
    press(&mut view, "e");
    finish(&mut view);
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.status, Some((closed("found"), false)));
    press(&mut view, "Skke");
    assert_eq!((view.selected, view.selected_index()), (1, Some(2)));
    recheck(&mut view, 1);
    assert_eq!(view.overlay, Overlay::Order(None), "it is another's");
    assert_eq!(view.status, Some(("checked".to_string(), true)));
    recheck(&mut view, 2);
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.status, Some((closed("checked"), true)));
    for overlay in [Overlay::Help, Overlay::Warnings] {
        view.overlay = overlay.clone();
        recheck(&mut view, 2);
        assert_eq!(view.status, Some(("checked".to_string(), true)));
        finish(&mut view);
        assert_eq!(view.status, Some(("found".to_string(), false)));
        assert_eq!(view.overlay, overlay);
        view.selected = 2;
    }
}

#[test]
fn c_and_shift_c_ask_for_the_station_names_in_the_list_in_either_pane() {
    let (from, to) = (Action::SendName(End::From), Action::SendName(End::To));
    let mut view = app(3);
    assert_eq!(press(&mut view, "cC"), [from, to]);
    view.on_key(key(KeyCode::Tab));
    assert_eq!(view.focus, Pane::Details);
    assert_eq!(press(&mut view, "cC"), [from, to]);
    // As a terminal reports Shift-C.
    let shifted = KeyEvent::new(KeyCode::Char('C'), KeyModifiers::SHIFT);
    assert_eq!(view.on_key(shifted), to);
    for job in [Job::Search, Job::Recheck, Job::Interest] {
        let mut view = app(3);
        view.started(job, "Running".to_string(), 4);
        assert_eq!(press(&mut view, "cC"), [from, to], "{job:?}");
    }
    assert_eq!(press(&mut app(0), "cC"), [], "no deal");
}

#[test]
fn c_is_still_a_letter_ctrl_c_and_the_send_of_the_order_window() {
    let mut view = app(3);
    assert_eq!(view.on_key(control('c')), Action::Quit);
    press(&mut view, "e");
    assert_eq!(press(&mut view, "c"), [Action::Send]);
    assert_eq!(view.on_key(control('c')), Action::Quit);
    assert_eq!(press(&mut view, "C"), [], "it closes the window");
    assert_eq!(view.overlay, Overlay::None);
    for popup in ["?", "w"] {
        let mut view = app(3);
        press(&mut view, popup);
        assert_eq!(press(&mut view, "c"), [], "it closes {popup}");
        assert_eq!(view.overlay, Overlay::None);
    }
    let mut finding = app(3);
    assert_eq!(press(&mut finding, "/cC"), []);
    assert_eq!(finding.overlay, Overlay::Find("cC".to_string()));
    let mut form = app(3);
    assert_eq!(press(&mut form, "fcC"), []);
    assert_eq!(form.form.as_ref().unwrap().text(Field::From), "cC");
    for job in [Job::Scan, Job::Extend] {
        let mut view = app(3);
        view.started(job, "Scanning".to_string(), 4);
        assert_eq!(press(&mut view, "cC"), []);
        assert_eq!(view.on_key(control('c')), Action::Quit);
    }
}

#[test]
fn a_refused_clipboard_write_is_said_where_the_send_was_said() {
    let mut view = app(1);
    view.clipboard_refused("Not copied".to_string());
    assert_eq!(view.status, Some(("Not copied".to_string(), true)));
    view.status = None;
    press(&mut view, "e");
    view.clipboard_refused("Not copied".to_string());
    let said = Overlay::Order(Some(("Not copied".to_string(), true)));
    assert_eq!((&view.overlay, &view.status), (&said, &None));
}

#[test]
fn what_the_view_found_before_its_first_frame_is_in_the_opening_form_and_the_log() {
    let mut view = App::new(settings("60k"));
    view.opening_notes(vec![
        "The saved settings are not used: damaged".to_string(),
        "ESI responses are kept for this visit only: no Cache API".to_string(),
    ]);
    let note = view.form.as_ref().unwrap().note.clone().unwrap();
    assert_eq!(
        note,
        "The saved settings are not used: damaged. \
         ESI responses are kept for this visit only: no Cache API"
    );
    assert_eq!(view.log.len(), 2, "the log has each line");
    // A key typed in a field clears the note of the form; the log keeps the lines.
    press(&mut view, "a");
    assert_eq!(view.form.as_ref().unwrap().note, None);
    assert_eq!(view.log.len(), 2);
    // Nothing found, nothing said.
    let mut quiet = App::new(settings("60k"));
    quiet.opening_notes(Vec::new());
    assert_eq!(quiet.form.as_ref().unwrap().note, None);
    assert!(quiet.log.is_empty());
}

#[test]
fn b_asks_for_both_ways_from_either_pane_and_is_refused_while_a_job_runs() {
    let mut view = app(3);
    assert_eq!(press(&mut view, "b"), [Action::Both]);
    view.on_key(key(KeyCode::Tab));
    assert_eq!(view.focus, Pane::Details);
    assert_eq!(press(&mut view, "b"), [Action::Both]);
    let said = [
        (Job::Search, "A search is running"),
        (Job::Recheck, "A re-check is running. Esc stops it"),
        (
            Job::Interest,
            "The items of interest are being fetched. Esc stops it",
        ),
    ];
    for (job, why) in said {
        let mut view = app(3);
        view.started(job, "Running".to_string(), 4);
        assert_eq!(press(&mut view, "b"), [], "{job:?}");
        assert_eq!(view.status, Some((why.to_string(), true)), "{job:?}");
    }
}

/// The ranks of the deals the favorites are of, in order.
fn ranks(view: &App) -> Vec<usize> {
    let rank = |found: &Favorite| {
        let of = |rank: &usize| favorite(*rank).is_pair(found.from.location, found.to.location);
        (0..6).find(of).unwrap()
    };
    view.favorites.iter().map(rank).collect()
}

/// The ranks of the favorites and the position selected among them.
fn listed(view: &App) -> (Vec<usize>, usize) {
    assert_eq!(view.listing, Listing::Favorites);
    (ranks(view), view.selected)
}

/// The view of [`with_favorites`] with the favorites shown.
fn favorites_of(ranks: &[usize]) -> App {
    let mut view = with_favorites(ranks);
    assert_eq!(press(&mut view, "M"), []);
    view
}

#[test]
fn m_marks_the_selected_deals_pair_and_takes_the_mark_off() {
    let mut view = app(3);
    assert_eq!(press(&mut view, "m"), [Action::Mark]);
    assert!(view.mark(NOW));
    let kept = view.favorites.first().unwrap();
    let row = view.selected_row().unwrap();
    assert_eq!((kept.from, kept.to), (row.deal.from, row.deal.to));
    assert_eq!(kept.from_name, row.from);
    assert_eq!(kept.figures.profit, row.deal.profit);
    assert_eq!(kept.figures.seen, row.deal.as_of.unwrap());
    assert!(!kept.gone);
    // Its row in the favorites is the deal's, which the search on screen answers for.
    let answer = view.answers.get(&row.pair()).unwrap();
    assert_eq!((&answer.row, answer.covered), (row, true));
    let said = view.status.clone().unwrap();
    assert!(
        said.0.starts_with("Marked as a favorite: From0 VIII"),
        "{said:?}"
    );
    // Another deal is a second favorite, after the first.
    press(&mut view, "j");
    view.mark(NOW);
    assert_eq!(ranks(&view), [0, 1]);
    // The first again takes its mark off, and only its.
    press(&mut view, "k");
    assert_eq!(press(&mut view, "m"), [Action::Mark]);
    view.mark(NOW);
    assert_eq!(ranks(&view), [1]);
    assert_eq!(view.answers.len(), 1, "its row goes");
    assert!(
        view.status
            .unwrap()
            .0
            .starts_with("Took the mark off: From0")
    );
}

#[test]
fn a_deal_without_a_time_is_marked_with_the_time_it_is_given() {
    let mut view = app(1);
    view.results.as_mut().unwrap().rows[0].deal.as_of = None;
    view.mark(NOW + 5);
    assert_eq!(view.favorites.first().unwrap().figures.seen, NOW + 5);
}

#[test]
fn m_marks_while_a_job_runs_and_says_when_there_is_no_deal() {
    // It starts no search and moves no row, so a job does not stand in its way.
    for job in [Job::Search, Job::Recheck, Job::Interest, Job::Favorite] {
        let mut view = app(3);
        view.started(job, "Running".to_string(), 4);
        assert_eq!(press(&mut view, "m"), [Action::Mark], "{job:?}");
        view.mark(NOW);
        assert_eq!(view.favorites.len(), 1, "{job:?}");
        // The favorites are shown too, and the list again.
        press(&mut view, "M");
        assert_eq!(view.listing, Listing::Favorites, "{job:?}");
        press(&mut view, "M");
        assert_eq!(view.listing, Listing::Deals, "{job:?}");
    }
    // A scan shows its progress only, where no deal can be selected.
    let mut scanning = app(3);
    scanning.started(Job::Scan, "Scanning".to_string(), 4);
    assert_eq!(press(&mut scanning, "mM"), []);
    assert_eq!(scanning.listing, Listing::Deals);
    let mut empty = app(0);
    assert_eq!(press(&mut empty, "m"), []);
    assert_eq!(
        empty.status,
        Some(("There is no deal to mark".to_string(), true))
    );
    assert!(!empty.mark(NOW));
    // Before a first search, M is a letter of the opening form.
    let mut opening = App::new(settings("60k"));
    press(&mut opening, "M");
    assert_eq!(opening.listing, Listing::Deals);
}

#[test]
fn m_shows_the_favorites_in_their_order_and_goes_back_where_each_list_was() {
    let mut view = with_favorites(&[2, 0, 4]);
    press(&mut view, "jjj");
    assert_eq!(press(&mut view, "M"), []);
    assert_eq!(listed(&view), (vec![2, 0, 4], 0));
    assert_eq!(view.count(), 3);
    // One row each, in their order, with the deal found between its two stations.
    for (position, rank) in [2, 0, 4].into_iter().enumerate() {
        assert_eq!(view.row_at(position), Some(&row(rank)));
    }
    assert_eq!(view.row_at(3), None);
    assert_eq!(
        view.selected_index(),
        None,
        "not a place of the search's list"
    );
    assert!(
        view.selected_favorite()
            .unwrap()
            .is_pair(60_000_002, 60_001_002)
    );
    press(&mut view, "j");
    assert_eq!(selected(&view), "From0");
    assert_eq!(press(&mut view, "M"), []);
    assert_eq!(view.listing, Listing::Deals);
    assert_eq!((view.selected, selected(&view)), (3, "From3"));
    assert_eq!(view.selected_favorite(), None);
    press(&mut view, "M");
    assert_eq!(listed(&view), (vec![2, 0, 4], 1));
}

#[test]
fn a_favorite_with_no_row_yet_has_the_row_of_its_figures() {
    let mut view = app(3);
    // As read from the file, before a search answered for it.
    let mut kept = favorite(5);
    kept.to.location += 7;
    view.favorites.mark(kept.clone());
    press(&mut view, "M");
    let shown = view.selected_row().unwrap();
    assert!(!shown.has_deal());
    assert_eq!(shown.deal.profit, kept.figures.profit);
    assert_eq!(shown.deal.as_of, Some(kept.figures.seen));
    assert_eq!(
        (shown.from.as_str(), shown.to.as_str()),
        ("Source5", "Sink5")
    );
    assert!(shown.from_named && shown.to_named);
    assert!(!view.is_covered(&kept));
    // A name kept as the system and the ID is not a name, which c does not send.
    let mut unnamed = favorite(4);
    unnamed.from_name = format!("S4 (station {})", unnamed.from.location);
    view.favorites.mark(unnamed);
    press(&mut view, "MMj");
    let shown = view.selected_row().unwrap();
    assert!(!shown.from_named && shown.to_named);
}

#[test]
fn the_favorites_move_remove_and_reorder_and_ask_to_keep_each_change() {
    let mut view = favorites_of(&[2, 0, 4]);
    press(&mut view, "j");
    assert_eq!(listed(&view), (vec![2, 0, 4], 1));
    // The selection stays inside the list.
    press(&mut view, "jjjj");
    assert_eq!(view.selected, 2);
    press(&mut view, "kkkkk");
    assert_eq!(view.selected, 0);
    view.on_key(key(KeyCode::End));
    assert_eq!(view.selected, 2);
    view.on_key(key(KeyCode::Home));
    assert_eq!(view.selected, 0);
    // J moves a favorite down and the selection with it; K up.
    assert_eq!(press(&mut view, "J"), [Action::SaveFavorites]);
    assert_eq!(listed(&view), (vec![0, 2, 4], 1));
    assert_eq!(selected(&view), "From2", "its row moves with it");
    assert_eq!(press(&mut view, "J"), [Action::SaveFavorites]);
    assert_eq!(listed(&view), (vec![0, 4, 2], 2));
    assert_eq!(press(&mut view, "J"), [], "the last stays last");
    assert_eq!(listed(&view), (vec![0, 4, 2], 2));
    assert_eq!(press(&mut view, "K"), [Action::SaveFavorites]);
    assert_eq!(listed(&view), (vec![0, 2, 4], 1));
    press(&mut view, "K");
    assert_eq!(press(&mut view, "K"), [], "the first stays first");
    assert_eq!(listed(&view), (vec![2, 0, 4], 0));
    // d removes the selected one, and the selection stays on the list.
    press(&mut view, "j");
    assert_eq!(press(&mut view, "d"), [Action::SaveFavorites]);
    assert_eq!(listed(&view), (vec![2, 4], 1));
    let said = view.status.clone().unwrap().0;
    assert_eq!(said, "Removed from the favorites: Source0 to Sink0");
    // m takes the mark off: its row goes.
    assert_eq!(press(&mut view, "m"), [Action::SaveFavorites]);
    assert_eq!(listed(&view), (vec![2], 0));
    let said = view.status.clone().unwrap().0;
    assert_eq!(said, "Took the mark off: Source4 to Sink4");
    assert_eq!(press(&mut view, "d"), [Action::SaveFavorites]);
    assert_eq!(press(&mut view, "dJKm"), [], "nothing to remove or move");
    assert!(view.favorites.is_empty());
    assert!(view.answers.is_empty(), "the rows go with them");
    assert_eq!(view.listing, Listing::Favorites);
    assert_eq!(view.status.unwrap().0, "There is no favorite to remove");
}

#[test]
fn the_deal_keys_work_on_a_favorites_row_as_on_a_deals() {
    let (from, to) = (Action::SendName(End::From), Action::SendName(End::To));
    let mut view = favorites_of(&[3, 1]);
    press(&mut view, "j");
    assert_eq!(press(&mut view, "cC"), [from, to]);
    assert_eq!(press(&mut view, "r"), [Action::Recheck]);
    // Tab goes to its details and back.
    view.on_key(key(KeyCode::Tab));
    assert_eq!(view.focus, Pane::Details);
    assert_eq!(press(&mut view, "cC"), [from, to]);
    view.on_key(key(KeyCode::BackTab));
    assert_eq!(view.focus, Pane::Deals);
    // e opens the order of its deal.
    press(&mut view, "e");
    assert_eq!(view.overlay, Overlay::Order(None));
    assert_eq!(selected(&view), "From1");
    view.on_key(key(KeyCode::Esc));
    // / looks among the favorites, and n and N go round them.
    view.on_key(letter('/'));
    for it in "from".chars() {
        view.on_key(letter(it));
    }
    view.on_key(key(KeyCode::Enter));
    assert_eq!(view.status.clone().unwrap().0, "Match 2 of 2 for 'from'");
    press(&mut view, "n");
    assert_eq!((view.selected, selected(&view)), (0, "From3"));
    press(&mut view, "N");
    assert_eq!((view.selected, selected(&view)), (1, "From1"));
    assert_eq!(
        view.listing,
        Listing::Favorites,
        "all of it in the favorites"
    );
    // q, ? and w do as in the list.
    assert_eq!(press(&mut view, "q"), [Action::Quit]);
    press(&mut view, "?");
    assert_eq!(view.overlay, Overlay::Help);
    view.on_key(key(KeyCode::Esc));
    press(&mut view, "w");
    assert_eq!(view.overlay, Overlay::Warnings);
}

#[test]
fn a_favorite_that_is_gone_or_has_no_deal_has_no_order() {
    let mut view = favorites_of(&[1]);
    view.favorites.edit(0).gone = true;
    press(&mut view, "e");
    assert_eq!(view.overlay, Overlay::None);
    let said = view.status.clone().unwrap();
    assert_eq!(
        said,
        (
            "Not exported: the last search found it gone, and its figures are from before"
                .to_string(),
            true
        )
    );
    let mut figures = with_favorites(&[]);
    figures.favorites.mark(favorite(4));
    press(&mut figures, "Me");
    assert_eq!(figures.overlay, Overlay::None);
    let said = figures.status.unwrap().0;
    assert_eq!(
        said,
        "No deal between these two stations is in memory. r fetches what it lacks"
    );
}

#[test]
fn the_keys_that_change_the_search_go_back_to_the_list_and_act_there() {
    let in_list = |letter: char| {
        let mut view = app(6);
        let actions = press(&mut view, &letter.to_string());
        (
            actions,
            view.form.as_ref().map(|form| form.kind),
            view.reversed,
        )
    };
    for letter in ['f', 'v', 'u', 's', 'S', 'F', 'b', 'i'] {
        let mut view = favorites_of(&[2, 0]);
        let actions = press(&mut view, &letter.to_string());
        assert_eq!(view.listing, Listing::Deals, "{letter}");
        let done = (
            actions,
            view.form.as_ref().map(|form| form.kind),
            view.reversed,
        );
        assert_eq!(done, in_list(letter), "{letter}");
    }
    // While a job runs, those that it refuses are refused there.
    let mut view = favorites_of(&[2]);
    view.started(Job::Recheck, "Running".to_string(), 4);
    assert_eq!(press(&mut view, "u"), []);
    assert_eq!(view.listing, Listing::Deals);
    assert_eq!(
        view.status,
        Some(("A re-check is running. Esc stops it".to_string(), true))
    );
}

#[test]
fn esc_stops_a_fetch_in_the_favorites_and_does_nothing_else() {
    for job in [Job::Recheck, Job::Interest, Job::Favorite] {
        let mut view = favorites_of(&[2]);
        view.started(job, "Running".to_string(), 4);
        assert_eq!(view.on_key(key(KeyCode::Esc)), Action::Cancel, "{job:?}");
        assert_eq!(press(&mut view, "r"), [], "{job:?}");
    }
    let mut view = favorites_of(&[2, 0]);
    press(&mut view, "j");
    assert_eq!(view.on_key(key(KeyCode::Esc)), Action::None);
    assert_eq!(listed(&view), (vec![2, 0], 1));
    let mut fetching = favorites_of(&[2]);
    fetching.started(Job::Favorite, "Fetching".to_string(), 2);
    assert_eq!(press(&mut fetching, "r"), []);
    assert_eq!(
        fetching.status.unwrap().0,
        "The books of a favorite are being fetched. Esc stops it"
    );
}

#[test]
fn enter_selects_the_favorites_deal_in_the_list() {
    let mut view = favorites_of(&[4, 1]);
    view.focus = Pane::Details;
    assert_eq!(view.on_key(key(KeyCode::Enter)), Action::None);
    assert_eq!(view.listing, Listing::Deals);
    assert_eq!((view.selected, view.focus), (4, Pane::Deals));
    assert_eq!(selected(&view), "From4");
    let said = view.status.clone().unwrap();
    assert_eq!(said.0, "Selected the deal for Source4 to Sink4");
    // With the list turned round, the favorite's own deal is selected.
    press(&mut view, "SMj");
    view.on_key(key(KeyCode::Enter));
    assert_eq!(selected(&view), "From1");
    assert_eq!(view.selected, 4, "the fifth of a list that is turned round");
}

#[test]
fn a_favorite_the_list_does_not_have_stays_selected_and_says_so() {
    let mut view = with_favorites(&[1]);
    // A pair that is not among the six deals.
    let mut other = favorite(1);
    other.to.location += 5_000;
    other.to_name = "Elsewhere".to_string();
    assert!(view.favorites.mark(other));
    view.selected = 3;
    press(&mut view, "Mj");
    view.on_key(key(KeyCode::Enter));
    assert_eq!((view.listing, view.selected), (Listing::Favorites, 1));
    let (said, problem) = view.status.clone().unwrap();
    assert!(problem);
    assert_eq!(
        said,
        "The search's list has no deal for Source1 to Elsewhere"
    );
    press(&mut view, "M");
    assert_eq!(view.selected, 3, "the list as it was");
    // Enter with no favorite does nothing.
    let mut none = favorites_of(&[]);
    none.on_key(key(KeyCode::Enter));
    assert_eq!(none.listing, Listing::Favorites);
}

#[test]
fn a_control_character_in_a_favorites_name_does_not_reach_what_the_footer_says() {
    let mut view = with_favorites(&[0, 1]);
    for number in 0..2 {
        let name = format!("Evil\u{1b}[2J{number}\u{7}");
        let favorite = view.favorites.edit(number);
        (favorite.from_name, favorite.to_name) = (name.clone(), name);
        // A pair the list does not have, so that Enter says its names.
        favorite.to.location += 9_000;
    }
    press(&mut view, "M");
    view.on_key(key(KeyCode::Enter));
    let said = view.status.clone().unwrap().0;
    assert!(!said.chars().any(char::is_control), "{said:?}");
    assert!(said.contains("Evil\u{fffd}[2J0\u{fffd}"), "{said:?}");
    press(&mut view, "d");
    let said = view.status.unwrap().0;
    assert!(!said.chars().any(char::is_control), "{said:?}");
    assert!(said.contains("Evil\u{fffd}[2J0\u{fffd}"), "{said:?}");
}

#[test]
fn a_chord_with_ctrl_does_nothing_in_the_favorites() {
    // Ctrl-D does not remove, Ctrl-K and Ctrl-J do not move, and none is kept.
    for letter in ['d', 'm', 'k', 'j', 'K', 'J', 'M'] {
        let mut view = favorites_of(&[1, 3]);
        press(&mut view, "j");
        assert_eq!(view.on_key(control(letter)), Action::None, "{letter}");
        assert_eq!(listed(&view), (vec![1, 3], 1), "{letter}");
    }
}

#[test]
fn a_favorite_without_a_name_is_said_by_its_system_and_id() {
    let mut view = with_favorites(&[0]);
    view.favorites.edit(0).from_name.clear();
    view.favorites.edit(0).to.location += 9_000;
    press(&mut view, "M");
    view.on_key(key(KeyCode::Enter));
    let said = view.status.unwrap().0;
    assert_eq!(
        said,
        "The search's list has no deal for system 0 (station 60000000) to Sink0"
    );
}

#[test]
fn a_recheck_gives_its_favorite_the_row_and_the_figures_it_found() {
    let mut view = favorites_of(&[2, 0]);
    view.started(Job::Recheck, String::new(), 4);
    let mut changed = row(0);
    changed.deal.profit = 7e6;
    changed.checked = Some(checked(State::Changed));
    let row_of = |view: &App, pair| view.answers.get(&pair).map(|answer| answer.row.clone());
    // Its row and figures are replaced, and the row of the same pair in the list.
    assert!(view.rechecked(changed.clone(), "Re-checked".to_string(), false));
    assert_eq!(row_of(&view, changed.pair()), Some(changed.clone()));
    assert_eq!(view.favorites.get(1).unwrap().figures.profit, 7e6);
    assert_eq!(view.favorites.get(1).unwrap().figures.seen, NOW - 60);
    assert_eq!(view.results.as_ref().unwrap().rows[0], changed);
    let mut gone = row(2);
    gone.checked = Some(checked(State::Gone));
    assert!(view.rechecked(gone.clone(), String::new(), true));
    assert_eq!(view.results.as_ref().unwrap().rows[2], gone);
    assert_eq!(row_of(&view, gone.pair()), Some(gone));
    assert!(view.favorites.first().unwrap().gone, "as a search finds it");
    assert!(view.is_covered(&favorite(2)));
    // Only the row of its own pair is replaced, and a pair that is no favorite is not one.
    let mut other = row(3);
    other.checked = Some(checked(State::Same));
    assert!(!view.rechecked(other.clone(), String::new(), false));
    let rows = &view.results.as_ref().unwrap().rows;
    assert_eq!((&rows[3], &rows[4]), (&other, &row(4)));
    assert!(!view.answers.contains_key(&other.pair()));
    // Nothing fetched says nothing of the figures.
    let mut failed = row(2);
    failed.checked = Some(checked(State::Failed));
    assert!(!view.rechecked(failed, String::new(), true));
    assert!(view.favorites.first().unwrap().gone);
}

#[test]
fn what_a_search_answers_replaces_the_rows_and_a_row_without_a_deal_keeps_one_with() {
    let mut view = favorites_of(&[2, 0]);
    let (two, zero) = (favorite(2), favorite(0));
    let answer = |covered, row: Row| Answer { row, covered };
    let figures = |favorite: &Favorite| Row::of_favorite(favorite);
    let mut better = row(0);
    better.deal.profit = 99e6;
    let findings = [Finding {
        from: zero.from.location,
        to: zero.to.location,
        figures: Some(Figures::of(&better.deal, NOW)),
    }];
    let answers = vec![
        // Not covered: the row with a deal from before stays.
        answer(false, figures(&two)),
        // Covered with a new deal.
        answer(true, better.clone()),
    ];
    assert!(view.answered(&findings, answers), "zero has new figures");
    assert_eq!(view.favorites.get(1).unwrap().figures.profit, 99e6);
    assert!(!view.is_covered(&two));
    assert!(view.is_covered(&zero));
    assert_eq!(view.row_at(0), Some(&row(2)));
    assert_eq!(view.row_at(1), Some(&better));
    // Covered and gone: the row from before stays to show what it was.
    let answers = vec![answer(true, figures(&zero))];
    assert!(!view.answered(&[], answers));
    assert_eq!(view.row_at(1), Some(&better));
    // A pair that is no longer a favorite gets no row.
    view.favorites.remove(1);
    view.answers.remove(&better.pair());
    assert!(!view.answered(&[], vec![answer(true, better.clone())]));
    assert!(!view.answers.contains_key(&better.pair()));
}

// Presets of the filters form (ADR 0033).

/// Types `text` into the field of the open form that has the focus.
fn type_field(view: &mut App, field: Field, text: &str) {
    let form = view.form.as_mut().unwrap();
    form.focus = field;
    form.clear();
    text.chars().for_each(|it| form.type_char(it));
}

/// Ctrl-S, the name, and Enter.
fn save_as(view: &mut App, name: &str) -> Action {
    view.on_key(control('s'));
    press(view, name);
    view.on_key(key(KeyCode::Enter))
}

fn names(view: &App) -> Vec<String> {
    view.presets.iter().map(|it| it.name.clone()).collect()
}

/// The opening form with three presets saved, whose cargo is their name's last letter in k.
fn with_presets() -> App {
    let mut view = App::new(Settings::default());
    for name in ["Alpha", "Beta", "Gamma"] {
        let cargo = format!("{}k", name.chars().last().unwrap());
        type_field(&mut view, Field::Cargo, &cargo);
        assert_eq!(save_as(&mut view, name), Action::SavePresets);
    }
    view
}

#[test]
fn control_s_asks_for_a_name_and_saves_the_filters_as_typed() {
    let mut view = App::new(Settings::default());
    type_field(&mut view, Field::From, "Jita");
    type_field(&mut view, Field::Cargo, "60k");
    view.form.as_mut().unwrap().focus = Field::Structures;
    view.form.as_mut().unwrap().type_char(' ');
    assert_eq!(view.on_key(control('s')), Action::None);
    assert_eq!(view.overlay, Overlay::PresetName(String::new()));
    // What is typed goes to the name and not to the field.
    assert_eq!(press(&mut view, "Hauler 1"), []);
    assert_eq!(view.overlay, Overlay::PresetName("Hauler 1".to_string()));
    assert_eq!(view.form.as_ref().unwrap().text(Field::Cargo), "60k");
    view.on_key(key(KeyCode::Backspace));
    assert_eq!(view.on_key(key(KeyCode::Enter)), Action::SavePresets);
    assert_eq!(view.overlay, Overlay::None);
    assert!(view.status.as_ref().unwrap().0.contains("'Hauler'"));
    assert_eq!(names(&view), ["Hauler"], "the name is trimmed");
    let preset = view.presets.get(0).unwrap();
    assert_eq!(preset.value(Field::From), Some(&Value::Text("Jita".into())));
    assert_eq!(preset.value(Field::Cargo), Some(&Value::Text("60k".into())));
    assert_eq!(
        preset.value(Field::Budget),
        Some(&Value::Text(String::new())),
        "an empty field is kept"
    );
    assert_eq!(preset.value(Field::Structures), Some(&Value::Flag(true)));
    assert!(view.form.is_some(), "the form stays open, as it was");
}

#[test]
fn a_preset_is_not_the_bids_forms() {
    let mut view = app(3);
    view.settings.set(Field::SkipBids, Some("2"));
    view.on_key(letter('v'));
    type_field(&mut view, Field::Depth, "30");
    // Ctrl-S and Ctrl-O do nothing in the bids form.
    assert_eq!(view.on_key(control('s')), Action::None);
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.on_key(control('o')), Action::None);
    assert_eq!(view.overlay, Overlay::None);
    assert!(view.status.is_none(), "no complaint either");
    view.on_key(key(KeyCode::Esc));
    view.on_key(letter('f'));
    assert_eq!(save_as(&mut view, "P"), Action::SavePresets);
    let preset = view.presets.get(0).unwrap();
    for field in [Field::SkipBids, Field::Depth, Field::MinBids] {
        assert_eq!(preset.value(field), None, "{field:?}");
    }
}

#[test]
fn the_name_prompt_takes_what_a_field_takes_and_is_left_with_esc() {
    let mut view = App::new(Settings::default());
    view.on_key(control('s'));
    // Nothing to save under.
    assert_eq!(view.on_key(key(KeyCode::Enter)), Action::None);
    press(&mut view, "  ");
    assert_eq!(view.on_key(key(KeyCode::Enter)), Action::None);
    assert!(view.status.as_ref().unwrap().1, "a complaint");
    assert!(matches!(view.overlay, Overlay::PresetName(_)));
    assert!(view.presets.is_empty());
    view.on_key(control('u'));
    assert_eq!(view.overlay, Overlay::PresetName(String::new()));
    press(&mut view, &"x".repeat(NAME_LEN + 5));
    let Overlay::PresetName(typed) = &view.overlay else {
        panic!("{:?}", view.overlay)
    };
    assert_eq!(typed.chars().count(), NAME_LEN);
    assert_eq!(view.on_key(key(KeyCode::Esc)), Action::None);
    assert_eq!(view.overlay, Overlay::None);
    assert!(view.presets.is_empty() && view.form.is_some());
    // Other chords type nothing into the name, and Ctrl-C quits from it.
    view.on_key(control('s'));
    view.on_key(control('s'));
    view.on_key(control('o'));
    assert_eq!(view.overlay, Overlay::PresetName(String::new()));
    assert_eq!(view.on_key(control('c')), Action::Quit);
    // Esc after the prompt is the form's, which quits from the first one.
    view.overlay = Overlay::None;
    assert_eq!(view.on_key(key(KeyCode::Esc)), Action::Quit);
}

#[test]
fn saving_under_a_name_that_is_taken_asks_and_no_keeps_the_old_one() {
    let mut view = with_presets();
    let old = view.presets.get(1).unwrap().clone();
    type_field(&mut view, Field::Cargo, "99k");
    view.status = None;
    assert_eq!(
        save_as(&mut view, "Beta"),
        Action::None,
        "nothing is saved yet"
    );
    assert_eq!(view.overlay, Overlay::Overwrite("Beta".to_string()));
    assert_eq!(view.presets.get(1), Some(&old));
    // Other keys leave the question open.
    for other in [letter('x'), key(KeyCode::Enter), control('y'), control('n')] {
        assert_eq!(view.on_key(other), Action::None);
        assert_eq!(view.overlay, Overlay::Overwrite("Beta".to_string()));
    }
    assert_eq!(view.on_key(letter('n')), Action::None, "No saves nothing");
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.presets.get(1), Some(&old), "the old one is kept");
    let said = view.status.as_ref().unwrap().0.clone();
    assert!(said.contains("Kept the old preset 'Beta'"), "{said}");
    // Esc is a No too.
    save_as(&mut view, "Beta");
    assert_eq!(view.on_key(key(KeyCode::Esc)), Action::None);
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.presets.get(1), Some(&old));
    // Yes overwrites, in the same place.
    save_as(&mut view, "Beta");
    assert_eq!(view.on_key(letter('y')), Action::SavePresets);
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(names(&view), ["Alpha", "Beta", "Gamma"]);
    let new = view.presets.get(1).unwrap();
    assert_eq!(new.value(Field::Cargo), Some(&Value::Text("99k".into())));
    assert_ne!(new, &old);
    assert!(view.status.as_ref().unwrap().0.contains("over the old one"));
    // The same name in other letters is another preset.
    assert_eq!(save_as(&mut view, "beta"), Action::SavePresets);
    assert_eq!(view.presets.len(), 4);
}

#[test]
fn control_o_lists_the_presets_in_the_order_saved_and_enter_loads_one() {
    let mut view = App::new(Settings::default());
    assert_eq!(view.on_key(control('o')), Action::None);
    assert_eq!(view.overlay, Overlay::None, "there is none to list");
    assert!(view.status.as_ref().unwrap().1);
    let mut view = with_presets();
    assert_eq!(names(&view), ["Alpha", "Beta", "Gamma"]);
    type_field(&mut view, Field::Cargo, "1");
    type_field(&mut view, Field::From, "elsewhere");
    view.on_key(control('o'));
    assert_eq!(view.overlay, Overlay::Presets(0));
    view.on_key(key(KeyCode::Down));
    view.on_key(letter('j'));
    view.on_key(key(KeyCode::Down));
    assert_eq!(view.overlay, Overlay::Presets(2), "it stops at the last");
    view.on_key(letter('k'));
    assert_eq!(view.overlay, Overlay::Presets(1));
    view.on_key(key(KeyCode::Home));
    assert_eq!(view.overlay, Overlay::Presets(0));
    view.on_key(key(KeyCode::End));
    assert_eq!(view.overlay, Overlay::Presets(2));
    view.on_key(key(KeyCode::Up));
    // Typing does not reach the form from the list.
    press(&mut view, "zq");
    assert_eq!(view.overlay, Overlay::Presets(1));
    assert_eq!(view.form.as_ref().unwrap().text(Field::From), "elsewhere");
    assert_eq!(
        view.on_key(key(KeyCode::Enter)),
        Action::None,
        "applied on its own key"
    );
    assert_eq!(view.overlay, Overlay::None);
    let form = view.form.as_ref().unwrap();
    assert_eq!(
        form.text(Field::Cargo),
        "ak",
        "Beta's: the one saved second"
    );
    assert_eq!(form.text(Field::From), "", "an empty field is loaded empty");
    let said = view.status.as_ref().unwrap().0.clone();
    assert!(said.contains("Loaded the preset 'Beta'"), "{said}");
    assert_eq!(
        view.on_key(key(KeyCode::Enter)),
        Action::Apply,
        "as the form is"
    );
    assert_eq!(
        names(&view),
        ["Alpha", "Beta", "Gamma"],
        "loading changes none"
    );
}

#[test]
fn loading_a_preset_leaves_the_bids_form_as_it_was() {
    let mut view = app(3);
    view.settings.set(Field::SkipBids, Some("2"));
    view.settings.set(Field::Depth, Some("30"));
    view.settings.set_flag(Field::IncludeNpcOrders, true);
    view.on_key(letter('f'));
    type_field(&mut view, Field::Cargo, "5k");
    save_as(&mut view, "P");
    type_field(&mut view, Field::Cargo, "9k");
    view.on_key(control('o'));
    view.on_key(key(KeyCode::Enter));
    let form = view.form.as_ref().unwrap();
    assert_eq!(form.text(Field::Cargo), "5k");
    let settings = form.settings(&view.settings);
    assert_eq!(settings.get(Field::SkipBids), Some("2"));
    assert_eq!(settings.get(Field::Depth), Some("30"));
    assert!(settings.has(Field::IncludeNpcOrders));
    // And the bids form, opened from the list, has what it had.
    view.on_key(key(KeyCode::Esc));
    view.on_key(letter('v'));
    let display = view.form.as_ref().unwrap();
    assert_eq!(display.text(Field::SkipBids), "2");
    assert_eq!(display.text(Field::Depth), "30");
    assert!(display.is_on(Field::IncludeNpcOrders));
}

#[test]
fn d_deletes_the_selected_preset_and_asks_to_keep_the_rest() {
    let mut view = with_presets();
    view.on_key(control('o'));
    view.on_key(key(KeyCode::Down));
    assert_eq!(view.on_key(letter('d')), Action::SavePresets);
    assert_eq!(names(&view), ["Alpha", "Gamma"]);
    assert_eq!(view.overlay, Overlay::Presets(1), "the one after it");
    let said = view.status.as_ref().unwrap().0.clone();
    assert!(said.contains("Deleted the preset 'Beta'"), "{said}");
    assert_eq!(view.on_key(letter('d')), Action::SavePresets);
    assert_eq!(names(&view), ["Alpha"]);
    assert_eq!(
        view.overlay,
        Overlay::Presets(0),
        "the one before it, at the end"
    );
    assert_eq!(view.on_key(control('d')), Action::None, "not Ctrl-D");
    assert_eq!(view.presets.len(), 1);
    assert_eq!(view.on_key(letter('d')), Action::SavePresets);
    assert!(view.presets.is_empty());
    assert_eq!(view.overlay, Overlay::None, "an empty list closes");
    // Esc closes the list, and Ctrl-C quits from it.
    let mut view = with_presets();
    view.on_key(control('o'));
    assert_eq!(view.on_key(key(KeyCode::Esc)), Action::None);
    assert_eq!(view.overlay, Overlay::None);
    assert_eq!(view.presets.len(), 3);
    view.on_key(control('o'));
    assert_eq!(view.on_key(control('c')), Action::Quit);
}
