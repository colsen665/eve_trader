//! What the view does outside of itself: it fetches, searches, and keeps settings. Each job is a
//! task with a number, and what an older one still reports is ignored.

use super::app::{Action, App, Job};
use super::form::FormKind;
use super::row::{Results, Row, State};
use crate::engine::{Engine, Loaded, Plan, Step, blocking};
use crate::esi::markets::orders_path;
use crate::esi::{Budget, Freshness, unix_now};
use crate::format::{format_number, short};
use crate::options::{Options, Settings};
use crate::saved;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;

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
}

pub(super) struct Session {
    pub engine: Arc<Engine>,
    handle: Handle,
    /// Where settings are kept.
    config: PathBuf,
    sender: UnboundedSender<Message>,
    run: u64,
    task: Option<JoinHandle<()>>,
    /// What the deals on screen were found in.
    data: Option<Data>,
    /// What a scan fetched whose deals are not on screen yet.
    incoming: Option<Data>,
    /// Whether station names are being fetched, and whether a list that came since may lack others.
    /// It goes on beside the jobs, whatever they do.
    naming: bool,
    naming_again: bool,
}

impl Session {
    pub fn new(engine: Arc<Engine>, config: PathBuf, sender: UnboundedSender<Message>) -> Self {
        Self {
            engine,
            handle: Handle::current(),
            config,
            sender,
            run: 0,
            task: None,
            data: None,
            incoming: None,
            naming: false,
            naming_again: false,
        }
    }

    /// What is left of the group that order requests belong to.
    pub fn orders_budget(&self) -> Option<Budget> {
        self.engine.client.budget_of(&orders_path(0))
    }

    /// Stops the job that is running. What it has already sent is ignored.
    pub fn stop(&mut self) {
        self.run += 1;
        self.incoming = None;
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    /// Starts a job in place of the one that is running.
    fn start<F: Future<Output = ()> + Send + 'static>(&mut self, job: impl FnOnce(Reporter) -> F) {
        self.stop();
        let reporter = Reporter {
            run: self.run,
            sender: self.sender.clone(),
        };
        self.task = Some(self.handle.spawn(job(reporter)));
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
                Event::Failed(why) => app.stopped(why, true),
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
        self.handle.spawn(async move {
            let failed = engine.fetch_names(&deals).await.err();
            let _ = sender.send(Message {
                run: None,
                event: Event::Named(failed.map(|error| error.to_string())),
            });
        });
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
            Action::None | Action::Quit | Action::Send => {}
            Action::Apply => self.apply(app),
            Action::Scan => self.rescan(app),
            Action::Search => self.search(app),
            Action::Recheck => self.recheck(app),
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
        let options = match Options::parse(&settings, &self.engine.statics, true) {
            Ok(options) => options,
            Err(mistakes) => {
                form.set_mistakes(mistakes);
                return;
            }
        };
        let plan = match self.plan(&options) {
            Ok(plan) => plan,
            Err(why) => {
                form.note = Some(why);
                return;
            }
        };
        let kind = form.kind;
        app.settings = settings;
        self.remember(app);
        match self.in_memory(&options) {
            // The same places are asked for, so what is in memory answers.
            Some(data) => self.search_in(app, data, options),
            None if kind == FormKind::Filters => {
                self.scan(app, options, plan, Freshness::Cached);
            }
            None => app.complain("There is nothing in memory to search. f asks for filters"),
        }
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
        if let Err(error) = saved::save(&self.config, &app.settings) {
            app.push_log(format!("The settings could not be saved: {error}"));
        }
    }

    /// Fetches everything again, with the settings of what is on screen.
    fn rescan(&mut self, app: &mut App) {
        let Some(options) = app.results.as_ref().map(|results| results.options) else {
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
            let loaded = engine
                .load(options.query, plan, freshness, |step| {
                    report.send(Event::Step(step));
                })
                .await;
            if let Some(why) = nothing_fetched(&loaded) {
                reporter.send(Event::Failed(why));
                return;
            }
            let data = Arc::new(RwLock::new(loaded));
            reporter.send(Event::Loaded(data.clone()));
            search(engine, data, settings, options, reporter, "").await;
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
            Err(mistakes) => {
                app.complain(
                    mistakes
                        .first()
                        .map_or(String::new(), |it| it.with_option()),
                );
            }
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
            engine.extend(&data, &missing, on).await;
            search(engine, data, settings, options, reporter, &said).await;
        });
    }

    fn recheck(&mut self, app: &mut App) {
        let (Some(index), Some(data)) = (app.selected_index(), self.data.clone()) else {
            return;
        };
        let Some(results) = &app.results else { return };
        let (options, row) = (results.options, results.rows[index].clone());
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
            let found = engine.recheck(&data, &options.params, &row.deal, on).await;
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

/// Searches and reports what is found, with the names that are known.
async fn search(
    engine: Arc<Engine>,
    data: Data,
    settings: Settings,
    options: Options,
    reporter: Reporter,
    said: &str,
) {
    let started = Instant::now();
    let (worker, held) = (engine.clone(), data.clone());
    let results = blocking(move || {
        let names = worker.names.lock().unwrap();
        let loaded = held.read().unwrap();
        Results::find(&worker, &loaded, &names, &settings, &options, unix_now())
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
    let (text, problem) = match checked.state {
        State::Same => (format!("Re-checked {items} items, nothing changed"), false),
        State::Changed => (
            format!(
                "Re-checked, {} items changed{profit}",
                checked.changes.len()
            ),
            false,
        ),
        State::BelowMinimum => {
            let but = checked.without.as_ref().map_or(String::new(), |without| {
                format!(". It would without: {}", without.by.name())
            });
            (
                format!("Re-checked, it no longer meets the minimums{profit}{but}"),
                true,
            )
        }
        State::Filtered => {
            let (by, too) = match &checked.without {
                Some(it) if it.meets_minimums => (it.by.name(), ""),
                Some(it) => (it.by.name(), ". Below the minimums too"),
                None => ("", ""),
            };
            (
                format!("Re-checked, still profitable, but your filters leave it out: {by}{too}"),
                true,
            )
        }
        State::Gone => (
            "Re-checked, it is gone: nothing is profitable there".to_string(),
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
            format!("{text}. {count} listings could not be replaced, see the details"),
            true,
        ),
    }
}

#[cfg(test)]
mod tests;
