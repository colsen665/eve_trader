//! What the view does outside of itself: it fetches, searches, and keeps settings. Each job is a
//! task with a number, and what an older one still reports is ignored.

use super::app::{Action, App, Job};
use super::form::FormKind;
use super::row::{Results, Row, State};
use crate::engine::{Engine, Loaded, Plan, Refreshed, Step, blocking, spent_text};
use crate::esi::markets::orders_path;
use crate::esi::{Budget, ErrorLimit, Freshness, Spent, unix_now};
use crate::format::{format_number, short};
use crate::interest::{self, Refresh};
use crate::market::outage::Unavailable;
use crate::market::query::Place;
use crate::options::{Field, Mistake, Options, Settings};
use crate::rt::{self, MaybeSend, Task, clock::Instant};
use crate::saved;
use crate::text_store::SharedTextStore;
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

/// Why settings are not used.
enum Refused {
    /// What in them cannot be read.
    Mistakes(Vec<Mistake>),
    /// What they ask for cannot be planned.
    Plan(String),
}

/// The first mistake of settings, as a line for the footer.
fn first_mistake(mistakes: &[Mistake]) -> String {
    mistakes.first().map_or(String::new(), Mistake::with_option)
}

/// The From and To that `b` set, and those it replaced, as the settings hold them. A second `b`
/// puts the earlier ones back while the settings still hold what it set (ADR 0028).
#[derive(Debug, Clone, PartialEq, Eq)]
struct BothWays {
    from: String,
    to: String,
    before_from: Option<String>,
    before_to: Option<String>,
}

impl BothWays {
    /// What `b` sets for a deal from `source` to `destination`, written as `Place::text` writes.
    fn new(settings: &Settings, source: &str, destination: &str) -> Self {
        Self {
            from: format!("{destination}, {source}"),
            to: format!("{source}, {destination}"),
            before_from: settings.get(Field::From).map(str::to_string),
            before_to: settings.get(Field::To).map(str::to_string),
        }
    }

    /// Whether the settings still have the From and To that `b` set.
    fn holds(&self, settings: &Settings) -> bool {
        settings.get(Field::From) == Some(self.from.as_str())
            && settings.get(Field::To) == Some(self.to.as_str())
    }

    /// The settings with From and To as `b` sets them.
    fn applied(&self, settings: &Settings) -> Settings {
        let mut settings = settings.clone();
        settings.set(Field::From, Some(&self.from));
        settings.set(Field::To, Some(&self.to));
        settings
    }

    /// The settings with From and To as they were before `b`.
    fn undone(&self, settings: &Settings) -> Settings {
        let mut settings = settings.clone();
        settings.set(Field::From, self.before_from.as_deref());
        settings.set(Field::To, self.before_to.as_deref());
        settings
    }
}

/// What a scan that is running makes current when its results arrive, and not before: it can be
/// stopped or fail, and then nothing of it is kept.
struct Pending {
    /// What `b` remembers then.
    both: Option<BothWays>,
}

/// What was fetched, which jobs search and change in turn.
type Data = Arc<RwLock<Loaded>>;

pub(super) enum Event {
    Log(String),
    Step(Step),
    /// A scan is in.
    Loaded(Data),
    /// A search is done, with what to say about it.
    Found(Box<Results>, String),
    /// Station names were fetched, or could not be, with why.
    Named(Option<String>),
    /// How many listings of a re-check are in.
    Listings(usize),
    Rechecked {
        index: usize,
        row: Box<Row>,
        said: String,
        problem: bool,
    },
    Failed(String),
    /// ESI answered none of the job's first requests, so it stopped (ADR 0026).
    Unavailable(Unavailable),
}

pub(super) struct Message {
    /// The job it is from. `None` for what belongs to none.
    pub run: Option<u64>,
    pub event: Event,
}

/// Where a job reports to.
#[derive(Clone)]
struct Reporter {
    run: u64,
    sender: UnboundedSender<Message>,
}

impl Reporter {
    /// Nobody listens any more when the view has ended.
    fn send(&self, event: Event) {
        let _ = self.sender.send(Message {
            run: Some(self.run),
            event,
        });
    }

    /// Logs what the order requests of `job` cost since `before`, by ESI's count.
    fn spent(&self, engine: &Engine, before: Spent, job: &str) {
        let spent = engine.order_tokens().since(before);
        self.send(Event::Log(spent_text(job, spent)));
    }
}

pub(super) struct Session {
    pub engine: Arc<Engine>,
    /// Where settings are kept.
    settings: SharedTextStore,
    sender: UnboundedSender<Message>,
    run: u64,
    task: Option<Task>,
    /// What the deals on screen were found in.
    data: Option<Data>,
    /// What a scan fetched whose deals are not on screen yet.
    incoming: Option<Data>,
    /// Whether station names are being fetched, and whether a list that came since may lack others.
    /// It goes on beside the jobs, whatever they do.
    naming: bool,
    naming_again: bool,
    /// What the last `b` set and replaced. It is kept for the session only.
    both: Option<BothWays>,
    /// The scan that is running, with what it changes once its results are on screen. Those results
    /// are for the settings it was started with, and those are saved then.
    pending: Option<Pending>,
}

impl Session {
    /// A session that keeps settings in the file under the directory `config`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(
        engine: Arc<Engine>,
        config: std::path::PathBuf,
        sender: UnboundedSender<Message>,
    ) -> Self {
        let store = Arc::new(crate::text_store::FileStore::new(config));
        Self::with_store(engine, store, sender)
    }

    /// A session that keeps settings in `settings`.
    pub fn with_store(
        engine: Arc<Engine>,
        settings: SharedTextStore,
        sender: UnboundedSender<Message>,
    ) -> Self {
        Self {
            engine,
            settings,
            sender,
            run: 0,
            task: None,
            data: None,
            incoming: None,
            naming: false,
            naming_again: false,
            both: None,
            pending: None,
        }
    }

    /// What is left of the group that order requests belong to.
    pub fn orders_budget(&self) -> Option<Budget> {
        self.engine.client.budget_of(&orders_path(0))
    }

    /// What the order requests said of ESI's older error limit.
    pub fn orders_error_limit(&self) -> ErrorLimit {
        self.engine.client.error_limit_of(&orders_path(0))
    }

    /// Stops the job that is running. What it has already sent is ignored.
    pub fn stop(&mut self) {
        self.run += 1;
        self.incoming = None;
        self.pending = None;
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    /// Starts a job in place of the one that is running.
    fn start<F>(&mut self, job: impl FnOnce(Reporter) -> F)
    where
        F: Future<Output = ()> + MaybeSend + 'static,
    {
        self.stop();
        let reporter = Reporter {
            run: self.run,
            sender: self.sender.clone(),
        };
        self.task = Some(rt::spawn(job(reporter)));
    }

    /// Passes on what jobs reported.
    pub fn receive(&mut self, app: &mut App, receiver: &mut UnboundedReceiver<Message>) {
        while let Ok(message) = receiver.try_recv() {
            if message.run.is_some_and(|run| run != self.run) {
                continue;
            }
            match message.event {
                Event::Log(line) => app.push_log(line),
                Event::Step(step) => app.on_step(step),
                Event::Loaded(data) => self.incoming = Some(data),
                Event::Found(results, said) => {
                    // Only now, so the deals on screen never go with orders they are not from.
                    self.data = self.incoming.take().or(self.data.take());
                    app.finished(*results, said);
                    if let Some(pending) = self.pending.take() {
                        self.both = pending.both;
                        self.remember(app);
                    }
                    // Names can have arrived since it was found.
                    self.rename(app);
                    self.fetch_names(app);
                }
                Event::Named(failed) => self.named(app, failed),
                Event::Listings(done) => app.rechecking.0 = done,
                Event::Rechecked {
                    index,
                    row,
                    said,
                    problem,
                } => {
                    app.rechecked(index, *row, said, problem);
                    // Its row is from before the re-check, and names can have arrived since.
                    self.rename(app);
                }
                Event::Failed(why) => {
                    self.pending = None;
                    app.stopped(why, true);
                }
                Event::Unavailable(unavailable) => {
                    self.pending = None;
                    app.unavailable(&unavailable);
                }
            }
        }
    }

    fn rename(&self, app: &mut App) {
        if let Some(results) = &mut app.results {
            results.rename(&self.engine);
        }
    }

    /// Fetches the names that the list lacks, after the fetch that is running.
    fn fetch_names(&mut self, app: &App) {
        let deals = app.results.as_ref().map_or(Vec::new(), Results::deals);
        if !self.engine.lacks_names(&deals) {
            return;
        }
        if self.naming {
            self.naming_again = true;
            return;
        }
        self.naming = true;
        let (engine, sender) = (self.engine.clone(), self.sender.clone());
        // It runs on beside the jobs, so it is not stopped with them.
        drop(rt::spawn(async move {
            let failed = engine.fetch_names(&deals).await.err();
            let _ = sender.send(Message {
                run: None,
                event: Event::Named(failed.map(|error| error.to_string())),
            });
        }));
    }

    /// Only names change, in whatever list is on screen by now.
    fn named(&mut self, app: &mut App, failed: Option<String>) {
        self.naming = false;
        self.rename(app);
        if std::mem::take(&mut self.naming_again) {
            self.fetch_names(app);
        } else if let Some(error) = failed
            && let Some(results) = &mut app.results
            && self.engine.lacks_names(&results.deals())
        {
            let warning = format!("station names could not be fetched: {error}");
            results.warnings.push(warning);
        }
    }

    pub fn perform(&mut self, app: &mut App, action: Action) {
        match action {
            Action::None | Action::Quit | Action::Send | Action::SendName(_) => {}
            Action::Apply => self.apply(app),
            Action::Scan => self.rescan(app),
            Action::Search => self.search(app),
            Action::Recheck => self.recheck(app),
            Action::Interest => self.interest(app),
            Action::Both => self.both_ways(app),
            Action::Cancel => {
                self.stop();
                app.stopped("Stopped".to_string(), false);
            }
        }
    }

    /// Uses what the open form holds. Nothing runs while something in it is wrong.
    fn apply(&mut self, app: &mut App) {
        let Some(form) = &mut app.form else { return };
        let settings = form.settings(&app.settings);
        let (options, plan) = match self.prepare(&settings) {
            Ok(prepared) => prepared,
            Err(Refused::Mistakes(mistakes)) => return form.set_mistakes(mistakes),
            Err(Refused::Plan(why)) => {
                form.note = Some(why);
                return;
            }
        };
        // Only the filters form scans.
        let scan = (form.kind == FormKind::Filters).then_some(Freshness::Cached);
        let both = self.both.clone();
        if !self.proceed(app, settings, options, plan, scan, both) {
            app.complain("There is nothing in memory to search. f asks for filters");
        }
    }

    /// `b`: sets From and To to the selected deal's two systems, each way, or puts back those from
    /// before the last `b` while the settings still hold what it set (ADR 0028). Where the new
    /// settings cannot be used, the filters stay as they were.
    fn both_ways(&mut self, app: &mut App) {
        let Some((settings, both)) = self.both_settings(app) else {
            return;
        };
        match self.prepare(&settings) {
            Ok((options, plan)) => {
                let scan = Some(Freshness::Cached);
                self.proceed(app, settings, options, plan, scan, both);
            }
            Err(Refused::Mistakes(mistakes)) => app.complain(first_mistake(&mistakes)),
            Err(Refused::Plan(why)) => app.complain(why),
        }
    }

    /// The settings `b` asks for, with what to remember of them: those with the earlier places put
    /// back, or those with the selected deal's two systems. `None` where there is nothing to do.
    fn both_settings(&self, app: &mut App) -> Option<(Settings, Option<BothWays>)> {
        if let Some(both) = self.both.as_ref().filter(|both| both.holds(&app.settings)) {
            return Some((both.undone(&app.settings), None));
        }
        let statics = &self.engine.statics;
        let name = |system| Place::System(system).text(statics);
        let (source, destination) = app
            .selected_row()
            .map(|row| (name(row.deal.from.system), name(row.deal.to.system)))?;
        let (Some(source), Some(destination)) = (source, destination) else {
            app.complain("A system of the deal has no name to search for");
            return None;
        };
        let both = BothWays::new(&app.settings, &source, &destination);
        Some((both.applied(&app.settings), Some(both)))
    }

    /// Reads the settings and plans what they ask for.
    fn prepare(&self, settings: &Settings) -> Result<(Options, Plan), Refused> {
        let options =
            Options::parse(settings, &self.engine.statics, true).map_err(Refused::Mistakes)?;
        let plan = self.plan(&options).map_err(Refused::Plan)?;
        Ok((options, plan))
    }

    /// Takes the settings in. The same places as in memory are searched there, and the settings
    /// are saved and `both` is kept at once. Other places are scanned, with `scan` as the freshness
    /// (ADR 0021), and the settings are saved and `both` is kept when the results arrive, so that a
    /// scan that is stopped or fails leaves them as they were. Returns false where the places are
    /// not in memory and `scan` is `None`, having started nothing but saved the settings.
    fn proceed(
        &mut self,
        app: &mut App,
        settings: Settings,
        options: Options,
        plan: Plan,
        scan: Option<Freshness>,
        both: Option<BothWays>,
    ) -> bool {
        app.settings = settings;
        match (self.in_memory(&options), scan) {
            // The same places are asked for, so what is in memory answers.
            (Some(data), _) => {
                self.both = both;
                self.remember(app);
                self.search_in(app, data, options);
            }
            (None, Some(freshness)) => {
                self.scan(app, options, plan, freshness);
                // After the start, which clears what an earlier job left.
                self.pending = Some(Pending { both });
            }
            (None, None) => {
                self.remember(app);
                return false;
            }
        }
        true
    }

    fn plan(&self, options: &Options) -> Result<Plan, String> {
        let with_asks = options.params.bids.needs_asks();
        self.engine.plan(&options.query, with_asks)
    }

    fn in_memory(&self, options: &Options) -> Option<Data> {
        let data = self.data.as_ref()?;
        let same = data.read().unwrap().query == options.query;
        same.then(|| data.clone())
    }

    /// Keeps the settings for next time. A failure costs only that.
    fn remember(&self, app: &mut App) {
        if let Err(error) = saved::save_to(&*self.settings, &app.settings) {
            app.push_log(format!("The settings could not be saved: {error}"));
        }
    }

    /// Fetches everything again, with the settings of what is on screen.
    fn rescan(&mut self, app: &mut App) {
        let Some(options) = app.results.as_ref().map(|results| results.options.clone()) else {
            return;
        };
        match self.plan(&options) {
            Ok(plan) => self.scan(app, options, plan, Freshness::Revalidate),
            Err(why) => app.complain(why),
        }
    }

    fn scan(&mut self, app: &mut App, options: Options, plan: Plan, freshness: Freshness) {
        let title = format!("Scanning {}", books(plan.books.len()));
        app.started(Job::Scan, title, plan.books.len());
        let (engine, settings) = (self.engine.clone(), app.settings.clone());
        self.start(|reporter| async move {
            let report = reporter.clone();
            let before = engine.order_tokens();
            let loaded = engine
                .load(options.query.clone(), plan, freshness, |step| {
                    report.send(Event::Step(step));
                })
                .await;
            reporter.spent(&engine, before, "the scan");
            let loaded = match loaded {
                Ok(loaded) => loaded,
                Err(unavailable) => return reporter.send(Event::Unavailable(unavailable)),
            };
            if let Some(why) = nothing_fetched(&loaded) {
                reporter.send(Event::Failed(why));
                return;
            }
            let data = Arc::new(RwLock::new(loaded));
            reporter.send(Event::Loaded(data.clone()));
            // A scan that is stopped before this point scores nothing (ADR 0015).
            let (worker, held) = (engine.clone(), data.clone());
            let (scored, problem) = blocking(move || {
                let loaded = held.read().unwrap();
                worker.rescore(&loaded, &options.params, unix_now())
            })
            .await;
            reporter.send(Event::Log(scored.clone()));
            let notes = match problem {
                true => vec![scored],
                false => Vec::new(),
            };
            search_with(engine, data, settings, options, reporter, "", notes).await;
        });
    }

    /// Fetches the items of interest for the hold on screen into what is in memory, and searches it
    /// again (ADR 0015).
    fn interest(&mut self, app: &mut App) {
        let (Some(data), Some(results)) = (self.data.clone(), &app.results) else {
            return;
        };
        let (options, settings) = (results.options.clone(), results.settings.clone());
        let cargo = options.params.limits.cargo;
        let (refresh, count) = {
            let loaded = data.read().unwrap();
            self.engine
                .refresh_plan(&loaded, &options.params, unix_now())
        };
        let holds = interest::class_text(interest::class(cargo));
        if count == 0 {
            app.complain(format!(
                "No items of interest are known for holds of {holds}. A scan (u) scores them"
            ));
            return;
        }
        if refresh.is_empty() {
            app.complain(format!(
                "None of the {count} items of interest for holds of {holds} paid in the regions \
                 in memory"
            ));
            return;
        }
        let requests = refresh.requests();
        let title = format!(
            "Fetching {} items of interest with {requests} requests, about {} tokens",
            refresh.items,
            2 * requests
        );
        app.started(Job::Interest, title, requests);
        let engine = self.engine.clone();
        self.start(|reporter| async move {
            let report = reporter.clone();
            let on = |done| report.send(Event::Listings(done));
            let before = engine.order_tokens();
            let found = engine
                .refresh(&data, &refresh, Freshness::Revalidate, on)
                .await;
            reporter.spent(&engine, before, "the refresh of the items of interest");
            let found = match found {
                Ok(found) => found,
                Err(unavailable) => return reporter.send(Event::Unavailable(unavailable)),
            };
            for problem in &found.problems {
                reporter.send(Event::Log(problem.clone()));
            }
            let said = said_of_refresh(&refresh, &found);
            search(engine, data, settings, options, reporter, &said).await;
        });
    }

    /// Searches what is in memory with the settings of the view.
    fn search(&mut self, app: &mut App) {
        match Options::parse(&app.settings, &self.engine.statics, true) {
            Ok(options) => {
                self.remember(app);
                match self.in_memory(&options) {
                    Some(data) => self.search_in(app, data, options),
                    None => app.complain("There is nothing in memory to search"),
                }
            }
            Err(mistakes) => app.complain(first_mistake(&mistakes)),
        }
    }

    /// Searches `data`, after fetching the books that are needed and not in it.
    fn search_in(&mut self, app: &mut App, data: Data, options: Options) {
        let with_asks = options.params.bids.needs_asks();
        let missing = self.engine.missing(&data.read().unwrap(), with_asks);
        let (engine, settings) = (self.engine.clone(), app.settings.clone());
        if missing.is_empty() {
            app.started(Job::Search, "Searching".to_string(), 0);
            self.start(|reporter| async move {
                let said = "Nothing was fetched";
                search(engine, data, settings, options, reporter, said).await;
            });
            return;
        }
        let title = format!(
            "Fetching {} that the filters need and that are not in memory",
            books(missing.len())
        );
        let said = format!("Fetched {}", books(missing.len()));
        app.started(Job::Extend, title, missing.len());
        self.start(|reporter| async move {
            let report = reporter.clone();
            let on = |step| report.send(Event::Step(step));
            let before = engine.order_tokens();
            let extended = engine.extend(&data, &missing, on).await;
            reporter.spent(&engine, before, "the fetch of the books the filters need");
            if let Err(unavailable) = extended {
                return reporter.send(Event::Unavailable(unavailable));
            }
            search(engine, data, settings, options, reporter, &said).await;
        });
    }

    fn recheck(&mut self, app: &mut App) {
        let (Some(index), Some(data)) = (app.selected_index(), self.data.clone()) else {
            return;
        };
        let Some(results) = &app.results else { return };
        let (options, row) = (results.options.clone(), results.rows[index].clone());
        let listings = self.engine.listings(&row.deal, &options.params).len();
        let items = row.deal.lines.len();
        let title = format!(
            "Re-checking {items} items with {listings} requests, about {} tokens",
            2 * listings
        );
        app.started(Job::Recheck, title, listings);
        let engine = self.engine.clone();
        self.start(|reporter| async move {
            let on = |done| reporter.send(Event::Listings(done));
            let before = engine.order_tokens();
            let found = engine.recheck(&data, &options.params, &row.deal, on).await;
            reporter.spent(&engine, before, "the re-check");
            let found = match found {
                Ok(found) => found,
                Err(unavailable) => return reporter.send(Event::Unavailable(unavailable)),
            };
            let row = row.rechecked(found, &options, &engine, unix_now());
            let (said, problem) = said_of(&row, items);
            reporter.send(Event::Rechecked {
                index,
                row: Box::new(row),
                said,
                problem,
            });
        });
    }
}

fn books(count: usize) -> String {
    match count {
        1 => "1 region book".to_string(),
        count => format!("{count} region books"),
    }
}

/// Why a scan that fetched nothing at all failed.
fn nothing_fetched(loaded: &Loaded) -> Option<String> {
    if !loaded.books.iter().all(|book| book.is_missing()) {
        return None;
    }
    let (_, error) = loaded.books.first()?.failed.first()?;
    Some(format!("Nothing could be fetched: {error}"))
}

/// What to say about a refresh of the items of interest.
fn said_of_refresh(refresh: &Refresh, found: &Refreshed) -> String {
    // An item counts as refreshed when everything of it was replaced (ADR 0021).
    let in_full = match found.in_full == refresh.items {
        true => String::new(),
        false => format!(", {} of them in full", found.in_full),
    };
    let mut text = format!(
        "Fetched {} of interest{in_full}: {} and {}",
        plural(refresh.items, "item"),
        plural(found.listings, "listing"),
        books(found.books)
    );
    if refresh.elsewhere > 0 {
        text.push_str(&format!(
            ". {} paid outside the regions in memory",
            refresh.elsewhere
        ));
    }
    if !found.problems.is_empty() {
        text.push_str(&format!(
            ". {} could not be replaced, see w",
            found.problems.len()
        ));
    }
    text
}

/// Searches and reports what is found, with the names that are known.
async fn search(
    engine: Arc<Engine>,
    data: Data,
    settings: Settings,
    options: Options,
    reporter: Reporter,
    said: &str,
) {
    search_with(engine, data, settings, options, reporter, said, Vec::new()).await;
}

/// Searches and reports what is found, with `notes` among the warnings.
async fn search_with(
    engine: Arc<Engine>,
    data: Data,
    settings: Settings,
    options: Options,
    reporter: Reporter,
    said: &str,
    notes: Vec<String>,
) {
    let started = Instant::now();
    let (worker, held) = (engine.clone(), data.clone());
    let results = blocking(move || {
        let names = worker.names.lock().unwrap();
        let loaded = held.read().unwrap();
        let mut results = Results::find(&worker, &loaded, &names, &settings, &options, unix_now());
        results.warnings.extend(notes);
        results
    })
    .await;
    let mut line = format!(
        "{} pairs could be profitable, {} filled, in {:.2} s",
        format_number(results.pairs as f64, 0),
        format_number(results.filled as f64, 0),
        started.elapsed().as_secs_f64()
    );
    if !said.is_empty() {
        line = format!("{said}. {line}");
    }
    reporter.send(Event::Found(Box::new(results), line));
}

/// What to say about a re-check, and whether it is a problem.
fn said_of(row: &Row, items: usize) -> (String, bool) {
    let Some(checked) = &row.checked else {
        return (String::new(), false);
    };
    let profit = checked.after.map_or(String::new(), |after| {
        format!(
            ", profit {} to {}",
            short(checked.before[0]),
            short(after[0])
        )
    });
    // How many of its items were re-checked, when that is not all of them (ADR 0021).
    let (whole, of) = checked.items;
    let done = match whole == of {
        true => "Re-checked".to_string(),
        false => format!("Re-checked {whole} of {}", plural(of, "item")),
    };
    let (text, problem) = match checked.state {
        State::Same => (
            format!("Re-checked {}, nothing changed", plural(items, "item")),
            false,
        ),
        State::Partly => (format!("{done}, nothing changed in them"), true),
        State::Changed => (
            format!(
                "{done}, {} changed{profit}",
                plural(checked.changes.len(), "item")
            ),
            false,
        ),
        State::BelowMinimum => {
            let but = checked.without.as_ref().map_or(String::new(), |without| {
                format!(". It would without: {}", without.by.name())
            });
            (
                format!("{done}, it no longer meets the minimums{profit}{but}"),
                true,
            )
        }
        State::Filtered => {
            let (by, too) = match &checked.without {
                Some(it) if it.meets_minimums => (it.by.name(), ""),
                Some(it) => (it.by.name(), ". Below the minimums too"),
                None => (String::new(), ""),
            };
            (
                format!("{done}, still profitable, but your filters leave it out: {by}{too}"),
                true,
            )
        }
        State::Gone => (
            format!("{done}, it is gone: nothing is profitable there"),
            true,
        ),
        State::Failed => match &checked.earlier {
            Some(earlier) => {
                let found = match earlier.state {
                    State::Filtered => "left out by filters",
                    _ => "gone",
                };
                let text =
                    format!("Nothing could be re-checked. Last found: {found}. See the details");
                // The details have the listings, and the line has no room for them.
                return (text, true);
            }
            None => ("Nothing could be re-checked".to_string(), true),
        },
    };
    match checked.problems.len() {
        0 => (text, problem),
        count => (
            format!(
                "{text}. {} could not be replaced, see the details",
                plural(count, "listing")
            ),
            true,
        ),
    }
}

/// `count` and `noun`, with an `s` unless it is one.
fn plural(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        count => format!("{count} {noun}s"),
    }
}

// Native only: tokio's runtime and files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
