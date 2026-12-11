//! What the view does outside of itself: it fetches, searches, and keeps settings. Each job is a
//! task with a number, and what an older one still reports is ignored.

use super::app::{Action, App, Job, Listing};
use super::form::FormKind;
use super::row::{Answer, Results, Row, State};
#[cfg(not(target_arch = "wasm32"))]
use super::waypoint;
use crate::deals::{Deal, Spot};
use crate::engine::{
    AssetScan, Engine, Loaded, NO_SOURCE, NO_SOURCE_SAID, Plan, Refreshed, Step, blocking,
    spent_text,
};
use crate::esi::markets::{Side, orders_path};
use crate::esi::{Budget, ErrorLimit, Freshness, Spent, unix_now};
use crate::favorites::{self, Favorite, Favorites, Finding};
use crate::format::{format_number, plural, short};
use crate::interest::{self, Refresh};
use crate::market::contracts::{Pace, Report};
use crate::market::outage::Unavailable;
use crate::market::query::Place;
use crate::options::{Field, Mistake, Options, Settings};
use crate::presets;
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

/// What a search is made with: the settings that are shown, what they parse to, and the favorites
/// as they were when it started, whose pairs it answers for (ADR 0031).
struct Ask {
    settings: Settings,
    options: Options,
    favorites: Vec<Favorite>,
}

impl Ask {
    fn new(settings: Settings, options: Options, favorites: &Favorites) -> Self {
        Self {
            settings,
            options,
            favorites: favorites.to_vec(),
        }
    }
}

/// What was fetched, which jobs search and change in turn.
type Data = Arc<RwLock<Loaded>>;

pub(super) enum Event {
    Log(String),
    Step(Step),
    /// A scan is in.
    Loaded(Data),
    /// What a search found of the favorites: the figures of those it covered, and the row of
    /// each. Sent before its results, and applied to the favorites as they are when it arrives.
    Checked(Vec<Finding>, Vec<Answer>),
    /// A search is done, with what to say about it.
    Found(Box<Results>, String),
    /// Station names were fetched, or could not be, with why.
    Named(Option<String>),
    /// How many listings of a re-check are in.
    Listings(usize),
    /// How many requests of a fetch of the items of interest, or for a favorite, are answered, and
    /// how many there are.
    Requests(usize, usize),
    Rechecked {
        row: Box<Row>,
        said: String,
        problem: bool,
    },
    Failed(String),
    /// ESI answered none of the job's first requests, so it stopped (ADR 0026).
    Unavailable(Unavailable),
    /// What the fetch of contracts' items between scans reports, with the number of that fetch.
    Background(u64, Report),
    /// A line for the log from the waypoints being set, with the number of that run.
    #[cfg(not(target_arch = "wasm32"))]
    WaypointLog(u64, String),
    /// The waypoints were set, or one was not: what to say.
    #[cfg(not(target_arch = "wasm32"))]
    WaypointsDone(u64, waypoint::Said),
    /// What a check of the character at a position found, with the number of the character
    /// dialog it was asked for.
    #[cfg(not(target_arch = "wasm32"))]
    Pilot(u64, usize, waypoint::Seen),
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

/// The fetch of contracts' items between scans (ADR 0030) that is running: what it was started
/// for, and the task that does it.
struct Fetching {
    id: u64,
    /// The scan whose rules it follows.
    data: Data,
    task: Task,
}

pub(super) struct Session {
    pub engine: Arc<Engine>,
    /// Where the settings and the favorites are kept.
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
    /// The fetch of contracts' items between scans, while it runs. It runs only while no job does.
    fetching: Option<Fetching>,
    /// How many fetches were started, which numbers them so that the report of one that was
    /// stopped is ignored.
    fetches: u64,
    /// The scan whose fetch stopped on its own, which is not started again until a scan has run.
    stopped_for: Option<Data>,
    /// The waypoints being set, and the login for them (ADR 0032). The page has none yet.
    #[cfg(not(target_arch = "wasm32"))]
    waypoints: waypoint::Run,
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
            fetching: None,
            fetches: 0,
            stopped_for: None,
            #[cfg(not(target_arch = "wasm32"))]
            waypoints: waypoint::Run::default(),
        }
    }

    /// The saved login in `paths` is used for the waypoints.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn with_login(mut self, login: waypoint::Login) -> Self {
        self.waypoints = waypoint::Run::with_login(login);
        self
    }

    /// What is left of the group that order requests belong to.
    pub fn orders_budget(&self) -> Option<Budget> {
        self.engine.client.budget_of(&orders_path(0))
    }

    /// What the order requests said of ESI's older error limit.
    pub fn orders_error_limit(&self) -> ErrorLimit {
        self.engine.client.error_limit_of(&orders_path(0))
    }

    /// Stops the job that is running, and the fetch of contracts' items between scans. What the
    /// job has already sent is ignored.
    pub fn stop(&mut self) {
        self.stop_job();
        self.pause_fetching();
    }

    /// As the view quits: stops what [`Self::stop`] does, and the character dialog's checks and
    /// the waypoints being set, so that none of them starts a refresh of a login while the
    /// program waits for those in flight.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn quit(&mut self) {
        self.stop();
        self.waypoints.quit();
    }

    fn stop_job(&mut self) {
        self.run += 1;
        self.incoming = None;
        self.pending = None;
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    /// Stops the fetch of contracts' items between scans, if it runs. What it has got is kept.
    fn pause_fetching(&mut self) {
        if let Some(fetching) = self.fetching.take() {
            fetching.task.abort();
        }
    }

    /// Starts the fetch of contracts' items between scans when nothing else runs, and ends it
    /// when a job runs (ADR 0030). It follows the rules of the scan that is on screen, and only a
    /// scan with contracts leaves any. Where it stopped on its own it waits for the next scan.
    fn tend_fetching(&mut self, app: &mut App) {
        // The page has one thread, which reading a listing of tens of thousands of contracts and
        // looking each up in the browser's cache would take (chosen by the user, ADR 0030).
        if cfg!(target_arch = "wasm32") {
            return;
        }
        match app.job {
            // A search of what is in memory asks ESI for nothing, and leaves the fetch as it is.
            Some(Job::Search) => return,
            Some(_) => {
                self.pause_fetching();
                app.background = None;
                return;
            }
            None => {}
        }
        if self.fetching.is_some() {
            return;
        }
        let Some(data) = self.data.clone() else {
            return;
        };
        if (self.stopped_for.as_ref()).is_some_and(|stopped| Arc::ptr_eq(stopped, &data)) {
            return;
        }
        let (wanted, sink) = {
            let loaded = data.read().unwrap();
            (loaded.wanted.clone(), loaded.found.clone())
        };
        let Some(wanted) = wanted else {
            return;
        };
        self.fetches += 1;
        let id = self.fetches;
        let (engine, sender) = (self.engine.clone(), self.sender.clone());
        let task = rt::spawn(async move {
            let report = |report| {
                let _ = sender.send(Message {
                    run: None,
                    event: Event::Background(id, report),
                });
            };
            engine
                .fetch_between_scans(&wanted, &sink, Pace::default(), report)
                .await;
        });
        self.fetching = Some(Fetching { id, data, task });
    }

    /// What the fetch between scans reported, unless it is one that was stopped.
    fn fetched(&mut self, app: &mut App, id: u64, report: Report) {
        if self
            .fetching
            .as_ref()
            .is_none_or(|fetching| fetching.id != id)
        {
            return;
        }
        if let Some(line) = report.log() {
            app.push_log(line);
        }
        app.background = Some(report.line());
        if matches!(report, Report::Stopped(_)) {
            self.stopped_for = self.fetching.take().map(|fetching| fetching.data);
        }
    }

    /// Starts a job in place of the one that is running. The fetch of contracts' items between
    /// scans waits until it is done.
    fn start<F>(&mut self, job: impl FnOnce(Reporter) -> F)
    where
        F: Future<Output = ()> + MaybeSend + 'static,
    {
        self.pause_fetching();
        self.start_beside_fetch(job);
    }

    /// Starts a job that asks ESI for nothing, a search of what is in memory, in place of the one
    /// that is running. The fetch of contracts' items between scans goes on.
    fn start_beside_fetch<F>(&mut self, job: impl FnOnce(Reporter) -> F)
    where
        F: Future<Output = ()> + MaybeSend + 'static,
    {
        self.stop_job();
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
                Event::Checked(findings, answers) => {
                    if app.answered(&findings, answers) {
                        self.keep_favorites(app);
                    }
                }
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
                Event::Requests(done, total) => app.rechecking = (done, total),
                Event::Rechecked { row, said, problem } => {
                    if app.rechecked(*row, said, problem) {
                        self.keep_favorites(app);
                    }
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
                Event::Background(id, report) => self.fetched(app, id, report),
                #[cfg(not(target_arch = "wasm32"))]
                Event::WaypointLog(id, line) => {
                    if self.waypoints.current(id) {
                        app.push_log(line);
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                Event::WaypointsDone(id, said) => {
                    if self.waypoints.current(id) {
                        self.waypoints.finish(app, said);
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                Event::Pilot(id, at, seen) => {
                    if self.waypoints.shows(id) {
                        self.waypoints.seen(app, at, seen);
                    }
                }
            }
        }
        self.tend_fetching(app);
        app.found = self.found_count(app.found);
    }

    /// How many contracts the fetch between scans has found since the scan on screen, or `before`
    /// where a job holds its data for writing.
    fn found_count(&self, before: usize) -> usize {
        let Some(data) = &self.data else { return 0 };
        data.try_read().map_or(before, |loaded| loaded.found.len())
    }

    fn rename(&self, app: &mut App) {
        if let Some(results) = &mut app.results {
            results.rename(&self.engine);
        }
        let renamed = {
            let (names, statics) = (self.engine.names.lock().unwrap(), &self.engine.statics);
            for answer in app.answers.values_mut() {
                answer.row.rename(&self.engine, &names);
            }
            app.favorites
                .rename(|spot| names.known_label(spot, statics))
        };
        if renamed {
            self.keep_favorites(app);
        }
    }

    /// Keeps the favorites for next time. A failure costs only that.
    fn keep_favorites(&self, app: &mut App) {
        if let Err(error) = favorites::save_to(&*self.settings, &app.favorites) {
            app.push_log(format!("The favorites could not be saved: {error}"));
        }
    }

    /// Keeps the presets, which the user just changed. A failure is said where the change was, as
    /// well as in the log, since the preset is then lost with the view.
    fn keep_presets(&self, app: &mut App) {
        if let Err(error) = presets::save_to(&*self.settings, &app.presets) {
            let said = format!("The presets could not be saved: {error}");
            app.push_log(said.clone());
            app.complain(said);
        }
    }

    /// Forgets that `r` fetched the books of a pair that is no longer a favorite. While a job holds
    /// what is in memory, the pair stays; a search answers only for the favorites' pairs.
    fn forget_pairs(&self, app: &App) {
        if let Some(data) = &self.data
            && let Ok(mut loaded) = data.try_write()
        {
            let favorite =
                |(from, to): &(Spot, Spot)| app.favorites.contains(from.location, to.location);
            loaded.fetched_for.retain(favorite);
        }
    }

    /// Fetches the names that the list and the favorites lack, after the fetch that is running.
    fn fetch_names(&mut self, app: &App) {
        let deals = shown_deals(app);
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
            && self.engine.lacks_names(&shown_deals(app))
            && let Some(results) = &mut app.results
        {
            let warning = format!("station names could not be fetched: {error}");
            results.warnings.push(warning);
        }
    }

    pub fn perform(&mut self, app: &mut App, action: Action) {
        match action {
            Action::None | Action::Quit | Action::Send | Action::SendName(_) => {}
            Action::Mark => {
                if app.mark(unix_now()) {
                    self.keep_favorites(app);
                    self.forget_pairs(app);
                }
            }
            Action::SaveFavorites => {
                self.keep_favorites(app);
                self.forget_pairs(app);
            }
            Action::SavePresets => self.keep_presets(app),
            // The page has no login yet, and does not offer the key (ADR 0032).
            #[cfg(target_arch = "wasm32")]
            Action::Waypoints
            | Action::Route { .. }
            | Action::AskAgain(_)
            | Action::CloseCharacters
            | Action::StopWaypoints => {}
            #[cfg(not(target_arch = "wasm32"))]
            Action::Waypoints => {
                let (client, sender) = (self.engine.client.clone(), self.sender.clone());
                let route = app.waypoint_stops();
                let statics = &self.engine.statics;
                let to = route.first().map_or_else(String::new, |stop| {
                    statics.system(stop.system).map_or_else(
                        || format!("system {}", stop.system),
                        |system| crate::format::printable(&system.name),
                    )
                });
                let graph = self.engine.graph.clone();
                self.waypoints.open(app, client, sender, graph, route, to);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Action::Route { at, anyway } => {
                let (client, sender) = (self.engine.client.clone(), self.sender.clone());
                self.waypoints.start(app, client, sender, at, anyway);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Action::AskAgain(at) => {
                let (client, sender) = (self.engine.client.clone(), self.sender.clone());
                self.waypoints.ask_again(app, client, sender, at);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Action::CloseCharacters => {
                self.waypoints.close();
                if app.is_waypointing() {
                    let said = waypoint::Said {
                        text: "Stopped. The waypoints already sent stay set".to_string(),
                        problem: true,
                    };
                    self.waypoints.stop(app, Some(said));
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            Action::StopWaypoints => {
                let said = waypoint::Said {
                    text: "Stopped. The waypoints already sent stay set".to_string(),
                    problem: true,
                };
                self.waypoints.stop(app, Some(said));
            }
            Action::Apply => self.apply(app),
            Action::Scan => self.rescan(app),
            Action::Search => self.search(app),
            Action::Recheck => self.recheck(app),
            Action::Interest => self.interest(app),
            Action::Both => self.both_ways(app),
            Action::AddFound => self.add_found(app),
            Action::Cancel => {
                self.stop();
                #[cfg(not(target_arch = "wasm32"))]
                self.waypoints.stop(app, None);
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
        // Nothing was refused: the marks of a loaded preset go, where a refusal keeps them.
        form.forget_unsaved();
        // Only the filters form scans.
        let scan = (form.kind == FormKind::Filters).then_some(Freshness::Cached);
        // A dialog opened over the favorites, applied, shows the deals' list, where the whole
        // form opened with `f` from the favorites ends too.
        if form.is_part() {
            app.switch(Listing::Deals);
        }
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
        // What is in memory answers a search with no source, with no deal and with that said.
        if !options.has_source() && self.in_memory(&options).is_none() {
            return Err(Refused::Plan(NO_SOURCE.to_string()));
        }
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
                self.search_in(app, data, options, "Nothing was fetched".to_string());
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
        let plan = self.engine.plan(&options.query, with_asks)?;
        Ok(plan.within(options.params.limits.budget))
    }

    /// What is in memory, when it holds what a search with `options` needs: the same places, and
    /// with contracts, those of a budget at least as high, since a dearer contract had no items
    /// asked for (ADR 0030). With assets, the scan in memory has to have read them; without, it
    /// does not matter whether it did, since the search leaves them out (ADR 0037).
    fn in_memory(&self, options: &Options) -> Option<Data> {
        let data = self.data.as_ref()?;
        let held = data.read().unwrap();
        let budget = options.params.limits.budget;
        let contracts = !options.query.contracts
            || (held.contracts.as_ref()).is_some_and(|scan| budget <= scan.budget);
        // How many contracts to ask the items of changes nothing without contracts.
        let mut wanted = options.query.clone();
        if !wanted.contracts {
            wanted.contract_scan_count = held.query.contract_scan_count;
        }
        if !wanted.assets || held.assets.is_some() {
            wanted.assets = held.query.assets;
        }
        let same = held.query == wanted && contracts;
        drop(held);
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
        if !options.has_source() {
            return app.complain(NO_SOURCE);
        }
        match self.plan(&options) {
            Ok(plan) => self.scan(app, options, plan, Freshness::Revalidate),
            Err(why) => app.complain(why),
        }
    }

    fn scan(&mut self, app: &mut App, options: Options, plan: Plan, freshness: Freshness) {
        let title = format!("Scanning {}", books(plan.books.len()));
        app.started(Job::Scan, title, plan.books.len());
        let engine = self.engine.clone();
        let ask = Ask::new(app.settings.clone(), options, &app.favorites);
        self.start(|reporter| async move {
            let report = reporter.clone();
            let before = engine.order_tokens();
            let loaded = engine
                .load(ask.options.query.clone(), plan, freshness, |step| {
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
            if let Some(contracts) = &loaded.contracts {
                reporter.send(Event::Log(contracts.text()));
            }
            // The scan screen has what was read (`Step::Assets`); the log keeps it, and what failed.
            for line in loaded.assets.iter().flat_map(AssetScan::lines) {
                reporter.send(Event::Log(line));
            }
            let data = Arc::new(RwLock::new(loaded));
            reporter.send(Event::Loaded(data.clone()));
            // A scan that is stopped before this point scores nothing (ADR 0015).
            let (worker, held) = (engine.clone(), data.clone());
            let (scored, problem) = blocking(move || {
                let loaded = held.read().unwrap();
                worker.rescore(&loaded, &ask.options.params, unix_now())
            })
            .await;
            reporter.send(Event::Log(scored.clone()));
            let notes = match problem {
                true => vec![scored],
                false => Vec::new(),
            };
            search_with(engine, data, ask, reporter, "", notes).await;
        });
    }

    /// Fetches the items of interest for the hold on screen into what is in memory, and searches it
    /// again (ADR 0015).
    fn interest(&mut self, app: &mut App) {
        let (Some(data), Some(results)) = (self.data.clone(), &app.results) else {
            return;
        };
        let (options, settings) = (results.options.clone(), results.settings.clone());
        if !options.has_source() {
            return app.complain(NO_SOURCE);
        }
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
        let ask = Ask::new(settings, options, &app.favorites);
        self.start(|reporter| async move {
            let report = reporter.clone();
            let on = |done, total| report.send(Event::Requests(done, total));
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
            search(engine, data, ask, reporter, &said).await;
        });
    }

    /// `a`: puts the contracts the fetch between scans has found into the data of the scan on
    /// screen, as a scan puts its own, and searches it again with the settings on screen, as `s`
    /// does (ADR 0030). It asks ESI for nothing, and the fetch goes on. With none found, or where
    /// the settings on screen need another scan, it changes nothing.
    fn add_found(&mut self, app: &mut App) {
        let Some(data) = self.data.clone() else {
            return app.complain("There is nothing in memory to add to");
        };
        if data.read().unwrap().found.is_empty() {
            return app.complain("No contracts found in the background are waiting to be added");
        }
        let options = match Options::parse(&app.settings, &self.engine.statics, true) {
            Ok(options) => options,
            Err(mistakes) => return app.complain(first_mistake(&mistakes)),
        };
        if self.in_memory(&options).is_none() {
            return app.complain("There is nothing in memory to search. f asks for filters");
        }
        // A search that was running holds the data for reading until it is done.
        let Ok(mut loaded) = data.try_write() else {
            return app.complain("A search is running. Try again when it is done");
        };
        let added = loaded.add_found(&self.engine.statics, unix_now());
        drop(loaded);
        app.found = 0;
        let said = match added {
            0 => "None of the contracts found in the background still met the rules".to_string(),
            1 => "Added 1 contract found in the background".to_string(),
            count => format!("Added {count} contracts found in the background"),
        };
        app.push_log(said.clone());
        self.remember(app);
        self.search_in(app, data, options, said);
    }

    /// Searches what is in memory with the settings of the view.
    fn search(&mut self, app: &mut App) {
        match Options::parse(&app.settings, &self.engine.statics, true) {
            Ok(options) => {
                self.remember(app);
                match self.in_memory(&options) {
                    Some(data) => {
                        self.search_in(app, data, options, "Nothing was fetched".to_string())
                    }
                    None => app.complain("There is nothing in memory to search"),
                }
            }
            Err(mistakes) => app.complain(first_mistake(&mistakes)),
        }
    }

    /// Searches `data`, after fetching the books that are needed and not in it. `said` is what to
    /// say when nothing needed fetching. With no source on nothing is fetched and the search finds
    /// no deal, which it says (ADR 0037).
    fn search_in(&mut self, app: &mut App, data: Data, options: Options, said: String) {
        let (missing, said) = match options.has_source() {
            true => {
                let with_asks = options.params.bids.needs_asks();
                let missing = self.engine.missing(&data.read().unwrap(), with_asks);
                (missing, said)
            }
            false => (Vec::new(), NO_SOURCE_SAID.to_string()),
        };
        let engine = self.engine.clone();
        let ask = Ask::new(app.settings.clone(), options, &app.favorites);
        if missing.is_empty() {
            app.started(Job::Search, "Searching".to_string(), 0);
            self.start_beside_fetch(|reporter| async move {
                search(engine, data, ask, reporter, &said).await;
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
            search(engine, data, ask, reporter, &said).await;
        });
    }

    /// `r`: re-checks the selected deal. In the favorites, a favorite that what is in memory does
    /// not answer for has the books it lacks fetched instead (ADR 0031).
    fn recheck(&mut self, app: &mut App) {
        let (Some(data), Some(results)) = (self.data.clone(), &app.results) else {
            return;
        };
        let Some(row) = app.selected_row().cloned() else {
            return;
        };
        let options = results.options.clone();
        if let Some(favorite) = app.selected_favorite() {
            if !app.is_covered(favorite) {
                let favorite = favorite.clone();
                return self.fetch_favorite(app, data, &favorite);
            }
            if !row.has_deal() {
                let text = favorite.pair_text();
                return app.complain(format!(
                    "The last search found no deal for {text}, so there are no items to re-check. \
                     u scans again"
                ));
            }
        }
        let listings = self.engine.listings(&row.deal, &options.params).len();
        let items = row.deal.carried_types().len();
        // A deal with a character's assets reads them again, a request for each page that the scan
        // read of them (ADR 0037).
        let pages = row.deal.assets.as_ref().map(|assets| {
            let held = data.read().unwrap();
            let pages = held
                .assets
                .as_ref()
                .and_then(|scan| scan.pages_of(&assets.name));
            (assets.name.clone(), pages.unwrap_or(1))
        });
        let requests = listings + pages.as_ref().map_or(0, |(_, pages)| *pages);
        let with = match &pages {
            Some((name, pages)) => format!(", {pages} of them for the assets of {name}"),
            None => String::new(),
        };
        let title = format!(
            "Re-checking {} with {}{with}, about {} tokens",
            plural(items, "item"),
            plural(requests, "request"),
            2 * requests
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
                row: Box::new(row),
                said,
                problem,
            });
        });
    }

    /// `r` on a favorite that what is in memory does not answer for: fetches, whole, the books its
    /// pair lacks under the settings on screen into what is in memory, as `i` fetches books, and
    /// searches it again, which answers for the pair from then on (ADR 0031). Where the search's
    /// route security, jumps, or structures do not allow the way between its stations, nothing is
    /// fetched.
    fn fetch_favorite(&mut self, app: &mut App, data: Data, favorite: &Favorite) {
        let Some(results) = &app.results else {
            return;
        };
        let (options, settings) = (results.options.clone(), results.settings.clone());
        if !options.has_source() {
            return app.complain(NO_SOURCE);
        }
        let (from, to) = (favorite.from, favorite.to);
        let text = favorite.pair_text();
        let with_asks = options.params.bids.needs_asks();
        let (refresh, allowed) = {
            let loaded = data.read().unwrap();
            let books = self.engine.pair_books(&loaded, from, to, with_asks);
            let pages = |&(region, side): &(i32, Side)| {
                let book = loaded
                    .books
                    .iter()
                    .find(|it| (it.region, it.side) == (region, side));
                (region, side, book.map_or(1, |book| book.pages))
            };
            let books = books.iter().map(pages).collect();
            let refresh = Refresh {
                books,
                ..Refresh::default()
            };
            (refresh, self.engine.allows(&loaded, from, to))
        };
        if !allowed {
            return app.complain(format!(
                "The route security, jumps, or structures of the search do not allow the way for \
                 {text}. f changes them"
            ));
        }
        data.write().unwrap().fetched_for.insert((from, to));
        let asked = refresh.books.len();
        let title = match asked {
            0 => format!("Finding the deal for {text} in memory"),
            count => format!("Fetching {} for {text}", self::books(count)),
        };
        app.started(Job::Favorite, title, refresh.requests());
        let engine = self.engine.clone();
        let ask = Ask::new(settings, options, &app.favorites);
        self.start(|reporter| async move {
            let fetched = match refresh.is_empty() {
                true => Refreshed::default(),
                false => {
                    let report = reporter.clone();
                    let on = |done, total| report.send(Event::Requests(done, total));
                    let before = engine.order_tokens();
                    let found = engine
                        .refresh(&data, &refresh, Freshness::Revalidate, on)
                        .await;
                    reporter.spent(&engine, before, "the fetch for a favorite");
                    match found {
                        Ok(found) => found,
                        Err(unavailable) => return reporter.send(Event::Unavailable(unavailable)),
                    }
                }
            };
            for problem in &fetched.problems {
                reporter.send(Event::Log(problem.clone()));
            }
            let said = said_of_fetch(asked, fetched.books, &text);
            search(engine, data, ask, reporter, &said).await;
        });
    }
}

/// The deals on screen: those of the search's list and of the favorites' rows, whose names are
/// looked up.
fn shown_deals(app: &App) -> Vec<Deal> {
    let mut deals = app.results.as_ref().map_or(Vec::new(), Results::deals);
    let rows = app.answers.values().map(|answer| &answer.row);
    deals.extend(
        rows.filter(|row| row.has_deal())
            .map(|row| row.deal.clone()),
    );
    deals
}

/// What to say about `r` on a favorite that fetched `fetched` of the `asked` books for `pair`.
fn said_of_fetch(asked: usize, fetched: usize, pair: &str) -> String {
    match asked {
        0 => format!("The books for {pair} were in memory"),
        asked if fetched == asked => format!("Fetched {} for {pair}", books(fetched)),
        asked => format!("Fetched {fetched} of {} for {pair}, see w", books(asked)),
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
async fn search(engine: Arc<Engine>, data: Data, ask: Ask, reporter: Reporter, said: &str) {
    search_with(engine, data, ask, reporter, said, Vec::new()).await;
}

/// Searches and reports what is found, with `notes` among the warnings.
async fn search_with(
    engine: Arc<Engine>,
    data: Data,
    ask: Ask,
    reporter: Reporter,
    said: &str,
    notes: Vec<String>,
) {
    let started = Instant::now();
    let (worker, held) = (engine.clone(), data.clone());
    let (results, findings, answers) = blocking(move || {
        let Ask {
            settings,
            options,
            favorites,
        } = ask;
        let names = worker.names.lock().unwrap();
        let loaded = held.read().unwrap();
        let (now, favorites) = (unix_now(), &favorites);
        let found = Results::find_with(
            &worker, &loaded, &names, &settings, &options, now, favorites,
        );
        let (mut results, findings, answers) = found;
        results.warnings.extend(notes);
        (results, findings, answers)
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
    if !answers.is_empty() {
        reporter.send(Event::Checked(findings, answers));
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
        State::Changed => {
            let items =
                (!checked.changes.is_empty()).then(|| plural(checked.changes.len(), "item"));
            let lots = (!checked.lots.is_empty()).then(|| plural(checked.lots.len(), "contract"));
            let assets =
                (!checked.assets.is_empty()).then(|| plural(checked.assets.len(), "asset"));
            let what: Vec<String> = items.into_iter().chain(lots).chain(assets).collect();
            (
                format!("{done}, {} changed{profit}", what.join(" and ")),
                false,
            )
        }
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
    // The assets that could not be read again are said apart from the listings.
    let (text, problem) = match checked.assets_problem {
        Some(_) => (
            format!("{text}. The assets could not be read again, see the details"),
            true,
        ),
        None => (text, problem),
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

// Native only: tokio's runtime and files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
