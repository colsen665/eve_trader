//! Setting the autopilot's waypoints from a deal or from the favorites (ADR 0032): which stations
//! in which order, the character dialog that chooses whose route it is, how the logins are found,
//! and the requests.

use crate::deals::Spot;
use crate::esi::EsiError;
use crate::favorites::Favorite;
use crate::format::{cut, printable};
use crate::graph::{Graph, UNREACHABLE};
use crate::static_data::SecurityFilter;

/// What is shown of a failure that came with text from outside, at most.
const SHOWN_CHARACTERS: usize = 200;

/// What the view says of the waypoints, and whether it is a problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Said {
    pub text: String,
    pub problem: bool,
}

/// A station to set as a waypoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stop {
    pub id: i64,
    /// Its system, which the character dialog counts the jumps to.
    pub system: i32,
    /// For the screen: control characters are replaced.
    pub name: String,
}

impl Stop {
    pub fn new(spot: Spot, name: &str) -> Self {
        Self {
            id: spot.location,
            system: spot.system,
            name: printable(name),
        }
    }
}

/// A deal's source, then its destination.
pub(super) fn deal_stops(from: (Spot, &str), to: (Spot, &str)) -> Vec<Stop> {
    route([from, to].map(|(spot, name)| Stop::new(spot, name)))
}

/// The source and then the destination of each favorite, in the favorites' order.
pub(super) fn favorite_stops<'a>(favorites: impl IntoIterator<Item = &'a Favorite>) -> Vec<Stop> {
    route(favorites.into_iter().flat_map(|favorite| {
        [
            Stop::new(favorite.from, &favorite.from_text()),
            Stop::new(favorite.to, &favorite.to_text()),
        ]
    }))
}

/// `stops` with a station that repeats the one directly before it left out.
fn route(stops: impl IntoIterator<Item = Stop>) -> Vec<Stop> {
    let mut route: Vec<Stop> = Vec::new();
    for stop in stops {
        if route.last().is_none_or(|last| last.id != stop.id) {
            route.push(stop);
        }
    }
    route
}

/// The line that says how many waypoints, and which.
pub(super) fn route_text(route: &[Stop]) -> String {
    let names: Vec<&str> = route.iter().map(|stop| stop.name.as_str()).collect();
    match route.len() {
        1 => format!("1 waypoint: {}", names[0]),
        count => format!("{count} waypoints: {}", names.join(", ")),
    }
}

/// Text that came from outside, made printable and cut.
pub(super) fn shown(error: &impl std::fmt::Display) -> String {
    cut(&printable(&error.to_string()), SHOWN_CHARACTERS)
}

/// Whether the request that `error` ended may have been acted on all the same: no answer came, or
/// ESI failed. A refusal was not acted on, and the waypoint is not set.
fn may_have_acted(error: &EsiError) -> bool {
    match error {
        EsiError::Esi { status, .. } => *status >= 500,
        EsiError::Http(_) | EsiError::Throttle { .. } => true,
        _ => false,
    }
}

// The character dialog (P13-5): each character logged in, with its jumps to the first waypoint and
// whether it is in game.

/// What the dialog knows of a character: still being asked, the answer, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Known<T> {
    Asking,
    Is(T),
    /// Why it cannot be known, short enough for the dialog.
    Unknown(String),
}

impl<T> Known<T> {
    /// The answer made into another by `change`.
    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Known<U> {
        match self {
            Self::Asking => Known::Asking,
            Self::Is(it) => Known::Is(change(it)),
            Self::Unknown(why) => Known::Unknown(why),
        }
    }

    /// Why it cannot be known, where it cannot.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Unknown(why) => Some(why),
            _ => None,
        }
    }
}

/// The jumps from a character's system to the first waypoint's: by the shortest route, and
/// through systems of 0.5 and above only. `None` where there is no such route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Jumps {
    pub shortest: Option<u16>,
    pub safe: Option<u16>,
}

/// The jumps from the system `from` to the system `to` on the gates of `graph`, counted as the
/// search counts its routes (ADR 0008): Zarzakh is never passed through, and the ends may be of
/// any security. A system the graph lacks, such as one in wormhole space, has none.
pub(super) fn jumps(graph: &Graph, from: i32, to: i32) -> Known<Jumps> {
    let (Some(from), Some(to)) = (graph.number(from), graph.number(to)) else {
        return Known::Unknown("its system has no gates on the map".to_string());
    };
    let count = |through: SecurityFilter| {
        let distance = graph.distances(&[from], through, UNREACHABLE)[to];
        (distance != UNREACHABLE).then_some(distance)
    };
    Known::Is(Jumps {
        shortest: count(SecurityFilter::at_least(-10)),
        safe: count(SecurityFilter::at_least(5)),
    })
}

/// A row of the character dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pilot {
    /// For the screen: printable, and cut.
    pub name: String,
    pub jumps: Known<Jumps>,
    /// Whether it is in game, as ESI says.
    pub online: Known<bool>,
}

impl Pilot {
    /// A character whose location and status are being asked.
    pub fn asking(name: &str) -> Self {
        Self {
            name: name.to_string(),
            jumps: Known::Asking,
            online: Known::Asking,
        }
    }

    /// Whether ESI said that it is not in game: it is dimmed, and `g` asks again.
    pub fn away(&self) -> bool {
        self.online == Known::Is(false)
    }
}

/// The character dialog: where the route starts, the characters, and the one selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Dialog {
    /// The system of the first waypoint, by name.
    pub to: String,
    pub pilots: Vec<Pilot>,
    pub selected: usize,
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) use native::{Login, Run, Seen};

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{Dialog, Known, Pilot, Said, Stop, cut, jumps, may_have_acted, route_text, shown};
    use crate::Paths;
    use crate::esi::{EsiClient, EsiError};
    use crate::graph::Graph;
    use crate::rt::{self, Task};
    use crate::sso::{self, SsoError, TokenFile};
    use crate::tui::app::App;
    use crate::tui::session::{Event, Message};
    use std::sync::Arc;
    use tokio::sync::mpsc::UnboundedSender;

    /// A character's login in use.
    type Login1 = Arc<sso::Session<TokenFile>>;

    /// What the view says when `error` stops the waypoints before a request is sent: where there
    /// is no login or no application to log in with, how to log in, on one line; where the saved
    /// login does not work, to log in again; where EVE's login did not answer now, its status, that
    /// `g` tries again, and when `Retry-After` said; where it refused the application, that the
    /// client ID in `sso.json` is the fault; and else the start of the error's text.
    pub(super) struct NoLogin {
        pub said: String,
        /// The error in full, for the log, where it is worth it.
        pub logged: Option<String>,
    }

    pub(super) fn said_of_login(error: &SsoError) -> NoLogin {
        match error {
            SsoError::NotLoggedIn | SsoError::NoConfig { .. } => NoLogin {
                said: "Not logged in to EVE. Run eve_trader --login, then press g again"
                    .to_string(),
                logged: None,
            },
            error if error.needs_login() => NoLogin {
                said: "The saved EVE login does not work. Log in again with eve_trader --login"
                    .to_string(),
                logged: Some(shown(error)),
            },
            SsoError::NotNow {
                status, retry_at, ..
            } => NoLogin {
                said: format!(
                    "EVE's login did not answer now (HTTP {status}). g tries again{}",
                    retry_at
                        .and_then(retry_time)
                        .map_or_else(String::new, |at| format!(" after {at}"))
                ),
                logged: Some(shown(error)),
            },
            SsoError::RequestRefused { code, .. } => NoLogin {
                said: refused_request(code),
                logged: Some(shown(error)),
            },
            SsoError::BadClient { .. } => NoLogin {
                said: format!(
                    "EVE's login refused the client ID in {}. w has the log",
                    sso::CONFIG_FILE
                ),
                logged: Some(shown(error)),
            },
            // The start of the text, before its detail, which can be a long address; the log has
            // all of it.
            error => {
                let text = shown(error);
                let headline = text.split(": ").next().unwrap_or_default();
                NoLogin {
                    said: format!("Waypoints were not set: {headline}. w has the log"),
                    logged: Some(text),
                }
            }
        }
    }

    /// Why the dialog cannot know something of a character whose login failed, in a few words.
    pub(super) fn reason_of_login(error: &SsoError) -> String {
        match error {
            error if error.needs_login() => "the login was refused: --login again",
            SsoError::NotNow {
                status, retry_at, ..
            } => {
                // "from", as "after" with a date runs past the dialog's width.
                return match retry_at.and_then(retry_time) {
                    Some(at) => {
                        format!("EVE's login did not answer now ({status}), g again from {at}")
                    }
                    None => format!("EVE's login did not answer now ({status}), g tries again"),
                };
            }
            SsoError::RequestRefused { code, .. } => return refused_request(code),
            SsoError::BadClient { .. } => "sso.json's client ID was refused, w has the log",
            SsoError::Unreachable { .. } => "the login could not be reached, w has the log",
            _ => "the login failed, w has the log",
        }
        .to_string()
    }

    /// The same for a request to ESI that failed.
    pub(super) fn reason_of_esi(error: &EsiError) -> String {
        match error {
            EsiError::Esi {
                status: status @ (401 | 403),
                ..
            } => format!("ESI answered {status}: --login again"),
            EsiError::Esi { status, .. } => format!("ESI answered {status}, w has the log"),
            error if error.is_unanswered() => "ESI could not be reached, w has the log".to_string(),
            _ => "ESI's answer was not understood, w has the log".to_string(),
        }
    }

    /// Where the logins for the waypoints come from.
    pub(in crate::tui) enum Login {
        /// The saved logins in these directories, read each time the dialog opens. A character
        /// whose login is read again as it was keeps the login in use, and its access token.
        Files(Paths),
        /// These logins, in this order. Tests give theirs so.
        #[cfg_attr(not(test), allow(dead_code))]
        Open(Vec<Login1>),
    }

    /// What a check of a character found, for the dialog it was asked for.
    pub(in crate::tui) enum Seen {
        Jumps(Known<super::Jumps>),
        /// Whether it is in game, and until when ESI keeps that answer.
        Online(Known<(bool, i64)>),
    }

    /// The character dialog, the waypoints being set, and where the logins for them come from.
    /// The checks and the requests run beside the jobs and ask nothing of the data in memory. The
    /// view's flag that waypoints are being set is set only here.
    #[derive(Default)]
    pub(in crate::tui) struct Run {
        login: Option<Login>,
        /// The logins read last from the files, kept for their access tokens.
        kept: Vec<Login1>,
        dialog: Option<Open>,
        /// How many dialogs were opened, which numbers them so that what a closed one's checks
        /// report is ignored.
        opened: u64,
        /// How many runs were started, which numbers them so that what a stopped one reports is
        /// ignored.
        started: u64,
        /// The number of the run in progress, and its task.
        running: Option<(u64, Task)>,
    }

    /// The dialog open: its number, the route, and its characters in its order.
    struct Open {
        id: u64,
        route: Vec<Stop>,
        entries: Vec<Entry>,
    }

    /// A character of the dialog.
    struct Entry {
        login: Login1,
        /// When ESI's last answer of whether it is in game stops being current.
        until: Option<i64>,
        /// When it was asked again whether it is in game, until the answer is in: the view then
        /// says what ESI answered.
        asked_again: Option<i64>,
        /// Its check, or the question asked again.
        check: Option<Task>,
    }

    impl Open {
        fn stop_checks(&mut self) {
            for task in self
                .entries
                .iter_mut()
                .filter_map(|entry| entry.check.take())
            {
                task.abort();
            }
        }
    }

    impl Run {
        /// A run that sets waypoints with `login`.
        pub fn with_login(login: Login) -> Self {
            Self {
                login: Some(login),
                ..Self::default()
            }
        }

        /// Whether `id` is the run in progress, not one that was stopped.
        pub fn current(&self, id: u64) -> bool {
            self.running.as_ref().is_some_and(|(run, _)| *run == id)
        }

        /// The logins to choose from, in their order.
        pub(in crate::tui) fn logins(&mut self) -> Result<Vec<Login1>, SsoError> {
            match &self.login {
                None => Err(SsoError::NotLoggedIn),
                Some(Login::Open(logins)) => Ok(logins.clone()),
                Some(Login::Files(paths)) => {
                    self.kept = sso::open(paths, &self.kept)?;
                    Ok(self.kept.clone())
                }
            }
        }

        /// Opens the character dialog for `route`, whose first system is `to`, unless there is no
        /// login: then the view says how to log in and nothing else changes. Each character's
        /// location and status are asked on a task of its own, and its jumps counted on `graph`.
        pub fn open(
            &mut self,
            app: &mut App,
            client: Arc<EsiClient>,
            sender: UnboundedSender<Message>,
            graph: Arc<Graph>,
            route: Vec<Stop>,
            to: String,
        ) {
            if self.running.is_some() {
                return;
            }
            let logins = match self.logins() {
                Ok(logins) => logins,
                Err(error) => {
                    let no_login = said_of_login(&error);
                    if let Some(line) = no_login.logged {
                        app.push_log(line);
                    }
                    return app.complain(no_login.said);
                }
            };
            self.close();
            self.opened += 1;
            let id = self.opened;
            let target = route.first().map(|stop| stop.system);
            let mut pilots = Vec::new();
            let mut entries = Vec::new();
            for (at, login) in logins.into_iter().enumerate() {
                let name = sso::name_of(login.named()).to_string();
                let check = match login.named().map(|character| character.id) {
                    None => {
                        let why = "the login names no character".to_string();
                        pilots.push(Pilot {
                            name,
                            jumps: Known::Unknown(why.clone()),
                            online: Known::Unknown(why),
                        });
                        None
                    }
                    Some(character) => {
                        pilots.push(Pilot::asking(&name));
                        let report = Reporter::new(&sender, id, at);
                        let (client, login, graph) = (client.clone(), login.clone(), graph.clone());
                        Some(rt::spawn(async move {
                            check(&client, &login, character, &name, &graph, target, &report).await;
                        }))
                    }
                };
                entries.push(Entry {
                    login,
                    until: None,
                    asked_again: None,
                    check,
                });
            }
            app.open_characters(Dialog {
                to,
                pilots,
                selected: 0,
            });
            self.dialog = Some(Open { id, route, entries });
        }

        /// Whether `id` is the dialog open.
        pub fn shows(&self, id: u64) -> bool {
            self.dialog.as_ref().is_some_and(|open| open.id == id)
        }

        /// Takes in what a check of the character at `at` found. Where it was asked again whether
        /// it is in game, the view says the answer: where ESI still says it is not, and its answer
        /// from before is still current, with the time ESI updates it.
        pub fn seen(&mut self, app: &mut App, at: usize, seen: Seen) {
            let online = match seen {
                Seen::Jumps(jumps) => return app.pilot_jumps(at, jumps),
                Seen::Online(online) => online,
            };
            let Some(entry) = self
                .dialog
                .as_mut()
                .and_then(|open| open.entries.get_mut(at))
            else {
                return;
            };
            let before = entry.until;
            if let Known::Is((_, until)) = online {
                entry.until = Some(until);
            }
            let asked = entry.asked_again.take();
            let name = sso::name_of(entry.login.named()).to_string();
            app.pilot_online(at, online.clone().map(|(online, _)| online));
            let Some(asked) = asked else { return };
            match online {
                Known::Is((true, _)) => app.say(format!("{name} is in game now. g sets the route")),
                Known::Is((false, until)) => {
                    let lead = match before.is_some_and(|before| before > asked) {
                        true => format!(
                            "ESI's answer is still the one it keeps until {}: {name} is not in \
                             game",
                            clock(until)
                        ),
                        false => format!(
                            "ESI says {name} is not in game, and keeps the answer until {}",
                            clock(until)
                        ),
                    };
                    app.say(format!("{lead}. G sets the route anyway"));
                }
                online => app.complain(format!(
                    "Not known whether {name} is in game: {}",
                    online.reason().unwrap_or("no answer")
                )),
            }
        }

        /// Closes the dialog and stops its checks. A run it started goes on.
        pub fn close(&mut self) {
            if let Some(mut open) = self.dialog.take() {
                open.stop_checks();
            }
        }

        /// Asks ESI again whether the character at `at` is in game; [`Self::seen`] says the answer.
        pub fn ask_again(
            &mut self,
            app: &mut App,
            client: Arc<EsiClient>,
            sender: UnboundedSender<Message>,
            at: usize,
        ) {
            let Some(open) = &mut self.dialog else { return };
            let report = Reporter::new(&sender, open.id, at);
            let Some(entry) = open.entries.get_mut(at) else {
                return;
            };
            let Some(character) = entry.login.named().map(|character| character.id) else {
                return;
            };
            app.pilot_online(at, Known::Asking);
            let login = entry.login.clone();
            let name = sso::name_of(login.named()).to_string();
            entry.asked_again = Some(crate::esi::unix_now());
            let asking = rt::spawn(async move {
                let online = match token(&login, &name, &report).await {
                    Ok(token) => online(&client, character, &token, &name, &report).await,
                    Err(why) => Known::Unknown(why),
                };
                report.seen(Seen::Online(online));
            });
            // Its check is over: the key asks again only once ESI said where it is not in game.
            if let Some(check) = entry.check.replace(asking) {
                check.abort();
            }
        }

        /// Starts setting the dialog's route for the character at `at`, through its login. The
        /// dialog stays open where `keep` is set, as for `G`; else it is closed, and its checks
        /// stopped.
        pub fn start(
            &mut self,
            app: &mut App,
            client: Arc<EsiClient>,
            sender: UnboundedSender<Message>,
            at: usize,
            keep: bool,
        ) {
            if self.running.is_some() {
                return;
            }
            let Some(open) = &self.dialog else { return };
            let Some(entry) = open.entries.get(at) else {
                return;
            };
            let (login, route) = (entry.login.clone(), open.route.clone());
            let name = sso::name_of(login.named()).to_string();
            if !keep {
                self.close();
            }
            self.started += 1;
            let id = self.started;
            let text = format!("Setting {} for {name}", route_text(&route));
            app.waypoints_started(text);
            let task = rt::spawn(async move {
                let log = |line| {
                    let _ = sender.send(Message {
                        run: None,
                        event: Event::WaypointLog(id, line),
                    });
                };
                let said = send(&client, &login, &route, &name, log).await;
                let _ = sender.send(Message {
                    run: None,
                    event: Event::WaypointsDone(id, said),
                });
            });
            self.running = Some((id, task));
        }

        /// As the view quits: closes the dialog, stopping its checks, and stops the run in
        /// progress. A refresh they started goes on.
        pub fn quit(&mut self) {
            self.close();
            if let Some((_, task)) = self.running.take() {
                task.abort();
            }
        }

        /// The run in progress is over, with what it said.
        pub fn finish(&mut self, app: &mut App, said: Said) {
            self.running = None;
            app.waypoints_ended(Some(said));
        }

        /// Stops the run in progress, if there is one, saying `said`. The requests answered stay
        /// set in the game, and the one in flight is dropped.
        pub fn stop(&mut self, app: &mut App, said: Option<Said>) {
            if let Some((_, task)) = self.running.take() {
                task.abort();
            }
            app.waypoints_ended(said);
        }
    }

    /// Where the checks of the character at `at` in the dialog `id` report to.
    struct Reporter {
        sender: UnboundedSender<Message>,
        id: u64,
        at: usize,
    }

    impl Reporter {
        fn new(sender: &UnboundedSender<Message>, id: u64, at: usize) -> Self {
            Self {
                sender: sender.clone(),
                id,
                at,
            }
        }

        fn seen(&self, seen: Seen) {
            let _ = self.sender.send(Message {
                run: None,
                event: Event::Pilot(self.id, self.at, seen),
            });
        }

        /// A line for the log, which it keeps after the dialog closed.
        fn log(&self, line: String) {
            let _ = self.sender.send(Message {
                run: None,
                event: Event::Log(line),
            });
        }
    }

    /// What the status line and the dialog say of a request that EVE's login refused, whose
    /// OAuth code is `code`. The log has the rest, and for `invalid_scope` how to mend it.
    pub(super) fn refused_request(code: &str) -> String {
        format!("EVE's login refused the request ({code}), w has the log")
    }

    /// When to try again, in the time zone of this machine: `HH:MM:SS`, with the day and month
    /// before it where that is not today; none where the time cannot be shown.
    pub(super) fn retry_time(at: i64) -> Option<String> {
        use chrono::TimeZone;
        let time = chrono::Local.timestamp_opt(at, 0).single()?;
        let format = match time.date_naive() == chrono::Local::now().date_naive() {
            true => "%H:%M:%S",
            false => "%-d %b %H:%M:%S",
        };
        Some(time.format(format).to_string())
    }

    /// `HH:MM:SS` of the unix time `at`, in the time zone of this machine.
    pub(super) fn clock(at: i64) -> String {
        use chrono::TimeZone;
        chrono::Local.timestamp_opt(at, 0).single().map_or_else(
            || "?".to_string(),
            |time| time.format("%H:%M:%S").to_string(),
        )
    }

    /// A current access token of `login`, or why the dialog has none, logged with `name`.
    async fn token(
        login: &sso::Session<TokenFile>,
        name: &str,
        report: &Reporter,
    ) -> Result<String, String> {
        login.access_token().await.map_err(|error| {
            report.log(format!("{name}: {}", shown(&error)));
            reason_of_login(&error)
        })
    }

    /// Whether the character is in game, and until when ESI keeps that answer.
    async fn online(
        client: &EsiClient,
        character: u64,
        token: &str,
        name: &str,
        report: &Reporter,
    ) -> Known<(bool, i64)> {
        match client.online(character, token).await {
            Ok((online, until)) => Known::Is((online.online, until)),
            Err(error) => {
                report.log(format!("{name}: whether in game: {}", shown(&error)));
                Known::Unknown(reason_of_esi(&error))
            }
        }
    }

    /// Asks where the character is and whether it is in game, both at once, and reports its jumps
    /// to `target` and its status.
    async fn check(
        client: &EsiClient,
        login: &sso::Session<TokenFile>,
        character: u64,
        name: &str,
        graph: &Graph,
        target: Option<i32>,
        report: &Reporter,
    ) {
        let token = match token(login, name, report).await {
            Ok(token) => token,
            Err(why) => {
                report.seen(Seen::Jumps(Known::Unknown(why.clone())));
                return report.seen(Seen::Online(Known::Unknown(why)));
            }
        };
        let (location, online) = tokio::join!(
            client.location(character, &token),
            online(client, character, &token, name, report)
        );
        let jumps = match location {
            Ok((location, _)) => match target {
                Some(target) => jumps(graph, location.solar_system_id, target),
                None => Known::Unknown("there is no waypoint".to_string()),
            },
            Err(error) => {
                report.log(format!("{name}: location: {}", shown(&error)));
                Known::Unknown(reason_of_esi(&error))
            }
        };
        report.seen(Seen::Jumps(jumps));
        report.seen(Seen::Online(online));
    }

    /// Sets the waypoints one request at a time, the first clearing the others, and returns what
    /// to say. A request that is refused or fails stops the rest, and one whose answer was lost is
    /// not sent again: the view says it may or may not be set. `log` takes a line for each request
    /// that was answered, with its HTTP status, and for what stopped the route.
    async fn send(
        client: &EsiClient,
        login: &sso::Session<TokenFile>,
        route: &[Stop],
        name: &str,
        mut log: impl FnMut(String),
    ) -> Said {
        for (done, stop) in route.iter().enumerate() {
            // Asked for each time: it refreshes the access token when it has expired.
            let token = match login.access_token().await {
                Ok(token) => token,
                Err(error) => {
                    let no_login = said_of_login(&error);
                    log(no_login.logged.unwrap_or_else(|| shown(&error)));
                    let text = match done {
                        0 => no_login.said,
                        done => format!("{}. {done} of {} were set", no_login.said, route.len()),
                    };
                    return Said {
                        text,
                        problem: true,
                    };
                }
            };
            let first = done == 0;
            match client.set_waypoint(stop.id, first, &token).await {
                Ok(status) => log(format!("Waypoint set: {} ({status})", stop.name)),
                Err(error) => {
                    let text = shown(&error);
                    log(format!("Waypoint for {} failed: {text}", stop.name));
                    let why = match &error {
                        EsiError::Esi { status, .. } => format!("ESI answered {status}"),
                        _ => cut(&text, 60),
                    };
                    let lead = match done {
                        0 => "Nothing set".to_string(),
                        done => format!("{done} of {} set", route.len()),
                    };
                    let text = match may_have_acted(&error) {
                        true => format!("{lead}: {why}, so {} may or may not be set", stop.name),
                        false => format!("{lead}: {why} for {}", stop.name),
                    };
                    return Said {
                        text,
                        problem: true,
                    };
                }
            }
        }
        Said {
            text: format!("Set {} for {name}", route_text(route)),
            problem: false,
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::native::{reason_of_esi, reason_of_login, retry_time, said_of_login};
    use super::*;
    use crate::sso::SsoError;

    fn ids(route: &[Stop]) -> Vec<i64> {
        route.iter().map(|stop| stop.id).collect()
    }

    fn spot(location: i64) -> Spot {
        Spot {
            system: 30_000_000 + (location % 1000) as i32,
            location,
        }
    }

    #[test]
    fn a_deal_is_its_source_and_its_destination() {
        let route = deal_stops((spot(60_000_001), "Here"), (spot(60_000_004), "There"));
        assert_eq!(ids(&route), [60_000_001, 60_000_004]);
        assert_eq!(route[0].system, 30_000_001, "the system goes with it");
        assert_eq!(route_text(&route), "2 waypoints: Here, There");
        // A deal inside one station is one waypoint.
        let route = deal_stops((spot(7), "Here"), (spot(7), "Here"));
        assert_eq!(route_text(&route), "1 waypoint: Here");
    }

    #[test]
    fn names_from_outside_are_made_printable() {
        let stop = Stop::new(spot(1), "A\u{1b}[31mB\nC");
        assert_eq!(stop.name, "A\u{fffd}[31mB\u{fffd}C");
    }

    #[test]
    fn text_from_outside_is_made_printable_and_cut() {
        let error = EsiError::Esi {
            status: 400,
            message: "bad\u{1b}[2J\u{202e}text".to_string(),
        };
        let text = shown(&error);
        assert!(
            !text.contains('\u{1b}') && !text.contains('\u{202e}'),
            "{text}"
        );
        let long = EsiError::Esi {
            status: 400,
            message: "x".repeat(1000),
        };
        assert!(shown(&long).chars().count() <= 203);
    }

    #[test]
    fn only_a_refusal_is_known_not_to_have_been_acted_on() {
        let esi = |status| EsiError::Esi {
            status,
            message: String::new(),
        };
        for status in [400, 403, 420, 429] {
            assert!(!may_have_acted(&esi(status)), "{status}");
        }
        assert!(may_have_acted(&esi(503)));
        assert!(may_have_acted(&EsiError::Throttle { status: 502 }));
    }

    #[test]
    fn a_login_that_is_missing_or_refused_says_to_log_in_on_one_line() {
        let missing = [
            SsoError::NotLoggedIn,
            SsoError::NoConfig {
                path: "sso.json".into(),
            },
        ];
        for error in missing {
            let no_login = said_of_login(&error);
            let said = no_login.said;
            assert!(said.contains("--login") && said.len() <= 80, "{said}");
            assert_eq!(no_login.logged, None);
        }
        let refused = SsoError::Refused {
            what: "the refresh",
            detail: "invalid_grant\u{1b}[2J".to_string(),
            retry: false,
        };
        let no_login = said_of_login(&refused);
        let said = no_login.said;
        assert!(said.contains("Log in again") && said.len() <= 80, "{said}");
        let logged = no_login.logged.unwrap();
        assert!(logged.contains("invalid_grant") && !logged.contains('\u{1b}'));
    }

    #[test]
    fn a_login_that_cannot_be_reached_does_not_ask_for_a_new_one() {
        let unreachable = SsoError::Unreachable {
            what: "the refresh",
            detail: "no connection".to_string(),
        };
        let no_login = said_of_login(&unreachable);
        assert_eq!(
            no_login.said,
            "Waypoints were not set: EVE's login could not be reached for the refresh. w has the log"
        );
        assert!(no_login.logged.unwrap().ends_with("no connection"));
    }

    /// P13-6: what the dialog's reason and the status line say of each answer of the token
    /// endpoint that refuses neither the login nor the application, refreshed against a stand-in:
    /// that EVE's login did not answer now, its status, that `g` tries again, and when
    /// `Retry-After` said; never to log in again.
    #[tokio::test]
    async fn a_login_that_did_not_answer_now_says_g_tries_again_and_when() {
        use crate::esi::test_server::{Reply, Server};
        use crate::sso::{Endpoints, Saved, Session, SsoConfig};
        let now = crate::esi::unix_now();
        for (status, body, retry_after) in [
            (429, "", Some(300)),
            (429, "", None),
            (408, "", None),
            (403, "<html>blocked</html>", None),
            (400, r#"{"error":"temporarily_unavailable"}"#, Some(60)),
        ] {
            let server = Server::start(move |_| match retry_after {
                Some(seconds) => Reply::new(status, body).header("retry-after", seconds),
                None => Reply::new(status, body),
            })
            .await;
            let session = Session::new(
                SsoConfig {
                    client_id: "0123456789abcdef".to_string(),
                    port: 8642,
                },
                Endpoints {
                    authorize: "https://sso.invalid/".to_string(),
                    token: format!("{}/v2/oauth/token", server.base),
                },
                Unsaving,
                Saved {
                    refresh_token: "refresh-1".to_string(),
                    character: None,
                },
                crate::sso::client(false),
            );
            let error = session.access_token().await.unwrap_err();
            let reason = reason_of_login(&error);
            let said = said_of_login(&error).said;
            for text in [&reason, &said] {
                assert!(
                    text.starts_with("EVE's login did not answer now (")
                        && text.contains(&status.to_string())
                        && text.contains("g ")
                        && !text.contains("--login"),
                    "{status}: {text}"
                );
            }
            assert!(said.contains("g tries again"), "{said}");
            match retry_after {
                Some(_) => {
                    // The time `Retry-After` gave, in this machine's time zone; the test may
                    // straddle a second.
                    let near =
                        [0, 1].map(|late| retry_time(now + retry_after.unwrap() + late).unwrap());
                    for text in [&reason, &said] {
                        assert!(near.iter().any(|at| text.ends_with(at)), "{text}");
                    }
                }
                None => assert!(reason.ends_with("g tries again"), "{reason}"),
            }
            assert!(reason.chars().count() <= 66, "{reason}");
            assert!(said.chars().count() <= 80, "{said}");
            assert_eq!(server.requests().len(), 1);
        }
    }

    /// Fix round of P13-6: a time to try again that is not today has its day and month, and the
    /// texts still fit: the dialog's reason in 66 columns, the status line in 80.
    #[test]
    fn a_time_to_try_again_on_another_day_has_its_date_and_fits() {
        let now = crate::esi::unix_now();
        let today = retry_time(now).unwrap();
        assert_eq!(today.len(), 8, "{today}");
        // 15 Jan 2027 08:00:00 UTC, a day of two digits wherever the machine is.
        for at in [now + 2 * 86_400, 1_800_000_000] {
            let shown = retry_time(at).unwrap();
            assert!(shown.len() > 8 && shown.contains(' '), "{shown}");
            let error = SsoError::NotNow {
                what: "the saved login",
                status: 429,
                retry_at: Some(at),
                detail: "HTTP 429".to_string(),
            };
            let reason = reason_of_login(&error);
            let said = said_of_login(&error).said;
            assert!(
                reason.ends_with(&format!("g again from {shown}")),
                "{reason}"
            );
            assert!(
                said.ends_with(&format!("g tries again after {shown}")),
                "{said}"
            );
            assert!(reason.chars().count() <= 66, "{reason}");
            assert!(said.chars().count() <= 80, "{said}");
        }
    }

    /// Fix round of P13-6, the user's choice: `invalid_request` and `invalid_scope` are a fault
    /// that lasts: said as refused, with the log, and no `g` again; the log says, for
    /// `invalid_scope`, that `--login` with the character mends it.
    #[test]
    fn a_refused_request_says_so_and_not_that_g_tries_again() {
        for code in ["invalid_request", "invalid_scope"] {
            let error = SsoError::RequestRefused {
                what: "the saved login",
                code,
                detail: format!("HTTP 400, {code}"),
            };
            assert!(!error.needs_login());
            let want = format!("EVE's login refused the request ({code}), w has the log");
            let no_login = said_of_login(&error);
            assert_eq!(no_login.said, want);
            assert_eq!(reason_of_login(&error), want);
            assert!(want.chars().count() <= 66, "{want}");
            let logged = no_login.logged.unwrap();
            assert_eq!(
                logged
                    .contains("--login with the character logs it in with the needed permissions"),
                code == "invalid_scope",
                "{logged}"
            );
        }
    }

    /// A store the tests of the texts never reach.
    struct Unsaving;

    impl crate::sso::RefreshStore for Unsaving {
        fn save(
            &self,
            _: &crate::sso::Saved,
            _: Option<&crate::sso::Saved>,
        ) -> Result<(), SsoError> {
            unreachable!("nothing is saved")
        }
    }

    #[test]
    fn an_application_refused_names_sso_json_and_asks_for_no_new_login() {
        let error = SsoError::BadClient {
            what: "the saved login",
            detail: "HTTP 401, invalid_client".to_string(),
        };
        let reason = reason_of_login(&error);
        let no_login = said_of_login(&error);
        for text in [&reason, &no_login.said] {
            assert!(
                text.contains("sso.json") && !text.contains("--login"),
                "{text}"
            );
        }
        assert!(reason.chars().count() <= 48, "{reason}");
        assert!(no_login.said.chars().count() <= 80, "{}", no_login.said);
        assert!(no_login.logged.unwrap().contains("invalid_client"));
    }

    /// From 1 to 3 the shortest way passes 4, of 0.3; through 0.5 and above it is 1 - 2 - 5 - 3.
    /// 6 has no gates, and Zarzakh is a shortcut from 1 to 5 that is never taken.
    fn shortcut() -> Graph {
        const ZARZAKH: i32 = 30_100_000;
        Graph::new(&crate::graph::tests::world(
            &[
                (1, 0.9, 1),
                (2, 0.8, 1),
                (3, 0.7, 1),
                (4, 0.3, 1),
                (5, 0.6, 1),
                (6, 0.9, 1),
                (ZARZAKH, -1.0, 1),
            ],
            &[
                (1, 2),
                (2, 5),
                (5, 3),
                (1, 4),
                (4, 3),
                (1, ZARZAKH),
                (ZARZAKH, 3),
            ],
        ))
    }

    #[test]
    fn the_jumps_are_counted_by_the_shortest_route_and_through_high_security_alone() {
        let graph = shortcut();
        let both = |shortest, safe| Known::Is(Jumps { shortest, safe });
        assert_eq!(jumps(&graph, 1, 3), both(Some(2), Some(3)));
        assert_eq!(jumps(&graph, 3, 1), both(Some(2), Some(3)));
        // The low-security system at an end counts as an end.
        assert_eq!(jumps(&graph, 4, 3), both(Some(1), Some(1)));
        assert_eq!(jumps(&graph, 2, 2), both(Some(0), Some(0)));
        assert_eq!(jumps(&graph, 6, 1), both(None, None));
        let Known::Unknown(why) = jumps(&graph, 31_000_001, 1) else {
            panic!("a system off the map")
        };
        assert!(why.contains("no gates"), "{why}");
    }

    #[test]
    fn the_reasons_of_the_dialog_are_short_and_say_what_to_do() {
        let refused = SsoError::Refused {
            what: "the saved login",
            detail: "invalid_grant".to_string(),
            retry: false,
        };
        let unreachable = SsoError::Unreachable {
            what: "the saved login",
            detail: "x".repeat(500),
        };
        let forbidden = EsiError::Esi {
            status: 403,
            message: "token is not valid for scope".to_string(),
        };
        let failed = EsiError::Esi {
            status: 503,
            message: String::new(),
        };
        let reasons = [
            reason_of_login(&refused),
            reason_of_login(&unreachable),
            reason_of_esi(&forbidden),
            reason_of_esi(&failed),
        ];
        assert!(reasons[0].contains("--login"), "{}", reasons[0]);
        assert!(
            reasons[1].contains("could not be reached"),
            "{}",
            reasons[1]
        );
        assert!(reasons[2].contains("403") && reasons[2].contains("--login"));
        for reason in reasons {
            assert!(reason.chars().count() <= 48, "{reason}");
        }
    }

    /// The logins in the files are read each time the dialog opens, so that one logged in while
    /// the view runs is offered; one read again keeps the login in use. Nothing is sent.
    #[test]
    fn the_logins_in_the_files_are_read_each_time_and_those_in_use_kept() {
        use crate::sso::{Character, RefreshStore, Saved, TokenFile};
        let dir = crate::esi::cache::scratch_dir("waypoint_files");
        let paths = crate::Paths {
            cache: dir.join("cache"),
            data: dir.join("data"),
            config: dir.join("config"),
        };
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(
            paths.config.join("sso.json"),
            r#"{"client_id": "0123456789abcdef", "port": 8642}"#,
        )
        .unwrap();
        let store = TokenFile::in_dir(&paths.data);
        let pilot = |id, name: &str| Saved {
            refresh_token: format!("r-{id}"),
            character: Some(Character {
                id,
                name: name.to_string(),
            }),
        };
        store.save(&pilot(1, "First"), None).unwrap();
        let mut run = Run::with_login(Login::Files(paths.clone()));
        let first = run.logins().unwrap();
        assert_eq!(first.len(), 1);
        store.save(&pilot(2, "Second"), None).unwrap();
        let both = run.logins().unwrap();
        let names: Vec<&str> = both
            .iter()
            .map(|login| login.named().unwrap().name.as_str())
            .collect();
        assert_eq!(names, ["First", "Second"]);
        assert!(std::sync::Arc::ptr_eq(&first[0], &both[0]));
        let _ = std::fs::remove_dir_all(dir);
    }
}
