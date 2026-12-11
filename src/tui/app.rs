//! The state of the view, and what keys and events do to it. Nothing here draws, fetches, or reads
//! the clock.

use super::form::{Form, FormKind};
use super::keys::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use super::menu::{self, Leaf, Menu, Pressed};
use super::order;
use super::row::{self, Answer, Results, Row};
use super::waypoint::{self, Dialog, Jumps, Known, Said, Stop};
use crate::deals::SortKey;
use crate::engine::{AssetScan, Step};
use crate::favorites::{Favorite, Favorites, Finding, Kept, Marked};
use crate::market::fetch::Progress;
use crate::market::outage::Unavailable;
use crate::options::{Field, Settings};
use crate::presets::{Presets, Put};
use std::collections::{BTreeMap, VecDeque};

/// How many log lines are kept.
const LOG: usize = 100;

/// What a key asks of the part that fetches and searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    /// Use what the open form holds.
    Apply,
    /// Fetch everything again.
    Scan,
    /// Search what is in memory, with changed settings.
    Search,
    /// Fetch the selected deal's items again.
    Recheck,
    /// Add the contracts the fetch between scans found to the scan's data, and search again in
    /// memory (ADR 0030).
    AddFound,
    /// Fetch the items of interest again, and search.
    Interest,
    /// Stop what is running.
    Cancel,
    /// Send the lines of the order on screen to the clipboard.
    Send,
    /// Send the name of the selected deal's station at one end to the clipboard.
    SendName(End),
    /// Search both ways between the selected deal's systems, or put back the places from before
    /// (ADR 0028). The session keeps what it replaced, and does nothing with no deal selected
    /// and nothing to put back.
    Both,
    /// Mark the selected deal's two stations as a favorite, or take the mark off (ADR 0031). The
    /// session keeps the favorites, with the time for a deal that has none of its own.
    Mark,
    /// The favorites were changed in their list: keep them.
    SaveFavorites,
    /// The presets were changed in the filters form: keep them (ADR 0033).
    SavePresets,
    /// Open the character dialog for the waypoints of the selected deal, or of the favorites in
    /// their list (ADR 0032): the session builds the stations with [`App::waypoint_stops`].
    Waypoints,
    /// Set the waypoints for the character at this position in the dialog. With `anyway`, as `G`
    /// does, whatever ESI says of it, and the dialog stays open; else the dialog was closed.
    Route {
        at: usize,
        anyway: bool,
    },
    /// Ask ESI again whether the character at this position in the dialog is in game.
    AskAgain(usize),
    /// The character dialog was closed: stop its checks, and the waypoints being set.
    CloseCharacters,
    /// Stop the requests of the waypoints that are being set.
    StopWaypoints,
}

/// An end of a deal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Where the goods are bought.
    From,
    /// Where they are sold.
    To,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Everything is fetched. Nothing else is on screen.
    Scan,
    /// The books a filter needs are fetched on top of those in memory.
    Extend,
    Search,
    Recheck,
    /// The items of interest are fetched into what is in memory, which is then searched. The list
    /// stays on screen until then.
    Interest,
    /// The books a favorite lacks are fetched into what is in memory, and the deal between its
    /// stations is found there (ADR 0031). The list stays on screen.
    Favorite,
}

/// Which list the table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Listing {
    /// What the search found.
    #[default]
    Deals,
    /// The favorites in their order, each with the deal last found between its stations (ADR 0031).
    Favorites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pane {
    #[default]
    Deals,
    Details,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Overlay {
    #[default]
    None,
    Help,
    Warnings,
    /// The text to search for, being typed.
    Find(String),
    /// The selected deal's items as lines to order them with. With it, what came of sending them and
    /// whether that is a problem.
    Order(Option<(String, bool)>),
    /// The name to save the filters form's fields under, being typed (ADR 0033).
    PresetName(String),
    /// The question whether to overwrite the preset of that name, which exists.
    Overwrite(String),
    /// The list of presets, with the position of the selected one.
    Presets(usize),
    /// The character dialog of the waypoints, which [`App::dialog`] holds (ADR 0032).
    Characters,
    /// The space menu (ADR 0036). The footer's status is left as it was.
    Menu(Menu),
}

/// The most characters of a preset's name.
pub const NAME_LEN: usize = 40;

/// How a fetch is going, from what it reported.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scan {
    /// What is fetched and why.
    pub title: String,
    /// First pages read, and how many there are.
    pub counting: (usize, usize),
    pub plan: Option<Progress>,
    pub pages: (u64, u64),
    /// Books with pages from an older snapshot, as a line each.
    pub again: Vec<Progress>,
    /// Contracts whose items were asked for, and how many are (ADR 0030).
    pub contracts: Option<(usize, usize)>,
    /// What was read of the characters' assets, once it is (ADR 0037).
    pub assets: Option<AssetScan>,
    pub step: Option<Step>,
}

impl Scan {
    fn on(&mut self, step: Step) {
        match &step {
            Step::Scan(Progress::Counting { done, total }) => self.counting = (*done, *total),
            Step::Scan(plan @ Progress::Planned { pages, .. }) => {
                self.plan = Some(plan.clone());
                self.pages = (0, *pages);
            }
            Step::Scan(Progress::Fetching { done, total }) => self.pages = (*done, *total),
            Step::Scan(again @ Progress::Again { .. }) => self.again.push(again.clone()),
            Step::Contracts { done, total } => self.contracts = Some((*done, *total)),
            Step::Assets(assets) => self.assets = Some(assets.clone()),
            Step::Averages | Step::Grouping => {}
        }
        self.step = Some(step);
    }
}

/// How the last frame was laid out, so keys know how far to scroll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    /// Rows of the table on screen.
    pub table: usize,
    /// Rows of the details, and how many are on screen.
    pub details: (usize, usize),
    /// The same of a popup.
    pub popup: (usize, usize),
}

#[derive(Debug, Default)]
pub struct App {
    /// What was last asked for.
    pub settings: Settings,
    pub results: Option<Results>,
    pub form: Option<Form>,
    /// What is running. While a scan or an extension runs, only its progress is on screen.
    pub job: Option<Job>,
    pub scan: Scan,
    /// How many requests a re-check or a refresh of the items of interest has answered, and needs.
    pub rechecking: (usize, usize),
    pub overlay: Overlay,
    pub focus: Pane,
    /// The position in the table as it is shown.
    pub selected: usize,
    pub reversed: bool,
    pub detail_scroll: usize,
    pub popup_scroll: usize,
    pub layout: Layout,
    /// What to say in the footer, and whether it is a problem.
    pub status: Option<(String, bool)>,
    /// How the fetch of contracts' items between scans stands, while it runs or has stopped (ADR
    /// 0030). It is shown above the table, so that what the last job said stays in the footer.
    pub background: Option<String>,
    /// The text last searched for.
    pub find: String,
    pub log: VecDeque<String>,
    /// The station pairs kept between runs (ADR 0031). The session keeps them in the store.
    pub favorites: Favorites,
    /// The presets of the filters form kept between runs (ADR 0033). The session keeps them in the
    /// store. The page has none.
    pub presets: Presets,
    /// Whether the view offers presets: Ctrl-S and Ctrl-O in the filters form, and their footer
    /// and help. The page does not (ADR 0033), and sets this off.
    pub offers_presets: bool,
    /// How many contracts the fetch between scans has found since the scan on screen, which `a`
    /// adds (ADR 0030). The session keeps it.
    pub found: usize,
    /// Whether the view takes `a`, which adds them. The page has no fetch between scans (ADR
    /// 0030) and sets this off.
    pub offers_found: bool,
    /// Whether the view takes `g`, which sets the waypoints. The page has no login yet (ADR 0032)
    /// and sets this off.
    pub offers_waypoints: bool,
    /// Whether the waypoints are being set. Only [`Self::waypoints_started`] and
    /// [`Self::waypoints_ended`] change it, which the run of the waypoints calls.
    waypointing: bool,
    /// The character dialog's characters and selection, while [`Overlay::Characters`] is open.
    pub(super) dialog: Option<Dialog>,
    /// Which list the table shows. `selected` and `detail_scroll` are those of that list.
    pub listing: Listing,
    /// Where the other list was left: its position and the scroll of its details.
    away: (usize, usize),
    /// What each favorite is shown with in the favorites, by the locations of its two stations: the
    /// row of the deal last found between them, or else of its figures, and whether what is in
    /// memory answers for them (ADR 0031).
    pub answers: BTreeMap<(i64, i64), Answer>,
    /// The form a running scan was started from, to return to when it is stopped or fails.
    applied_form: Option<Form>,
}

impl App {
    pub fn new(settings: Settings) -> Self {
        Self {
            form: Some(Form::new(FormKind::Filters, &settings)),
            offers_presets: true,
            offers_found: true,
            offers_waypoints: true,
            settings,
            ..Self::default()
        }
    }

    /// The view before its first frame: the `settings` it starts from, the `note` that saving them
    /// left, the favorites that were `kept` and their note, and what else was found (`notes`, as
    /// for [`opening_notes`](Self::opening_notes)).
    pub fn opened(
        settings: Settings,
        note: Option<String>,
        kept: Kept,
        notes: Vec<String>,
    ) -> Self {
        let mut app = Self::new(settings);
        app.favorites = kept.favorites;
        app.opening_notes(note.into_iter().chain(kept.note).chain(notes).collect());
        app
    }

    /// Takes in how the last frame was laid out.
    pub fn set_layout(&mut self, layout: Layout) {
        let most = |(rows, visible): (usize, usize)| rows.saturating_sub(visible);
        self.detail_scroll = self.detail_scroll.min(most(layout.details));
        self.popup_scroll = self.popup_scroll.min(most(layout.popup));
        self.layout = layout;
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.status = Some((text.into(), false));
    }

    pub fn complain(&mut self, text: impl Into<String>) {
        self.status = Some((text.into(), true));
    }

    pub fn push_log(&mut self, line: String) {
        self.log.push_back(line);
        while self.log.len() > LOG {
            self.log.pop_front();
        }
    }

    /// Whether what is fetched fills the screen.
    pub fn shows_progress(&self) -> bool {
        matches!(self.job, Some(Job::Scan | Job::Extend))
    }

    /// The rows of the search's list.
    fn rows(&self) -> &[Row] {
        self.results.as_ref().map_or(&[], |results| &results.rows)
    }

    /// How many rows the list on screen has.
    pub fn count(&self) -> usize {
        match self.listing {
            Listing::Deals => self.rows().len(),
            Listing::Favorites => self.favorites.len(),
        }
    }

    /// The row at a position of the table: of the search's list, which `S` turns round, or of the
    /// favorites, in their order.
    pub fn row_at(&self, position: usize) -> Option<&Row> {
        match self.listing {
            Listing::Deals => self.rows().get(self.index(position)?),
            Listing::Favorites => {
                let favorite = self.favorites.get(position)?;
                let answer = self.answers.get(&pair_of(favorite));
                answer.map(|answer| &answer.row)
            }
        }
    }

    /// The place in the search's list at a position of its table, and the other way round.
    fn index(&self, position: usize) -> Option<usize> {
        let count = self.rows().len();
        (position < count).then(|| match self.reversed {
            true => count - 1 - position,
            false => position,
        })
    }

    pub fn selected_row(&self) -> Option<&Row> {
        self.row_at(self.selected)
    }

    /// The place of the selected deal in the search's list, best first. `None` in the favorites.
    pub fn selected_index(&self) -> Option<usize> {
        match self.listing {
            Listing::Deals => self.index(self.selected),
            Listing::Favorites => None,
        }
    }

    /// The selected favorite, when the favorites are shown.
    pub fn selected_favorite(&self) -> Option<&Favorite> {
        match self.listing {
            Listing::Deals => None,
            Listing::Favorites => self.favorites.get(self.selected),
        }
    }

    /// Whether what is in memory answers for a favorite's two stations: the last search covered
    /// them, or had the books that `r` fetched for them.
    pub fn is_covered(&self, favorite: &Favorite) -> bool {
        let answer = self.answers.get(&pair_of(favorite));
        answer.is_some_and(|answer| answer.covered)
    }

    /// Shows `listing`, where it was left.
    pub(super) fn switch(&mut self, listing: Listing) {
        if self.listing == listing {
            return;
        }
        let here = (self.selected, self.detail_scroll);
        (self.selected, self.detail_scroll) = std::mem::replace(&mut self.away, here);
        self.listing = listing;
        if listing == Listing::Favorites {
            self.fill_favorite_rows();
        }
        self.selected = self.selected.min(self.count().saturating_sub(1));
    }

    /// Gives each favorite without a row the row of its figures, which nothing in memory answers
    /// for yet.
    fn fill_favorite_rows(&mut self) {
        for favorite in self.favorites.iter() {
            let answer = || Answer {
                row: Row::of_favorite(favorite),
                covered: false,
            };
            self.answers.entry(pair_of(favorite)).or_insert_with(answer);
        }
    }

    /// Takes in what a search found of the favorites: the figures of `findings`, and for each of
    /// `answers` that is still a favorite its row and whether memory answers for it. A row without
    /// a deal does not replace one with a deal, which stays to show what it was. Returns whether
    /// the favorites changed, so whether to keep them.
    pub fn answered(&mut self, findings: &[Finding], answers: Vec<Answer>) -> bool {
        let changed = self.favorites.apply(findings);
        for answer in answers {
            let pair = answer.pair();
            if !self.favorites.contains(pair.0, pair.1) {
                continue;
            }
            match self.answers.get_mut(&pair) {
                Some(kept) if kept.row.has_deal() && !answer.row.has_deal() => {
                    kept.covered = answer.covered;
                }
                _ => {
                    self.answers.insert(pair, answer);
                }
            }
        }
        self.fill_favorite_rows();
        changed
    }

    // What the part that fetches reports.

    /// A fetch or a search has started, with what is asked for. A form that is open is kept for
    /// when a fetch is stopped.
    ///
    /// `parts` is how many books a fetch or listings a re-check needs.
    pub fn started(&mut self, job: Job, title: String, parts: usize) {
        match job {
            Job::Scan | Job::Extend => {
                self.applied_form = self.form.clone();
                self.scan = Scan {
                    title: title.clone(),
                    counting: (0, parts),
                    ..Scan::default()
                };
            }
            Job::Recheck | Job::Interest | Job::Favorite => self.rechecking = (0, parts),
            Job::Search => {}
        }
        if job != Job::Recheck {
            self.form = None;
        }
        self.overlay = Overlay::None;
        self.job = Some(job);
        self.status = match job {
            Job::Search | Job::Recheck | Job::Interest | Job::Favorite => Some((title, false)),
            Job::Scan | Job::Extend => None,
        };
    }

    pub fn on_step(&mut self, step: Step) {
        self.scan.on(step);
    }

    /// A search is done.
    pub fn finished(&mut self, results: Results, status: String) {
        self.settings = results.settings.clone();
        self.results = Some(results);
        self.job = None;
        self.form = None;
        self.applied_form = None;
        match self.listing {
            Listing::Deals => (self.selected, self.detail_scroll) = (0, 0),
            Listing::Favorites => self.away = (0, 0),
        }
        let status = self.without_order(status);
        self.say(status);
    }

    /// A re-check is done. Its row replaces the one of the same pair in the search's list, and the
    /// row of the favorite of its two stations, whose figures it gives as a search would (ADR
    /// 0031). Returns whether the favorites changed, so whether to keep them.
    pub fn rechecked(&mut self, row: Row, status: String, problem: bool) -> bool {
        self.job = None;
        self.detail_scroll = 0;
        let pair = row.pair();
        let status = match self.selected_row().map(Row::pair) == Some(pair) {
            true => self.without_order(status),
            false => status,
        };
        self.status = Some((status, problem));
        if let Some(results) = &mut self.results
            && let Some(slot) = results.rows.iter_mut().find(|slot| slot.pair() == pair)
        {
            *slot = row.clone();
        }
        if !self.favorites.contains(pair.0, pair.1) {
            return false;
        }
        let findings: Vec<Finding> = row::finding(&row).into_iter().collect();
        // A favorite is re-checked where memory answers for it.
        let covered = self.answers.get(&pair).is_none_or(|kept| kept.covered);
        self.answers.insert(pair, Answer { row, covered });
        self.favorites.apply(&findings)
    }

    /// Closes the window of an order whose deal is replaced, and adds that to what is said. So what
    /// is sent is what was on screen when the key was pressed.
    fn without_order(&mut self, said: String) -> String {
        if !matches!(self.overlay, Overlay::Order(_)) {
            return said;
        }
        self.overlay = Overlay::None;
        format!("Order window closed. {said}")
    }

    /// What came of sending the lines of the order on screen.
    pub fn said_of_order(&mut self, text: String, problem: bool) {
        self.overlay = Overlay::Order(Some((text, problem)));
    }

    /// Says what the view found before its first frame, such as the saved settings that are not
    /// used and the stores that fell back to memory. The log keeps each line, and the opening form
    /// shows them joined, since the log cannot be opened from it (`w` types in a field). Typing in
    /// a field clears the form's note, and the log keeps them.
    pub fn opening_notes(&mut self, lines: Vec<String>) {
        if let Some(form) = &mut self.form {
            form.note = (!lines.is_empty()).then(|| lines.join(". "));
        }
        for line in lines {
            self.push_log(line);
        }
    }

    /// The browser rejected a clipboard write that the view had said it sent. It is said where the
    /// send was said: in the order window when that is open, else in the footer.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn clipboard_refused(&mut self, why: String) {
        match self.overlay {
            Overlay::Order(_) => self.said_of_order(why, true),
            _ => self.status = Some((why, true)),
        }
    }

    /// What was running was stopped or failed. The settings are again those of what is on screen,
    /// and a form that started it is open again with what was typed, so nothing on screen is
    /// described by settings it was not made with.
    pub fn stopped(&mut self, why: String, problem: bool) {
        self.job = None;
        if let Some(results) = &self.results {
            self.settings = results.settings.clone();
        }
        self.form = self.applied_form.take();
        match &mut self.form {
            Some(form) if problem => form.note = Some(why),
            Some(_) => {}
            None => self.status = Some((why, problem)),
        }
    }

    /// What was running stopped since ESI answered none of its first requests (ADR 0026). Nothing
    /// it fetched is used, as when it is stopped by Esc. The log has all of what is said, and a
    /// form that started it has it too, since it has room for it. The footer has a short version.
    pub fn unavailable(&mut self, unavailable: &Unavailable) {
        let text = format!("{unavailable}. The job was stopped, and nothing was changed");
        self.push_log(text.clone());
        let said = match self.applied_form {
            Some(_) => text,
            None => unavailable.short(),
        };
        self.stopped(said, true);
    }

    // Keys.

    pub fn on_key(&mut self, key: KeyEvent) -> Action {
        if key.kind == KeyEventKind::Release {
            return Action::None;
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if control && key.code == KeyCode::Char('c') {
            return Action::Quit;
        }
        match self.overlay.clone() {
            Overlay::Find(text) => return self.find_key(key.code, control, text),
            Overlay::PresetName(text) => return self.name_key(key.code, control, text),
            Overlay::Overwrite(name) => return self.overwrite_key(key.code, control, &name),
            Overlay::Presets(at) => return self.presets_key(key.code, control, at),
            Overlay::Characters => return self.characters_key(key.code),
            Overlay::Menu(menu) => return self.menu_key(key.code, control, menu),
            Overlay::Order(_) if key.code == KeyCode::Char('c') => return Action::Send,
            Overlay::Help | Overlay::Warnings | Overlay::Order(_) => {
                self.popup_key(key.code);
                return Action::None;
            }
            Overlay::None => {}
        }
        if self.shows_progress() {
            return match key.code {
                KeyCode::Esc => Action::Cancel,
                KeyCode::Char('q') => Action::Quit,
                _ => Action::None,
            };
        }
        if self.form.is_some() {
            return self.form_key(key.code, control);
        }
        match control {
            true => Action::None,
            false => self.table_key(key.code),
        }
    }

    fn form_key(&mut self, code: KeyCode, control: bool) -> Action {
        let presets = self.offers_presets;
        let Some(form) = &mut self.form else {
            return Action::None;
        };
        // Ctrl-S and Ctrl-O act in the filters form, where the view offers presets.
        let presets = presets && form.kind == FormKind::Filters && !form.is_part();
        if code == KeyCode::Tab
            && let Some(menu) = form.take_back()
        {
            self.form = None;
            self.overlay = Overlay::Menu(menu);
            return Action::None;
        }
        match code {
            KeyCode::Enter => return Action::Apply,
            KeyCode::Esc => {
                if self.results.is_none() {
                    return Action::Quit;
                }
                self.form = None;
            }
            KeyCode::Tab | KeyCode::Down => form.next(),
            KeyCode::BackTab | KeyCode::Up => form.previous(),
            KeyCode::Backspace => form.backspace(),
            KeyCode::Char('u') if control => form.clear(),
            KeyCode::Char('s') if control && presets => {
                self.open(Overlay::PresetName(String::new()));
            }
            KeyCode::Char('o') if control && presets => match self.presets.is_empty() {
                true => self.complain("There are no presets. Ctrl-S saves the fields as one"),
                false => self.open(Overlay::Presets(0)),
            },
            KeyCode::Char(letter) if !control => form.type_char(letter),
            _ => {}
        }
        Action::None
    }

    /// Keys of the prompt for the name of a preset: typing, Backspace and Ctrl-U as in a field,
    /// Enter to save it, and Esc to leave.
    fn name_key(&mut self, code: KeyCode, control: bool, mut text: String) -> Action {
        match code {
            KeyCode::Enter => return self.named(text.trim()),
            KeyCode::Esc => {
                self.overlay = Overlay::None;
                return Action::None;
            }
            _ => _ = edit_line(code, control, &mut text, NAME_LEN),
        }
        self.overlay = Overlay::PresetName(text);
        Action::None
    }

    /// A name was typed: saves under it, or asks before it overwrites a preset of that name. A
    /// blank name stays in the prompt.
    fn named(&mut self, name: &str) -> Action {
        if name.is_empty() {
            self.complain("A preset needs a name");
            return Action::None;
        }
        match self.presets.named(name) {
            Some(_) => {
                self.overlay = Overlay::Overwrite(name.to_string());
                Action::None
            }
            None => self.save_preset(name),
        }
    }

    /// Keeps the open form's fields under `name`, and closes what asked for it.
    fn save_preset(&mut self, name: &str) -> Action {
        self.overlay = Overlay::None;
        let Some(form) = &mut self.form else {
            return Action::None;
        };
        let preset = form.preset(name);
        form.forget_unsaved();
        let shown = preset.shown();
        let said = match self.presets.put(preset) {
            Put::Added => format!("Saved the preset '{shown}'"),
            Put::Replaced => format!("Saved the preset '{shown}' over the old one"),
        };
        self.say(said);
        Action::SavePresets
    }

    /// Keys of the question whether to overwrite: `y` does, and `n` or Esc keeps the old preset
    /// and leaves the prompt.
    fn overwrite_key(&mut self, code: KeyCode, control: bool, name: &str) -> Action {
        match code {
            KeyCode::Char('y' | 'Y') if !control => return self.save_preset(name),
            KeyCode::Char('n' | 'N') if !control => {}
            KeyCode::Esc => {}
            _ => return Action::None,
        }
        self.overlay = Overlay::None;
        let shown = self.presets.named(name).map(|preset| preset.shown());
        self.say(format!(
            "Kept the old preset '{}'",
            shown.unwrap_or_default()
        ));
        Action::None
    }

    /// Keys of the list of presets: the moves of a popup, `Enter` to load the selected one into
    /// the form, `d` to delete it, and Esc to close the list.
    fn presets_key(&mut self, code: KeyCode, control: bool, at: usize) -> Action {
        let last = self.presets.len().saturating_sub(1);
        match code {
            KeyCode::Esc => self.overlay = Overlay::None,
            KeyCode::Enter => self.load_preset(at),
            KeyCode::Char('d') if !control => return self.delete_preset(at),
            _ => {
                // A page is the rows of the window, as the last frame drew it.
                let page = self.layout.popup.1.max(1);
                if let Some(to) = moved(code, at, last, page, true) {
                    self.overlay = Overlay::Presets(to);
                }
            }
        }
        Action::None
    }

    /// Types the preset at `at` into the open form, which is then applied as usual.
    fn load_preset(&mut self, at: usize) {
        self.overlay = Overlay::None;
        let (Some(preset), Some(form)) = (self.presets.get(at), &mut self.form) else {
            return;
        };
        form.load(preset);
        let said = format!("Loaded the preset '{}'. Enter runs it", preset.shown());
        self.say(said);
    }

    /// Takes the preset at `at` out, and closes the list when none is left.
    fn delete_preset(&mut self, at: usize) -> Action {
        let Some(gone) = self.presets.remove(at) else {
            return Action::None;
        };
        self.overlay = match self.presets.is_empty() {
            true => Overlay::None,
            false => Overlay::Presets(at.min(self.presets.len() - 1)),
        };
        self.say(format!("Deleted the preset '{}'", gone.shown()));
        Action::SavePresets
    }

    fn popup_key(&mut self, code: KeyCode) {
        let (rows, visible) = self.layout.popup;
        match moved(
            code,
            self.popup_scroll,
            rows.saturating_sub(visible),
            visible,
            false,
        ) {
            Some(scroll) => self.popup_scroll = scroll,
            None => self.overlay = Overlay::None,
        }
    }

    /// Marks the selected deal's two stations as a favorite, or takes the mark off, with the
    /// figures and names of the deal on screen. `now` stands for the age of a deal that has none.
    /// Returns whether the favorites changed. In the favorites, `m` is [`Self::remove_favorite`].
    pub fn mark(&mut self, now: i64) -> bool {
        let Some(row) = self.selected_row().cloned() else {
            return false;
        };
        let favorite = Favorite::from_deal(&row.deal, row.from.clone(), row.to.clone(), now);
        let pair = favorite.pair_text();
        let said = match self.favorites.toggle(favorite) {
            Marked::Added => {
                // The search on screen found it, so what is in memory answers for it.
                let answer = Answer { row, covered: true };
                self.answers.insert(answer.pair(), answer);
                format!("Marked as a favorite: {pair}")
            }
            Marked::Removed => {
                self.answers.remove(&row.pair());
                format!("Took the mark off: {pair}")
            }
        };
        self.say(said);
        true
    }

    /// The keys that do in the favorites what they do not do in the search's list (ADR 0031):
    /// `M` goes back to the list; the keys that change the search go back to it and do there what
    /// they do; `m` and `d` remove the selected favorite, and `K` and `J` move it; `Enter` selects
    /// its deal in the list. `None` for a key that does here what it does in the list.
    fn favorites_key(&mut self, code: KeyCode) -> Option<Action> {
        match code {
            KeyCode::Char('M') => self.switch(Listing::Deals),
            KeyCode::Char('f' | 'v' | 'u' | 's' | 'S' | 'F' | 'b' | 'i' | 'a')
                if self.takes(code) =>
            {
                self.switch(Listing::Deals);
                return None;
            }
            KeyCode::Char('m') => return Some(self.remove_favorite("Took the mark off")),
            KeyCode::Char('d') => return Some(self.remove_favorite("Removed from the favorites")),
            KeyCode::Char(key @ ('K' | 'J')) => return Some(self.move_favorite(key == 'K')),
            KeyCode::Enter => {
                self.show_favorite(self.selected);
            }
            _ => return None,
        }
        Some(Action::None)
    }

    /// Takes the selected favorite out, says so with `said` and its pair, and asks to keep the
    /// favorites. Its row goes, and the one after it is selected.
    fn remove_favorite(&mut self, said: &str) -> Action {
        let Some(gone) = self.favorites.remove(self.selected) else {
            self.complain("There is no favorite to remove");
            return Action::None;
        };
        self.say(format!("{said}: {}", gone.pair_text()));
        self.answers.remove(&pair_of(&gone));
        self.selected = self.selected.min(self.count().saturating_sub(1));
        self.detail_scroll = 0;
        Action::SaveFavorites
    }

    /// Moves the selected favorite one place up, or down, with the selection, and asks to keep the
    /// favorites. Nothing at either end.
    fn move_favorite(&mut self, up: bool) -> Action {
        let moved = match up {
            true => self.favorites.move_up(self.selected),
            false => self.favorites.move_down(self.selected),
        };
        match moved {
            Some(to) => {
                self.selected = to;
                Action::SaveFavorites
            }
            None => Action::None,
        }
    }

    /// Selects the deal of the favorite at `index` in the search's list, and shows that list, when
    /// the list has a deal between its two stations; otherwise says that it has none. Returns
    /// whether it selected one.
    fn show_favorite(&mut self, index: usize) -> bool {
        let Some(favorite) = self.favorites.get(index) else {
            return false;
        };
        let pair = pair_of(favorite);
        let text = favorite.pair_text();
        let found = self.rows().iter().position(|row| row.pair() == pair);
        // The position of that place, which `S` turns round.
        let Some(position) = found.and_then(|place| self.index(place)) else {
            self.complain(format!("The search's list has no deal for {text}"));
            return false;
        };
        self.switch(Listing::Deals);
        self.focus = Pane::Deals;
        self.select(position);
        self.say(format!("Selected the deal for {text}"));
        true
    }

    fn find_key(&mut self, code: KeyCode, control: bool, mut text: String) -> Action {
        match code {
            KeyCode::Enter => {
                self.overlay = Overlay::None;
                self.find = text.trim().to_lowercase();
                self.look(self.selected, true);
                return Action::None;
            }
            KeyCode::Esc => {
                self.overlay = Overlay::None;
                return Action::None;
            }
            _ => _ = edit_line(code, control, &mut text, usize::MAX),
        }
        self.overlay = Overlay::Find(text);
        Action::None
    }

    fn table_key(&mut self, code: KeyCode) -> Action {
        // The menu leaves the footer's status as it was, so that Esc leaves nothing changed.
        if code == KeyCode::Char(' ') && self.results.is_some() {
            self.open(Overlay::Menu(Menu::new()));
            return Action::None;
        }
        self.status = None;
        if self.results.is_none() {
            return match code {
                KeyCode::Char('q') => Action::Quit,
                _ => Action::None,
            };
        }
        if self.listing == Listing::Favorites
            && let Some(action) = self.favorites_key(code)
        {
            return action;
        }
        match code {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Char('?') => self.open(Overlay::Help),
            KeyCode::Char('w') => self.open(Overlay::Warnings),
            KeyCode::Char('e') => self.open_order(),
            KeyCode::Char('/') => self.open(Overlay::Find(String::new())),
            KeyCode::Char('n') => self.look_on(1),
            KeyCode::Char('N') => self.look_on(self.count().saturating_sub(1)),
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = match self.focus {
                    Pane::Deals => Pane::Details,
                    Pane::Details => Pane::Deals,
                }
            }
            KeyCode::Char('S') => {
                self.reversed = !self.reversed;
                // The same deal stays selected.
                self.selected = self.rows().len().saturating_sub(1 + self.selected);
            }
            KeyCode::Esc if self.is_fetching() => return Action::Cancel,
            KeyCode::Esc if self.waypointing => return Action::StopWaypoints,
            KeyCode::Char('g') if self.takes(code) => return self.waypoints_key(),
            KeyCode::Char('f' | 'v' | 'u' | 'r' | 'b' | 'i') if self.job.is_some() => {
                self.complain(self.busy());
            }
            KeyCode::Char('s' | 'F') if self.is_fetching() => {
                self.complain(self.busy());
            }
            // A search in memory is replaced, as `s` does; a scan or a fetch is not.
            KeyCode::Char('a')
                if self.offers_found && self.job.is_some_and(|job| job != Job::Search) =>
            {
                self.complain(self.busy());
            }
            KeyCode::Char('a') if self.offers_found => return Action::AddFound,
            KeyCode::Char('f') => self.open_form(FormKind::Filters),
            KeyCode::Char('v') => self.open_form(FormKind::Display),
            KeyCode::Char('u') => return Action::Scan,
            KeyCode::Char('r') if self.selected_row().is_some() => return Action::Recheck,
            // With no deal selected it still restores the places from before the last `b`.
            KeyCode::Char('b') => return Action::Both,
            // A mark touches the favorites only. It starts no search and moves no row, so a job
            // that is running does not stand in its way.
            KeyCode::Char('m') if self.selected_row().is_some() => return Action::Mark,
            KeyCode::Char('m') => self.complain("There is no deal to mark"),
            KeyCode::Char('M') => self.switch(Listing::Favorites),
            KeyCode::Char('c') if self.selected_row().is_some() => {
                return Action::SendName(End::From);
            }
            KeyCode::Char('C') if self.selected_row().is_some() => {
                return Action::SendName(End::To);
            }
            KeyCode::Char('i') => return Action::Interest,
            KeyCode::Char('s') => {
                let sort = next_sort(&self.settings);
                self.settings.set(Field::Sort, Some(sort.name()));
                return Action::Search;
            }
            KeyCode::Char('F') => {
                let on = self.settings.has(Field::HideFlagged);
                self.settings.set_flag(Field::HideFlagged, !on);
                return Action::Search;
            }
            _ => self.move_key(code),
        }
        Action::None
    }

    /// Keys of the space menu (ADR 0036): a letter goes down a level or opens what it names, Space
    /// opens the level reached as a whole, Tab and Backspace go up one level and at the top close
    /// the menu, `/` at the top searches, and Esc leaves. A key that is not in the level is said
    /// and the menu stays. Nothing times out.
    fn menu_key(&mut self, code: KeyCode, control: bool, mut menu: Menu) -> Action {
        let editing = code == KeyCode::Backspace
            && menu
                .search
                .as_ref()
                .is_some_and(|search| !search.query.is_empty());
        match code {
            KeyCode::Esc => {
                self.overlay = Overlay::None;
                return Action::None;
            }
            KeyCode::Tab | KeyCode::Backspace if !editing => {
                self.overlay = menu.back().map_or(Overlay::None, Overlay::Menu);
                return Action::None;
            }
            _ if menu.search.is_some() => return self.search_key(code, control, menu),
            _ => {}
        }
        let key = match code {
            KeyCode::Char(letter) if !control => Some(letter),
            _ => None,
        };
        let pressed = key.map_or(Pressed::Missing, |key| menu.press(key, self.offers_presets));
        match (pressed, key) {
            (Pressed::Down(level), Some(key)) => menu = menu.down(key, level),
            (Pressed::Search, _) => menu = menu.searching(),
            (Pressed::Act(leaf), _) => {
                self.overlay = Overlay::None;
                self.status = None;
                return self.act_from(leaf, menu);
            }
            _ => {
                let name = match key {
                    Some(' ') => "Space".to_string(),
                    Some(letter) => format!("'{letter}'"),
                    None => "That key".to_string(),
                };
                menu.said = Some(format!("{name} is not in this menu"));
            }
        }
        self.overlay = Overlay::Menu(menu);
        Action::None
    }

    /// Keys of the menu's search that are its own, Esc, Tab and an empty query's Backspace having
    /// been taken by `menu_key`: Up and Down select among the entries the query matches, Enter
    /// opens the selected one as its letters would, and the rest edits the query.
    fn search_key(&mut self, code: KeyCode, control: bool, mut menu: Menu) -> Action {
        let Some(selected) = menu.search.as_ref().map(|search| search.selected) else {
            return Action::None;
        };
        match code {
            KeyCode::Enter => {
                if let Some(entry) = menu.found(self.offers_presets).get(selected) {
                    self.overlay = Overlay::None;
                    self.status = None;
                    return self.act_from(entry.leaf, menu);
                }
            }
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                let last = menu.found(self.offers_presets).len().saturating_sub(1);
                if let Some(search) = menu.search.as_mut() {
                    search.selected = moved(code, selected, last, 10, false).unwrap_or(0);
                }
            }
            _ => {
                if let Some(search) = menu.search.as_mut()
                    && edit_line(code, control, &mut search.query, menu::QUERY_LEN)
                {
                    search.selected = 0;
                }
            }
        }
        self.overlay = Overlay::Menu(menu);
        Action::None
    }

    /// `menu_act`, where a one-field dialog it opens keeps `from`, the menu to go back to.
    fn act_from(&mut self, leaf: Leaf, from: Menu) -> Action {
        let action = self.menu_act(leaf);
        if matches!(leaf, Leaf::Field(..))
            && let Some(form) = &mut self.form
        {
            form.set_back(from);
        }
        action
    }

    /// Does what the menu reached. The forms open as `f` and `v` open them, in the deals' list,
    /// and a job that runs stands in the way as it does for them.
    fn menu_act(&mut self, leaf: Leaf) -> Action {
        // The whole forms replace the list and open in the deals'. A dialog is drawn over what is
        // shown, the favorites too; a leaf not named here stays over them.
        if matches!(leaf, Leaf::Form(_) | Leaf::OpenPreset | Leaf::StorePreset) {
            self.switch(Listing::Deals);
        }
        if self.job.is_some() {
            self.complain(self.busy());
            return Action::None;
        }
        match leaf {
            Leaf::Form(kind) => self.open_form(kind),
            Leaf::Field(kind, field) => {
                self.form = Some(Form::field(kind, &self.settings, field));
            }
            Leaf::Group(kind, level) => {
                let (name, fields) = (level.name, level.fields());
                self.form = Some(Form::group(kind, &self.settings, name, fields));
            }
            Leaf::OpenPreset | Leaf::StorePreset => {
                self.open_form(FormKind::Filters);
                let letter = if leaf == Leaf::OpenPreset { 'o' } else { 's' };
                return self.form_key(KeyCode::Char(letter), true);
            }
        }
        Action::None
    }

    /// `g`: the waypoints of the selected deal, or of the favorites where they are shown, unless
    /// there are none or they are being set.
    fn waypoints_key(&mut self) -> Action {
        if self.waypointing {
            self.complain("The waypoints are being set. Esc stops it");
        } else if !self.has_waypoints() {
            self.complain(match self.listing {
                Listing::Deals => "There is no deal to set as waypoints",
                Listing::Favorites => "There are no favorites to set as waypoints",
            });
        } else {
            return Action::Waypoints;
        }
        Action::None
    }

    /// Whether there is anything for `g` to set: a deal selected, or a favorite.
    fn has_waypoints(&self) -> bool {
        match self.listing {
            Listing::Deals => self.selected_row().is_some(),
            Listing::Favorites => !self.favorites.is_empty(),
        }
    }

    /// The stations `g` sets as waypoints, in order: the selected deal's source and destination
    /// in the list, and each favorite's in the favorites (ADR 0032). A station that repeats the
    /// one before it is left out.
    // The page sets none.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn waypoint_stops(&self) -> Vec<Stop> {
        match self.listing {
            Listing::Deals => self.selected_row().map_or_else(Vec::new, |row| {
                let (from, to) = (row.deal.from, row.deal.to);
                waypoint::deal_stops((from, &row.from), (to, &row.to))
            }),
            Listing::Favorites => waypoint::favorite_stops(self.favorites.iter()),
        }
    }

    /// Whether the view takes the key `code`: all but `a` on the page (ADR 0030), and `g` there
    /// (ADR 0032).
    fn takes(&self, code: KeyCode) -> bool {
        match code {
            KeyCode::Char('a') => self.offers_found,
            KeyCode::Char('g') => self.offers_waypoints,
            _ => true,
        }
    }

    /// The waypoints are being set, which `text` says.
    // The page sets none.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn waypoints_started(&mut self, text: String) {
        self.waypointing = true;
        self.say(text);
    }

    /// The waypoints are no longer being set, with what to say, if anything.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn waypoints_ended(&mut self, said: Option<Said>) {
        self.waypointing = false;
        match said {
            Some(Said {
                text,
                problem: true,
            }) => self.complain(text),
            Some(Said { text, .. }) => self.say(text),
            None => {}
        }
    }

    /// Whether the waypoints are being set.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn is_waypointing(&self) -> bool {
        self.waypointing
    }

    /// Opens the character dialog (ADR 0032).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn open_characters(&mut self, dialog: Dialog) {
        self.dialog = Some(dialog);
        self.open(Overlay::Characters);
    }

    /// The jumps of the character at `at` in the dialog are known, or why not.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn pilot_jumps(&mut self, at: usize, jumps: Known<Jumps>) {
        if let Some(pilot) = self.dialog.as_mut().and_then(|it| it.pilots.get_mut(at)) {
            pilot.jumps = jumps;
        }
    }

    /// Whether the character at `at` in the dialog is in game is known, or why not.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn pilot_online(&mut self, at: usize, online: Known<bool>) {
        if let Some(pilot) = self.dialog.as_mut().and_then(|it| it.pilots.get_mut(at)) {
            pilot.online = online;
        }
    }

    fn close_characters(&mut self) {
        self.dialog = None;
        self.overlay = Overlay::None;
    }

    /// Keys of the character dialog: Up and Down select; `g` or Enter sets the route for a
    /// character in game, or one whose status could not be read, and closes the dialog, and asks
    /// ESI again of one that it said is not in game; `G` sets the route whatever ESI says, and
    /// keeps the dialog open; Esc closes it, and sends nothing.
    fn characters_key(&mut self, code: KeyCode) -> Action {
        let Some(dialog) = &self.dialog else {
            self.overlay = Overlay::None;
            return Action::None;
        };
        let at = dialog.selected;
        let sends = matches!(code, KeyCode::Char('g') | KeyCode::Enter);
        // What closes the dialog falls through to the end.
        let closing = match (code, dialog.pilots.get(at)) {
            (KeyCode::Esc, _) | (_, None) => Action::CloseCharacters,
            (_, Some(pilot)) if sends && pilot.away() => return Action::AskAgain(at),
            (_, Some(pilot)) if sends && pilot.online == Known::Asking => {
                let text = format!(
                    "Still asking ESI whether {} is in game. G sets the route anyway",
                    pilot.name
                );
                self.complain(text);
                return Action::None;
            }
            _ if (sends || code == KeyCode::Char('G')) && self.waypointing => {
                self.complain("The waypoints are being set. Esc stops it");
                return Action::None;
            }
            (KeyCode::Char('G'), _) => return Action::Route { at, anyway: true },
            _ if sends => Action::Route { at, anyway: false },
            _ => {
                let last = dialog.pilots.len().saturating_sub(1);
                let page = self.layout.popup.1.max(1);
                if let Some(to) = moved(code, at, last, page, true)
                    && let Some(dialog) = &mut self.dialog
                {
                    dialog.selected = to;
                }
                return Action::None;
            }
        };
        self.close_characters();
        closing
    }

    /// Whether a job that fetches runs with the list on screen.
    fn is_fetching(&self) -> bool {
        matches!(self.job, Some(Job::Recheck | Job::Interest | Job::Favorite))
    }

    fn busy(&self) -> &'static str {
        match self.job {
            Some(Job::Recheck) => "A re-check is running. Esc stops it",
            Some(Job::Interest) => "The items of interest are being fetched. Esc stops it",
            Some(Job::Favorite) => "The books of a favorite are being fetched. Esc stops it",
            _ => "A search is running",
        }
    }

    fn open(&mut self, overlay: Overlay) {
        self.overlay = overlay;
        self.popup_scroll = 0;
    }

    /// Opens the window of the selected deal's order, unless its figures are known not to hold.
    /// A favorite that is gone, or has no deal in memory, has none to order.
    fn open_order(&mut self) {
        let gone = self
            .selected_favorite()
            .is_some_and(|favorite| favorite.gone);
        let refusal = match self.selected_row() {
            None => Some("There is no deal to order".to_string()),
            Some(_) if gone => Some(
                "Not exported: the last search found it gone, and its figures are from before"
                    .to_string(),
            ),
            Some(row) if !row.has_deal() => Some(
                "No deal between these two stations is in memory. r fetches what it lacks"
                    .to_string(),
            ),
            Some(row) => order::refusal(row),
        };
        match refusal {
            None => self.open(Overlay::Order(None)),
            Some(why) => self.complain(why),
        }
    }

    fn open_form(&mut self, kind: FormKind) {
        self.form = Some(Form::new(kind, &self.settings));
    }

    fn move_key(&mut self, code: KeyCode) {
        let (position, last, page) = match self.focus {
            Pane::Deals => (
                self.selected,
                self.count().saturating_sub(1),
                self.layout.table,
            ),
            Pane::Details => {
                let (rows, visible) = self.layout.details;
                (self.detail_scroll, rows.saturating_sub(visible), visible)
            }
        };
        let Some(to) = moved(code, position, last, page.max(1), true) else {
            return;
        };
        match self.focus {
            Pane::Deals => self.select(to),
            Pane::Details => self.detail_scroll = to,
        }
    }

    fn select(&mut self, position: usize) {
        if position != self.selected {
            self.detail_scroll = 0;
        }
        self.selected = position;
    }

    /// Goes to the next match, `by` rows on, or the one before with a row less than there are.
    fn look_on(&mut self, by: usize) {
        if self.find.is_empty() {
            self.complain("Nothing to look for. / asks for it");
            return;
        }
        let count = self.count().max(1);
        self.look((self.selected + by) % count, by == 1);
    }

    /// Selects the first match from `start` on, or backwards from it, going round at the end.
    fn look(&mut self, start: usize, forwards: bool) {
        if self.find.is_empty() {
            return;
        }
        let count = self.count();
        let matching: Vec<usize> = (0..count)
            .filter(|&position| {
                self.row_at(position)
                    .is_some_and(|row| row.matches(&self.find))
            })
            .collect();
        let found = match forwards {
            true => matching
                .iter()
                .find(|position| **position >= start)
                .or(matching.first()),
            false => matching
                .iter()
                .rev()
                .find(|position| **position <= start)
                .or(matching.last()),
        };
        match found.copied() {
            Some(position) => {
                let number = matching.iter().filter(|at| **at <= position).count();
                let text = format!("Match {number} of {} for '{}'", matching.len(), self.find);
                self.select(position);
                self.say(text);
            }
            None => self.complain(format!("No deal has '{}' in a name", self.find)),
        }
    }
}

/// Edits `text` as a line of at most `most` characters: a character is added, Backspace takes one
/// off, and Ctrl-U clears it. Any other key does nothing. Says whether the text changed.
fn edit_line(code: KeyCode, control: bool, text: &mut String, most: usize) -> bool {
    match code {
        KeyCode::Backspace => text.pop().is_some(),
        KeyCode::Char('u') if control => {
            let had = !text.is_empty();
            text.clear();
            had
        }
        KeyCode::Char(letter) if !control && text.chars().count() < most => {
            text.push(letter);
            true
        }
        _ => false,
    }
}

/// Where a key moves a position in a pane or a window that has `last` as its last, and `page` rows
/// to a page: one up or down, a page, and with `ends` to the first or the last. `None` for any
/// other key.
fn moved(code: KeyCode, at: usize, last: usize, page: usize, ends: bool) -> Option<usize> {
    let to = match code {
        KeyCode::Down | KeyCode::Char('j') => at.saturating_add(1),
        KeyCode::Up | KeyCode::Char('k') => at.saturating_sub(1),
        KeyCode::PageDown => at.saturating_add(page),
        KeyCode::PageUp => at.saturating_sub(page),
        KeyCode::Home if ends => 0,
        KeyCode::End if ends => last,
        _ => return None,
    };
    Some(to.min(last))
}

/// The locations of a favorite's two stations.
fn pair_of(favorite: &Favorite) -> (i64, i64) {
    (favorite.from.location, favorite.to.location)
}

/// The sort after the one that is set.
fn next_sort(settings: &Settings) -> SortKey {
    let sort = settings
        .get(Field::Sort)
        .and_then(|text| SortKey::parse(text).ok())
        .unwrap_or_default();
    let at = SortKey::ALL.iter().position(|key| *key == sort);
    SortKey::ALL[(at.unwrap_or(0) + 1) % SortKey::ALL.len()]
}

// Native only: crossterm's key types.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
