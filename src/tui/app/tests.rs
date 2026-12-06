use super::*;
use crate::tui::keys::KeyEventState;
use crate::tui::row::State;
use crate::tui::test_support::{app, checked, control, key, letter, results, row, settings};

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
    app.rechecked(1, changed.clone(), "Re-checked".to_string(), true);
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
        view.rechecked(index, row(index), "checked".to_string(), true);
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
