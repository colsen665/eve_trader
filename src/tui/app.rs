//! The state of the view, and what keys and events do to it. Nothing here draws, fetches, or reads
//! the clock.

use super::form::{Form, FormKind};
use super::keys::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use super::order;
use super::row::{Results, Row};
use crate::deals::SortKey;
use crate::engine::Step;
use crate::market::fetch::Progress;
use crate::market::outage::Unavailable;
use crate::options::{Field, Settings};
use std::collections::VecDeque;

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
}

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
    /// The text last searched for.
    pub find: String,
    pub log: VecDeque<String>,
    /// The form a running scan was started from, to return to when it is stopped or fails.
    applied_form: Option<Form>,
}

impl App {
    pub fn new(settings: Settings) -> Self {
        Self {
            form: Some(Form::new(FormKind::Filters, &settings)),
            settings,
            ..Self::default()
        }
    }

    /// Takes in how the last frame was laid out.
    pub fn set_layout(&mut self, layout: Layout) {
        let most = |(rows, visible): (usize, usize)| rows.saturating_sub(visible);
        self.detail_scroll = self.detail_scroll.min(most(layout.details));
        self.popup_scroll = self.popup_scroll.min(most(layout.popup));
        self.layout = layout;
    }

    fn say(&mut self, text: impl Into<String>) {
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

    fn rows(&self) -> &[Row] {
        self.results.as_ref().map_or(&[], |results| &results.rows)
    }

    /// The row at a position of the table, which `S` turns round.
    pub fn row_at(&self, position: usize) -> Option<&Row> {
        self.rows().get(self.index(position)?)
    }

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

    /// The place of the selected deal in the list, best first.
    pub fn selected_index(&self) -> Option<usize> {
        self.index(self.selected)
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
            Job::Recheck | Job::Interest => self.rechecking = (0, parts),
            Job::Search => {}
        }
        if job != Job::Recheck {
            self.form = None;
        }
        self.overlay = Overlay::None;
        self.job = Some(job);
        self.status = match job {
            Job::Search | Job::Recheck | Job::Interest => Some((title, false)),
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
        self.selected = 0;
        self.detail_scroll = 0;
        let status = self.without_order(status);
        self.say(status);
    }

    pub fn rechecked(&mut self, index: usize, row: Row, status: String, problem: bool) {
        self.job = None;
        self.detail_scroll = 0;
        let status = match self.selected_index() == Some(index) {
            true => self.without_order(status),
            false => status,
        };
        self.status = Some((status, problem));
        if let Some(results) = &mut self.results
            && let Some(slot) = results.rows.get_mut(index)
        {
            *slot = row;
        }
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
    #[cfg(any(test, target_arch = "wasm32"))]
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
        let Some(form) = &mut self.form else {
            return Action::None;
        };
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
            KeyCode::Char(letter) if !control => form.type_char(letter),
            _ => {}
        }
        Action::None
    }

    fn popup_key(&mut self, code: KeyCode) {
        let (rows, visible) = self.layout.popup;
        match code {
            KeyCode::Down | KeyCode::Char('j') => self.popup_scroll += 1,
            KeyCode::Up | KeyCode::Char('k') => {
                self.popup_scroll = self.popup_scroll.saturating_sub(1);
            }
            KeyCode::PageDown => self.popup_scroll += visible,
            KeyCode::PageUp => self.popup_scroll = self.popup_scroll.saturating_sub(visible),
            _ => self.overlay = Overlay::None,
        }
        self.popup_scroll = self.popup_scroll.min(rows.saturating_sub(visible));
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
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Char('u') if control => text.clear(),
            KeyCode::Char(letter) if !control => text.push(letter),
            _ => {}
        }
        self.overlay = Overlay::Find(text);
        Action::None
    }

    fn table_key(&mut self, code: KeyCode) -> Action {
        self.status = None;
        if self.results.is_none() {
            return match code {
                KeyCode::Char('q') => Action::Quit,
                _ => Action::None,
            };
        }
        match code {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Char('?') => self.open(Overlay::Help),
            KeyCode::Char('w') => self.open(Overlay::Warnings),
            KeyCode::Char('e') => self.open_order(),
            KeyCode::Char('/') => self.open(Overlay::Find(String::new())),
            KeyCode::Char('n') => self.look_on(1),
            KeyCode::Char('N') => self.look_on(self.rows().len().saturating_sub(1)),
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
            KeyCode::Char('f' | 'v' | 'u' | 'r' | 'b' | 'i') if self.job.is_some() => {
                self.complain(self.busy());
            }
            KeyCode::Char('s' | 'F') if self.is_fetching() => {
                self.complain(self.busy());
            }
            KeyCode::Char('f') => self.open_form(FormKind::Filters),
            KeyCode::Char('v') => self.open_form(FormKind::Display),
            KeyCode::Char('u') => return Action::Scan,
            KeyCode::Char('r') if self.selected_row().is_some() => return Action::Recheck,
            // With no deal selected it still restores the places from before the last `b`.
            KeyCode::Char('b') => return Action::Both,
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

    /// Whether a job that fetches runs with the list on screen.
    fn is_fetching(&self) -> bool {
        matches!(self.job, Some(Job::Recheck | Job::Interest))
    }

    fn busy(&self) -> &'static str {
        match self.job {
            Some(Job::Recheck) => "A re-check is running. Esc stops it",
            Some(Job::Interest) => "The items of interest are being fetched. Esc stops it",
            _ => "A search is running",
        }
    }

    fn open(&mut self, overlay: Overlay) {
        self.overlay = overlay;
        self.popup_scroll = 0;
    }

    /// Opens the window of the selected deal's order, unless its figures are known not to hold.
    fn open_order(&mut self) {
        match self.selected_row().map(order::refusal) {
            Some(None) => self.open(Overlay::Order(None)),
            Some(Some(why)) => self.complain(why),
            None => self.complain("There is no deal to order"),
        }
    }

    fn open_form(&mut self, kind: FormKind) {
        self.form = Some(Form::new(kind, &self.settings));
    }

    fn move_key(&mut self, code: KeyCode) {
        let (down, up) = (
            |at: usize, by: usize| at.saturating_add(by),
            |at: usize, by: usize| at.saturating_sub(by),
        );
        let (position, last, page) = match self.focus {
            Pane::Deals => (
                self.selected,
                self.rows().len().saturating_sub(1),
                self.layout.table,
            ),
            Pane::Details => {
                let (rows, visible) = self.layout.details;
                (self.detail_scroll, rows.saturating_sub(visible), visible)
            }
        };
        let page = page.max(1);
        let moved = match code {
            KeyCode::Down | KeyCode::Char('j') => down(position, 1),
            KeyCode::Up | KeyCode::Char('k') => up(position, 1),
            KeyCode::PageDown => down(position, page),
            KeyCode::PageUp => up(position, page),
            KeyCode::Home => 0,
            KeyCode::End => last,
            _ => return,
        }
        .min(last);
        match self.focus {
            Pane::Deals => self.select(moved),
            Pane::Details => self.detail_scroll = moved,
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
        let count = self.rows().len().max(1);
        self.look((self.selected + by) % count, by == 1);
    }

    /// Selects the first match from `start` on, or backwards from it, going round at the end.
    fn look(&mut self, start: usize, forwards: bool) {
        if self.find.is_empty() {
            return;
        }
        let count = self.rows().len();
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
