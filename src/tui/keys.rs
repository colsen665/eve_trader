//! The key types the view takes (ADR 0027). Natively they are crossterm's, so the terminal loop
//! passes its events on unchanged. crossterm does not build for `wasm32`, so the browser build
//! defines same-named types here instead, with the keys, modifiers, and operations the view uses.
//! The modules of the view import them from here and never from crossterm.

use super::app::{Action, App};

#[cfg(not(target_arch = "wasm32"))]
pub use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};

#[cfg(target_arch = "wasm32")]
pub use mirror::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// The part of crossterm's key types the view uses, for the browser build. Names, variants,
/// fields, and operations are crossterm's, so the view builds unchanged against either.
#[cfg(target_arch = "wasm32")]
mod mirror {
    /// A key, as crossterm names it. Only the keys the view answers to.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum KeyCode {
        Backspace,
        Enter,
        Up,
        Down,
        Home,
        End,
        PageUp,
        PageDown,
        Tab,
        /// Shift+Tab.
        BackTab,
        Esc,
        Char(char),
    }

    /// Whether a key went down, was held, or came up.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum KeyEventKind {
        Press,
        Repeat,
        Release,
    }

    /// The modifiers held with a key, as a set of flags like crossterm's.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct KeyModifiers(u8);

    impl KeyModifiers {
        pub const NONE: Self = Self(0);
        pub const SHIFT: Self = Self(1);
        pub const CONTROL: Self = Self(1 << 1);
        pub const ALT: Self = Self(1 << 2);

        /// Whether every flag of `other` is set.
        pub const fn contains(self, other: Self) -> bool {
            self.0 & other.0 == other.0
        }

        /// Whether any flag of `other` is set.
        pub const fn intersects(self, other: Self) -> bool {
            self.0 & other.0 != 0
        }

        pub const fn is_empty(self) -> bool {
            self.0 == 0
        }
    }

    impl std::ops::BitOr for KeyModifiers {
        type Output = Self;

        fn bitor(self, other: Self) -> Self {
            Self(self.0 | other.0)
        }
    }

    impl std::ops::BitOrAssign for KeyModifiers {
        fn bitor_assign(&mut self, other: Self) {
            self.0 |= other.0;
        }
    }

    /// A key event, with the fields of crossterm's `KeyEvent` that the view reads.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct KeyEvent {
        pub code: KeyCode,
        pub modifiers: KeyModifiers,
        pub kind: KeyEventKind,
    }

    impl KeyEvent {
        /// A press of `code` with `modifiers`, as crossterm's constructor builds one.
        pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
            Self::new_with_kind(code, modifiers, KeyEventKind::Press)
        }

        pub const fn new_with_kind(
            code: KeyCode,
            modifiers: KeyModifiers,
            kind: KeyEventKind,
        ) -> Self {
            Self {
                code,
                modifiers,
                kind,
            }
        }
    }
}

/// The key press a browser `keydown` stands for, from its `key` property and its modifier flags,
/// or `None` for a key the view does not answer to, which the page then leaves to the browser.
///
/// `key` is the DOM's key value: the character typed (`"a"`, `"S"`, `"?"`, `" "`), or a named key
/// (`"Enter"`, `"ArrowUp"`, `"PageDown"`). Shift+Tab arrives as `"Tab"` with `shift`, and becomes
/// crossterm's `BackTab` with `SHIFT`, as a terminal reports it. A press with the Meta (Command)
/// key is the browser's or the system's, so it is never the view's.
// Natively only the tests call it, so they test the mapping the page uses.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn from_dom(key: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Option<KeyEvent> {
    if meta {
        return None;
    }
    let mut chars = key.chars();
    let code = match (chars.next(), chars.next()) {
        (Some(c), None) => KeyCode::Char(c),
        _ => match key {
            "Backspace" => KeyCode::Backspace,
            "Enter" => KeyCode::Enter,
            "ArrowUp" => KeyCode::Up,
            "ArrowDown" => KeyCode::Down,
            "Home" => KeyCode::Home,
            "End" => KeyCode::End,
            "PageUp" => KeyCode::PageUp,
            "PageDown" => KeyCode::PageDown,
            "Tab" if shift => KeyCode::BackTab,
            "Tab" => KeyCode::Tab,
            "Escape" => KeyCode::Esc,
            _ => return None,
        },
    };
    let mut modifiers = KeyModifiers::NONE;
    for (held, flag) in [
        (shift, KeyModifiers::SHIFT),
        (ctrl, KeyModifiers::CONTROL),
        (alt, KeyModifiers::ALT),
    ] {
        if held {
            modifiers |= flag;
        }
    }
    Some(KeyEvent::new(code, modifiers))
}

/// What the page does with a key press: the view's action for it, except that the page has no
/// quit (ADR 0027). Esc and `q` where the view would quit do nothing, and Ctrl+C does not reach
/// the view, so the browser keeps it.
// Natively only the tests call it.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn page_action(app: &mut App, key: KeyEvent) -> Action {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return Action::None;
    }
    match app.on_key(key) {
        Action::Quit => Action::None,
        action => action,
    }
}

/// Whether the page stops the browser's own action for `key`, which it does for the keys it
/// passes to the view without Ctrl or Alt, and for Ctrl+U, which clears a field. Without this,
/// Tab moves the focus off the page, `/` and `'` open Firefox's quick find, Space and the page
/// keys scroll, and Ctrl+U opens the page's source. Other Ctrl and Alt presses, such as Ctrl+R
/// and Ctrl+C, stay the browser's.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn takes_from_browser(key: &KeyEvent) -> bool {
    if !key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
    {
        return true;
    }
    key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT)
        && key.code == KeyCode::Char('u')
}

// Native only: wasm-bindgen-test's runner does not run `#[test]`.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::options::{Field, Settings};
    use crate::tui::app::Job;
    use crate::tui::test_support::{app, control, key as press, letter};
    use crate::tui::ui::HELP_KEYS;

    /// For a key as the help names it, the browser's `keydown` (its DOM key value, and whether Ctrl
    /// and Shift are held, as on a US layout) and the event a terminal gives for that key, built
    /// with crossterm's types.
    fn browser_and_terminal(name: &str) -> ((&str, bool, bool), KeyEvent) {
        let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
        match name {
            "Up" => (("ArrowUp", false, false), plain(KeyCode::Up)),
            "Down" => (("ArrowDown", false, false), plain(KeyCode::Down)),
            "Home" => (("Home", false, false), plain(KeyCode::Home)),
            "End" => (("End", false, false), plain(KeyCode::End)),
            "PgUp" => (("PageUp", false, false), plain(KeyCode::PageUp)),
            "PgDn" => (("PageDown", false, false), plain(KeyCode::PageDown)),
            "Space" => ((" ", false, false), plain(KeyCode::Char(' '))),
            "Tab" => (("Tab", false, false), plain(KeyCode::Tab)),
            "Enter" => (("Enter", false, false), plain(KeyCode::Enter)),
            "Esc" => (("Escape", false, false), plain(KeyCode::Esc)),
            "Backspace" => (("Backspace", false, false), plain(KeyCode::Backspace)),
            "Shift-Tab" => (
                ("Tab", false, true),
                KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
            ),
            "Ctrl-C" => (
                ("c", true, false),
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            ),
            "Ctrl-U" => (
                ("u", true, false),
                KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
            ),
            _ => {
                let mut chars = name.chars();
                let c = chars.next().unwrap();
                assert!(chars.next().is_none(), "the help names a key {name:?}");
                // Shift gives the capitals and `?`.
                let shift = c.is_ascii_uppercase() || c == '?';
                let modifiers = match shift {
                    true => KeyModifiers::SHIFT,
                    false => KeyModifiers::NONE,
                };
                (
                    (name, false, shift),
                    KeyEvent::new(KeyCode::Char(c), modifiers),
                )
            }
        }
    }

    /// Every key the help lists, split from its comma-separated key column, and the keys of the
    /// forms and the find prompt, which the help does not list.
    fn every_key() -> Vec<&'static str> {
        let mut keys: Vec<&str> = HELP_KEYS
            .iter()
            .flat_map(|(names, _)| names.split(", "))
            .collect();
        keys.extend(["Enter", "Backspace", "Ctrl-U"]);
        keys
    }

    #[test]
    fn every_help_key_maps_to_the_event_a_terminal_gives() {
        let keys = every_key();
        assert!(keys.len() > 25, "the help's keys were not found: {keys:?}");
        for name in keys {
            let ((key, ctrl, shift), terminal) = browser_and_terminal(name);
            let mapped = from_dom(key, ctrl, false, shift, false);
            assert_eq!(mapped, Some(terminal), "{name} as {key:?}");
            // Ctrl+C is the browser's: the page has no quit.
            assert_eq!(
                takes_from_browser(&mapped.unwrap()),
                name != "Ctrl-C",
                "{name} and the browser"
            );
        }
    }

    /// The view reads the code and Ctrl, and not Shift, so a capital or `?` from the browser,
    /// which comes with Shift as it does from most terminals, does what the same key without Shift
    /// does, which is what the help's test presses.
    #[test]
    fn a_key_with_shift_does_what_it_does_without() {
        for name in ["C", "N", "S", "F", "?", "Shift-Tab"] {
            let ((key, ctrl, shift), _) = browser_and_terminal(name);
            let mapped = from_dom(key, ctrl, false, shift, false).unwrap();
            assert!(mapped.modifiers.contains(KeyModifiers::SHIFT), "{name}");
            let plain = KeyEvent::new(mapped.code, KeyModifiers::NONE);
            let mut shifted = app(30);
            shifted.selected = 10;
            let before = format!("{shifted:?}");
            let mut unshifted = app(30);
            unshifted.selected = 10;
            let action = shifted.on_key(mapped);
            assert_eq!(action, unshifted.on_key(plain), "{name}");
            assert_eq!(format!("{shifted:?}"), format!("{unshifted:?}"), "{name}");
            let changed = format!("{shifted:?}") != before;
            assert!(action != Action::None || changed, "{name} does nothing");
        }
        let ctrl_c = from_dom("c", true, false, false, false).unwrap();
        assert_eq!(app(30).on_key(ctrl_c), Action::Quit);
    }

    #[test]
    fn the_page_has_no_quit() {
        // The opening form: Esc and q, which the terminal quits on, do nothing, and the form keeps
        // what is typed.
        let mut opening = App::new(Settings::default());
        assert_eq!(opening.on_key(press(KeyCode::Esc)), Action::Quit);
        assert_eq!(page_action(&mut opening, press(KeyCode::Esc)), Action::None);
        assert!(opening.form.is_some());
        assert_eq!(page_action(&mut opening, letter('q')), Action::None);
        assert_eq!(opening.form.as_ref().unwrap().text(Field::From), "q");
        // Where the view quits on q: in the list, and with a job running.
        let mut list = app(3);
        assert_eq!(list.on_key(letter('q')), Action::Quit);
        assert_eq!(page_action(&mut list, letter('q')), Action::None);
        let mut running = app(3);
        running.started(Job::Scan, String::new(), 4);
        assert_eq!(page_action(&mut running, letter('q')), Action::None);
        assert_eq!(
            page_action(&mut running, press(KeyCode::Esc)),
            Action::Cancel
        );
        // Ctrl+C anywhere is left to the browser.
        let ctrl_c = from_dom("c", true, false, false, false).unwrap();
        assert!(!takes_from_browser(&ctrl_c));
        for mut view in [App::new(Settings::default()), app(3), running] {
            assert_eq!(page_action(&mut view, control('c')), Action::None);
        }
        // The other keys go through.
        assert_eq!(
            page_action(&mut opening, press(KeyCode::Enter)),
            Action::Apply
        );
    }

    #[test]
    fn the_page_offers_no_presets_and_leaves_ctrl_s_and_ctrl_o_to_the_browser() {
        use crate::presets::Preset;
        use crate::tui::app::Overlay;
        for (chord, name) in [('s', "Ctrl-S"), ('o', "Ctrl-O")] {
            let event = from_dom(&chord.to_string(), true, false, false, false).unwrap();
            assert_eq!(event, control(chord), "{name}");
            assert!(!takes_from_browser(&event), "{name} stays the browser's");
            // The opening form and the form over results, with a preset saved for Ctrl-O.
            let make = |over_results: bool| {
                let mut view = match over_results {
                    true => app(3),
                    false => App::new(Settings::default()),
                };
                if over_results {
                    view.on_key(letter('f'));
                }
                view.presets.put(Preset::new("p", []));
                view
            };
            for over_results in [false, true] {
                let (mut terminal, mut page) = (make(over_results), make(over_results));
                // As the page sets it up (`web::View::new`).
                page.offers_presets = false;
                terminal.on_key(event);
                assert!(
                    matches!(
                        terminal.overlay,
                        Overlay::PresetName(_) | Overlay::Presets(_)
                    ),
                    "{name}: the terminal's view has it"
                );
                let before = format!("{page:?}");
                assert_eq!(page_action(&mut page, event), Action::None, "{name}");
                assert_eq!(format!("{page:?}"), before, "{name}: nothing changed");
                assert_eq!(page.overlay, Overlay::None);
            }
        }
    }

    #[test]
    fn the_page_does_not_take_a_which_adds_the_contracts_the_fetch_found() {
        let mut terminal = app(3);
        let mut page = app(3);
        // As the page sets it up (`web::View::new`).
        page.offers_found = false;
        // A key press clears the footer, which is not what is tested.
        page.status = None;
        assert_eq!(terminal.on_key(letter('a')), Action::AddFound);
        let before = format!("{page:?}");
        assert_eq!(page_action(&mut page, letter('a')), Action::None);
        assert_eq!(format!("{page:?}"), before, "nothing changed");
        // The favorites list too.
        page.on_key(letter('M'));
        assert_eq!(page_action(&mut page, letter('a')), Action::None);
        // While a re-check runs the terminal says so and starts nothing (a scan swallows keys).
        let mut running = app(3);
        running.job = Some(Job::Recheck);
        assert_eq!(running.on_key(letter('a')), Action::None);
        assert!(running.status.as_ref().unwrap().1);
    }

    #[test]
    fn space_opens_the_menu_in_the_page_without_p_and_the_browser_does_not_scroll() {
        use crate::tui::app::Overlay;
        use crate::tui::menu::Menu;
        let space = from_dom(" ", false, false, false, false).unwrap();
        assert!(takes_from_browser(&space), "Space would scroll the page");
        let mut page = app(3);
        // As the page sets it up (`web::View::new`).
        page.offers_presets = false;
        assert_eq!(page_action(&mut page, space), Action::None);
        assert_eq!(page.overlay, Overlay::Menu(Menu::new()));
        page.on_key(letter('p'));
        let mut wrong = Menu::new();
        wrong.said = Some("'p' is not in this menu".to_string());
        assert_eq!(page.overlay, Overlay::Menu(wrong));
        // `f` and Space open the filters form as in the terminal.
        page.on_key(letter('f'));
        assert_eq!(page.on_key(space), Action::None);
        assert!(page.form.is_some());
    }

    #[test]
    fn keys_the_view_does_not_use_stay_with_the_browser() {
        for key in [
            "F5",
            "F12",
            "ArrowLeft",
            "ArrowRight",
            "Delete",
            "Insert",
            "Shift",
            "Control",
            "Dead",
            "Unidentified",
            "",
        ] {
            assert_eq!(from_dom(key, false, false, false, false), None, "{key:?}");
        }
        // Command+R, and Ctrl+R, reload the page.
        assert_eq!(from_dom("r", false, false, false, true), None);
        let ctrl_r = from_dom("r", true, false, false, false).unwrap();
        assert!(!takes_from_browser(&ctrl_r));
        let alt_q = from_dom("q", false, true, false, false).unwrap();
        assert!(!takes_from_browser(&alt_q));
        let ctrl_alt_u = from_dom("u", true, true, false, false).unwrap();
        assert!(!takes_from_browser(&ctrl_alt_u));
    }

    #[test]
    fn a_space_and_characters_outside_ascii_are_typed() {
        for (key, c) in [(" ", ' '), ("é", 'é'), ("-", '-')] {
            assert_eq!(
                from_dom(key, false, false, false, false),
                Some(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)),
                "{key:?}"
            );
        }
    }
}
