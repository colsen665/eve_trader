//! The login in the terminal: the settings file, the refresh token's file, and the callback's
//! listener on the loopback addresses.

use super::Unsaved;
use super::{
    ASSETS_SCOPE, CONFIG_FILE, Character, Endpoints, GRANTS_SCOPE, LOCK_FILE, Logins, Pkce,
    RefreshStore, Saved, Session, SsoConfig, SsoError, TOKEN_FILE, authorize_url, character_of,
    exchange_code, http_client, name_of, new_state, read_callback, scopes_of,
};
use crate::Paths;
use crate::format::{cut, json_problem, printable};
use crate::text_store::{FileStore, TextStore};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{LazyLock, Weak};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

/// How long `--login` waits for the callback.
const CALLBACK_WAIT: Duration = Duration::from_secs(5 * 60);
/// How long a request's head may take to arrive once connected, and its largest size.
const REQUEST_WAIT: Duration = Duration::from_secs(10);
const REQUEST_BYTES: usize = 16 * 1024;
/// The most connections a login takes before it ends without its callback.
const MOST_REQUESTS: usize = 32;

/// The error of a file operation `what`, such as "cannot read", on `path`.
fn io(what: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> SsoError {
    let path = path.to_path_buf();
    move |error| SsoError::Io { what, path, error }
}

/// The application's settings from [`CONFIG_FILE`] in `dir`, or what is missing and how to add it.
pub fn load_config(dir: &Path) -> Result<SsoConfig, SsoError> {
    let store = FileStore::new(dir);
    let path = store.path(CONFIG_FILE);
    match store.get(CONFIG_FILE).map_err(io("cannot read", &path))? {
        Some(text) => {
            SsoConfig::parse(&text).map_err(|problem| SsoError::BadConfig { path, problem })
        }
        None => Err(SsoError::NoConfig { path }),
    }
}

/// [`TOKEN_FILE`] in the data directory: the characters logged in ([`Logins`]), kept by a private
/// [`FileStore`]: readable and writable by the user alone from its creation on Unix.
#[derive(Debug, Clone)]
pub struct TokenFile {
    store: FileStore,
    /// How long a change waits for another program's lock of the file.
    lock_wait: Duration,
}

impl TokenFile {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            store: FileStore::private(dir),
            lock_wait: LOCK_WAIT,
        }
    }

    /// The same file, whose changes wait `lock_wait` for another program's lock.
    #[cfg(test)]
    pub(crate) fn waiting(mut self, lock_wait: Duration) -> Self {
        self.lock_wait = lock_wait;
        self
    }

    pub fn path(&self) -> PathBuf {
        self.store.path(TOKEN_FILE)
    }

    /// Deletes the file, and says whether it was there. Called within [`Self::changing`].
    fn delete(&self) -> Result<bool, SsoError> {
        self.store
            .remove(TOKEN_FILE)
            .map_err(io("cannot delete", &self.path()))
    }

    /// The characters logged in, none where there is no file. A damaged file is said by the kind
    /// of fault and where, never its text.
    pub fn logins(&self) -> Result<Logins, SsoError> {
        let path = self.path();
        let Some(text) = self
            .store
            .get(TOKEN_FILE)
            .map_err(io("cannot read", &path))?
        else {
            return Ok(Logins::default());
        };
        Logins::parse(&text).map_err(|error| SsoError::BadTokenFile {
            path,
            problem: json_problem(&error),
        })
    }

    /// Runs `change` while no other change of the file runs, in this process or another, such as
    /// a view's save of a new refresh token and `--logout`: so that neither undoes the other. A
    /// change reads the file, changes it and writes it within `change`. Where another program
    /// holds the lock longer than the file's wait, nothing is changed and the error says so.
    pub fn changing<T>(
        &self,
        change: impl FnOnce(&Self) -> Result<T, SsoError>,
    ) -> Result<T, SsoError> {
        self.changing_within(self.lock_wait, &AtomicBool::new(false), change)
    }

    /// [`Self::changing`], waiting at most `wait` for the lock, and no longer once `stop` is set.
    fn changing_within<T>(
        &self,
        wait: Duration,
        stop: &AtomicBool,
        change: impl FnOnce(&Self) -> Result<T, SsoError>,
    ) -> Result<T, SsoError> {
        let path = self.store.path(LOCK_FILE);
        let start = std::time::Instant::now();
        // Whether to try again, after a pause, or the error that ends the wait.
        let again = || match start.elapsed() < wait && !stop.load(Ordering::SeqCst) {
            true => {
                std::thread::sleep(Duration::from_millis(20));
                Ok(())
            }
            false => Err(SsoError::Locked {
                path: path.clone(),
                waited: start.elapsed().as_secs_f64(),
            }),
        };
        let _changing = loop {
            match Changing::mark(&path) {
                Some(changing) => break changing,
                None => again()?,
            }
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io("cannot create", dir))?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let lock = options.open(&path).map_err(io("cannot open", &path))?;
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(std::fs::TryLockError::WouldBlock) => again()?,
                Err(std::fs::TryLockError::Error(error)) => {
                    return Err(io("cannot lock", &path)(error));
                }
            }
        }
        // Closing the file at the end releases the lock.
        change(self)
    }

    /// Deletes what stopped writes of the file left, after a logout that `done` says, and adds
    /// how many there were to it. Called within [`Self::changing`], where no write of the file is
    /// in progress. Where one cannot be deleted, the error says it, and that the logout was done.
    fn sweep(&self, done: String) -> Result<String, SsoError> {
        match self.store.remove_temps(TOKEN_FILE) {
            Ok(temps) => Ok(done + &temps_deleted(temps)),
            Err((path, error)) => Err(SsoError::NotSwept { done, path, error }),
        }
    }

    /// Writes `logins`, or deletes the file where there are none. Called within
    /// [`Self::changing`].
    fn write(&self, logins: &Logins) -> Result<(), SsoError> {
        if logins.characters.is_empty() {
            return self.delete().map(|_| ());
        }
        self.store
            .set(TOKEN_FILE, &logins.text())
            .map_err(io("cannot write", &self.path()))
    }
}

/// The lock files of the changes in progress in this process: one change of a file at a time
/// within the process, while the lock file's lock orders processes.
static CHANGING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// A change in progress of the file whose lock file is the path, until dropped.
struct Changing(PathBuf);

impl Changing {
    /// Marks the change of `path`, unless one is in progress.
    fn mark(path: &Path) -> Option<Self> {
        let mut changing = lock(&CHANGING);
        if changing.iter().any(|other| other == path) {
            return None;
        }
        changing.push(path.to_path_buf());
        Some(Self(path.to_path_buf()))
    }
}

impl Drop for Changing {
    fn drop(&mut self) {
        lock(&CHANGING).retain(|other| *other != self.0);
    }
}

/// How long the program waits for refreshes as it quits before it says so.
const SAY_AFTER: Duration = Duration::from_millis(500);

/// How long a change of the login file waits for another program's lock before it fails.
const LOCK_WAIT: Duration = Duration::from_secs(10);

/// What counts the refreshes of access tokens in flight and keeps the sessions, whose new refresh
/// tokens may be unsaved, for the program's end. One serves the process; tests make their own.
pub struct Tracker {
    in_flight: AtomicUsize,
    quitting: AtomicBool,
    /// Set where the end's wait was stopped, as by Ctrl-C: the saves then give up.
    stopped: Arc<AtomicBool>,
    sessions: std::sync::Mutex<Vec<Weak<dyn Unsaved>>>,
}

/// How the program's end went.
#[derive(Debug, Default)]
pub(crate) struct Finished {
    /// Whether the refreshes in flight ended.
    pub refreshes_ended: bool,
    /// Whether the saves of the new refresh tokens not saved yet were all tried.
    pub saves_tried: bool,
    /// What could not be saved.
    pub unsaved: Vec<SsoError>,
}

/// One refresh in flight, from its start until it ends or is dropped.
struct Counted(Arc<Tracker>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.in_flight.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Tracker {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            in_flight: AtomicUsize::new(0),
            quitting: AtomicBool::new(false),
            stopped: Arc::default(),
            sessions: std::sync::Mutex::default(),
        })
    }

    /// Whether the program quits: [`Self::finish`] began.
    pub(super) fn quitting(&self) -> bool {
        self.quitting.load(Ordering::SeqCst)
    }

    /// The process's.
    pub(super) fn process() -> Arc<Self> {
        static PROCESS: LazyLock<Arc<Tracker>> = LazyLock::new(Tracker::new);
        PROCESS.clone()
    }

    /// Keeps `kept` until it is dropped, to save it at the end.
    pub(super) fn track<K: Unsaved + 'static>(&self, kept: &Arc<K>) {
        let weak: Weak<dyn Unsaved> = Arc::downgrade(kept) as Weak<dyn Unsaved>;
        let mut sessions = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sessions.retain(|session| session.strong_count() > 0);
        sessions.push(weak);
    }

    /// `refresh`, counted as in flight from now until it ends or is dropped; none once the
    /// program quits, so that none starts after [`Self::finish`] looked.
    pub(super) fn refreshing<F: Future>(
        self: &Arc<Self>,
        refresh: F,
    ) -> Option<impl Future<Output = F::Output> + use<F>> {
        self.in_flight.fetch_add(1, Ordering::SeqCst);
        let counted = Counted(self.clone());
        if self.quitting.load(Ordering::SeqCst) {
            return None;
        }
        Some(async move {
            let _counted = counted;
            refresh.await
        })
    }

    /// For the program's end: from now on no refresh starts. Waits for the refreshes in flight,
    /// calling `say` once it has waited [`SAY_AFTER`], then saves the new refresh tokens not saved
    /// yet, each on a thread for blocking work: all within `longest`, and no longer once `stop`
    /// ends.
    pub(crate) async fn finish(
        &self,
        longest: Duration,
        say: impl FnOnce(),
        stop: impl Future<Output = ()>,
    ) -> Finished {
        self.quitting.store(true, Ordering::SeqCst);
        let deadline = std::time::Instant::now() + longest;
        let finished = std::sync::Mutex::new(Finished::default());
        let finishing = async {
            let ended = self.wait(deadline, say).await;
            lock(&finished).refreshes_ended = ended;
            let sessions: Vec<_> = lock(&self.sessions)
                .iter()
                .filter_map(Weak::upgrade)
                .collect();
            for session in sessions {
                let wait = deadline.saturating_duration_since(std::time::Instant::now());
                let stopped = self.stopped.clone();
                let saved =
                    tokio::task::spawn_blocking(move || session.save_unsaved(wait, &stopped)).await;
                match saved {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => lock(&finished).unsaved.push(error),
                    Err(_) => return,
                }
            }
            lock(&finished).saves_tried = true;
        };
        tokio::select! {
            () = finishing => {}
            () = stop => self.stopped.store(true, Ordering::SeqCst),
        }
        finished
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    async fn wait(&self, deadline: std::time::Instant, say: impl FnOnce()) -> bool {
        let start = std::time::Instant::now();
        let mut say = Some(say);
        while self.in_flight.load(Ordering::SeqCst) > 0 {
            if std::time::Instant::now() >= deadline {
                return false;
            }
            if start.elapsed() >= SAY_AFTER
                && let Some(say) = say.take()
            {
                say();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        true
    }
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the program says on standard error of how its end went, a line each.
pub(crate) fn said_at_the_end(finished: &Finished) -> Vec<String> {
    let mut lines: Vec<String> = finished
        .unsaved
        .iter()
        .map(|error| format!("A new refresh token of a character could not be saved: {error}"))
        .collect();
    if !finished.refreshes_ended || !finished.saves_tried {
        lines.push(
            "The program ended before a character's new refresh token was saved, so it may be \
             lost. If that character's next use fails, eve_trader --login logs it in again"
                .to_string(),
        );
    }
    lines
}

/// At the program's end: waits for the refreshes in flight, so that a new refresh token one gets
/// is saved before the program ends and drops it, then saves the new refresh tokens that could
/// not be saved before: all within as long as a token request may take and a second, or until
/// Ctrl-C. Where it waits more than half a second it says so on standard error, as it does what
/// may not be saved.
pub async fn finish_refreshes() {
    let longest = super::TOKEN_TIMEOUT + Duration::from_secs(1);
    let say = || {
        eprintln!(
            "Waiting up to {} s for EVE's login to answer a refresh, so that its new token is \
             saved. Ctrl-C stops the wait",
            longest.as_secs()
        )
    };
    // Where Ctrl-C cannot be listened for, the wait has its bound alone.
    let interrupted = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let finished = Tracker::process().finish(longest, say, interrupted).await;
    for line in said_at_the_end(&finished) {
        eprintln!("{line}");
    }
}

impl RefreshStore for TokenFile {
    /// A new login replaces a damaged file, which no other could use; a refreshed one does not,
    /// and the damage is said.
    fn save(&self, saved: &Saved, before: Option<&Saved>) -> Result<(), SsoError> {
        self.changing(|store| store.put(saved, before))
    }

    fn save_within(
        &self,
        saved: &Saved,
        before: Option<&Saved>,
        wait: Duration,
        stop: &AtomicBool,
    ) -> Result<(), SsoError> {
        self.changing_within(wait.min(self.lock_wait), stop, |store| {
            store.put(saved, before)
        })
    }
}

impl TokenFile {
    /// The change of a save, within [`Self::changing`].
    fn put(&self, saved: &Saved, before: Option<&Saved>) -> Result<(), SsoError> {
        let mut logins = match (self.logins(), before) {
            (Err(SsoError::BadTokenFile { .. }), None) => Logins::default(),
            (logins, _) => logins?,
        };
        if logins.put(saved.clone(), before).is_none() {
            return Ok(());
        }
        self.write(&logins)
    }
}

/// A session for each character logged in, in their order, with the application's settings, for
/// authorized requests. A session of `kept` that holds a character's login as the file has it is
/// used again, with its access token. Without a character logged in it is
/// [`SsoError::NotLoggedIn`], whatever the settings.
pub fn open(
    paths: &Paths,
    kept: &[Arc<Session<TokenFile>>],
) -> Result<Vec<Arc<Session<TokenFile>>>, SsoError> {
    let store = TokenFile::in_dir(&paths.data);
    let logins = store.logins()?;
    if logins.characters.is_empty() {
        return Err(SsoError::NotLoggedIn);
    }
    let config = load_config(&paths.config)?;
    let mut http = None;
    let mut sessions = Vec::new();
    for saved in logins.characters {
        let session = match kept.iter().find(|session| session.holds(&saved)) {
            Some(session) => session.clone(),
            None => Arc::new(Session::new(
                config.clone(),
                Endpoints::eve(),
                store.clone(),
                saved,
                http.get_or_insert_with(http_client).clone(),
            )),
        };
        sessions.push(session);
    }
    Ok(sessions)
}

/// The saved logins, read again at each use, as [`open`] reads them: a session of a login read
/// again as it was is used again, with its access token. One is shared by the waypoints and the
/// scans that read assets, so that a character has one session in a program, and one refresh of
/// its token at a time.
pub struct SavedLogins {
    paths: Paths,
    kept: std::sync::Mutex<Vec<Arc<Session<TokenFile>>>>,
}

impl SavedLogins {
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            kept: std::sync::Mutex::default(),
        }
    }

    /// A session for each character logged in, in their order, as [`open`] gives them.
    pub fn open(&self) -> Result<Vec<Arc<Session<TokenFile>>>, SsoError> {
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *kept = open(&self.paths, &kept)?;
        Ok(kept.clone())
    }
}

/// The listeners the callback comes to: 127.0.0.1 and, where the host has IPv6, ::1, at one port.
pub struct Listener {
    v4: TcpListener,
    v6: Option<TcpListener>,
    port: u16,
}

/// `EAFNOSUPPORT`, which the standard library gives no kind of its own.
#[cfg(any(target_os = "linux", target_os = "android"))]
const NO_ADDRESS_FAMILY: i32 = 97;
#[cfg(windows)]
const NO_ADDRESS_FAMILY: i32 = 10047;
// macOS and the BSDs.
#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
const NO_ADDRESS_FAMILY: i32 = 47;

impl Listener {
    /// Listens on 127.0.0.1 at `port`, 0 for any, and on ::1 at the same port. A host without
    /// IPv6 listens on 127.0.0.1 alone; ::1 taken by another program is an error, as 127.0.0.1 is.
    pub async fn bind(port: u16) -> Result<Self, SsoError> {
        let listen = |address: String| move |error| SsoError::Listen { address, error };
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(listen(format!("127.0.0.1:{port}")))?;
        let port = v4
            .local_addr()
            .map_err(listen(format!("127.0.0.1:{port}")))?
            .port();
        let v6 = match TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await {
            Ok(v6) => Some(v6),
            Err(error)
                if error.kind() == ErrorKind::AddrNotAvailable
                    || error.raw_os_error() == Some(NO_ADDRESS_FAMILY) =>
            {
                None
            }
            Err(error) => return Err(listen(format!("[::1]:{port}"))(error)),
        };
        Ok(Self { v4, v6, port })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The addresses listened on, such as `127.0.0.1 and [::1]`.
    pub fn addresses(&self) -> &'static str {
        match self.v6 {
            Some(_) => "127.0.0.1 and [::1]",
            None => "127.0.0.1",
        }
    }
}

/// `--login`: the login page's address is printed, and the callback is waited for. Nothing is
/// written unless the code is exchanged. Returns what to print.
pub async fn login(paths: &Paths) -> Result<String, SsoError> {
    let config = load_config(&paths.config)?;
    let listener = Listener::bind(config.port).await?;
    let addresses = listener.addresses();
    let store = TokenFile::in_dir(&paths.data);
    let redirect = config.redirect_uri();
    let saved = login_with(
        &config,
        &Endpoints::eve(),
        listener,
        &store,
        &http_client(),
        |event| match event {
            Event::Address(url) => {
                println!("Log in to EVE in a browser at this address:\n\n{url}\n");
                println!(
                    "Waiting up to {} minutes for the login to come back to {redirect}, \
                     answered on {addresses} alone.",
                    CALLBACK_WAIT.as_secs() / 60
                );
            }
            Event::Refused => {
                eprintln!("A request that was not the login's callback was refused. Still waiting.")
            }
        },
        CALLBACK_WAIT,
    )
    .await?;
    let logins = store.logins()?;
    let number = logins
        .characters
        .iter()
        .position(|kept| kept.same_as(&saved))
        .map_or(logins.characters.len(), |at| at + 1);
    let lacking = match saved.holds_scope(ASSETS_SCOPE) {
        true => String::new(),
        false => format!(" Its login does not hold the scope {ASSETS_SCOPE}: {GRANTS_SCOPE}."),
    };
    Ok(format!(
        "Logged in to EVE{}. It is number {number} of {} logged in, kept in {}; --list lists \
         them, and --logout {number} logs this one out.{lacking}",
        named(saved.character.as_ref()),
        match logins.characters.len() {
            1 => "the one character".to_string(),
            count => format!("the {count} characters"),
        },
        store.path().display()
    ))
}

/// `--list`: the characters logged in, a line each with its number and name, or how to log in.
/// A character whose login lacks the assets scope (ADR 0037) says so on its line, with the
/// `--login` that grants it.
pub fn list(paths: &Paths) -> Result<String, SsoError> {
    let logins = TokenFile::in_dir(&paths.data).logins()?;
    if logins.characters.is_empty() {
        return Ok("No character is logged in to EVE. eve_trader --login logs one in.".to_string());
    }
    let lines: Vec<String> = logins
        .characters
        .iter()
        .enumerate()
        .map(|(at, saved)| {
            let lacking = match saved.holds_scope(ASSETS_SCOPE) {
                true => String::new(),
                false => format!("  (without the scope {ASSETS_SCOPE}: {GRANTS_SCOPE})"),
            };
            format!(
                "{:>2}  {}{lacking}",
                at + 1,
                name_of(saved.character.as_ref())
            )
        })
        .collect();
    Ok(lines.join("\n"))
}

/// ` as <name> (character <id>)`, or nothing where the token named no character.
fn named(character: Option<&Character>) -> String {
    character.map_or_else(String::new, |character| {
        format!(" as {} (character {})", character.name, character.id)
    })
}

/// What a login has to show as it waits.
pub enum Event<'a> {
    /// The login page's address, to open in a browser.
    Address(&'a str),
    /// A request that was not the login's callback was refused, and the login goes on.
    Refused,
}

/// The login with a listener already bound, `show` given its [`Event`]s. Requests are taken
/// within `wait`, at most [`MOST_REQUESTS`]; one that is not the login's callback is answered 400
/// and shown as [`Event::Refused`]. The callback is answered once its code has been
/// exchanged or refused, and ends the login; the listeners are closed as it comes. The refresh
/// token is saved in `store` on success alone.
pub async fn login_with(
    config: &SsoConfig,
    endpoints: &Endpoints,
    listener: Listener,
    store: &impl RefreshStore,
    http: &reqwest::Client,
    mut show: impl FnMut(Event<'_>),
    wait: Duration,
) -> Result<Saved, SsoError> {
    let pkce = Pkce::new();
    let state = new_state();
    show(Event::Address(&authorize_url(
        endpoints, config, &state, &pkce,
    )));
    let (mut socket, callback) = callback(listener, &state, &mut show, wait).await?;
    let outcome = async {
        let code = callback?;
        let now = crate::esi::unix_now();
        let tokens = exchange_code(http, endpoints, config, &code, &pkce.verifier, now).await?;
        let refresh_token = tokens.refresh_token.ok_or(SsoError::Unexpected {
            what: "the login's code",
            detail: "no refresh token".to_string(),
        })?;
        let saved = Saved {
            refresh_token,
            character: character_of(&tokens.access_token),
            scopes: scopes_of(&tokens.access_token),
        };
        store.save(&saved, None)?;
        Ok(saved)
    }
    .await;
    answer(&mut socket, &outcome).await;
    outcome
}

/// A connection, and the code or the refusal its request carries.
type Arrived = (TcpStream, Result<String, SsoError>);

/// Takes connections until one is the login's callback, each read on its own so that one that
/// sends nothing holds up none of the others.
async fn callback(
    listener: Listener,
    state: &str,
    show: &mut impl FnMut(Event<'_>),
    wait: Duration,
) -> Result<Arrived, SsoError> {
    let Listener { v4, v6, port } = listener;
    let accept_v6 = || async {
        match &v6 {
            Some(v6) => v6.accept().await,
            None => std::future::pending().await,
        }
    };
    let deadline = tokio::time::sleep(wait);
    tokio::pin!(deadline);
    let mut reading = JoinSet::new();
    let mut taken = 0;
    loop {
        let open = taken < MOST_REQUESTS;
        if !open && reading.is_empty() {
            return Err(SsoError::TooManyRequests(taken));
        }
        tokio::select! {
            () = &mut deadline => return Err(SsoError::NoCallback(wait)),
            accepted = v4.accept(), if open => {
                let (socket, _) = accepted.map_err(|error| SsoError::Listen {
                    address: format!("127.0.0.1:{port}"),
                    error,
                })?;
                taken += 1;
                reading.spawn(sort(socket, state.to_string(), port));
            }
            accepted = accept_v6(), if open => {
                let (socket, _) = accepted.map_err(|error| SsoError::Listen {
                    address: format!("[::1]:{port}"),
                    error,
                })?;
                taken += 1;
                reading.spawn(sort(socket, state.to_string(), port));
            }
            Some(read) = reading.join_next() => match read {
                Ok(Some(arrived)) => return Ok(arrived),
                Ok(None) | Err(_) => show(Event::Refused),
            },
        }
    }
}

/// The connection and what it carries where its request is the login's callback. Any other
/// request, one that does not arrive in time, or one for another host, is answered 400.
async fn sort(mut socket: TcpStream, state: String, port: u16) -> Option<Arrived> {
    let arrived = read_head(&mut socket)
        .await
        .filter(|head| head.method == "GET" && head.host_is_loopback(port))
        .and_then(|head| read_callback(&head.target, &state));
    match arrived {
        Some(callback) => Some((socket, callback)),
        None => {
            reply(
                &mut socket,
                "400 Bad Request",
                "eve_trader: this is not the login's callback",
            )
            .await;
            None
        }
    }
}

/// What the login reads of a request.
struct Head {
    method: String,
    target: String,
    hosts: Vec<String>,
}

impl Head {
    /// Whether the request names one of the loopback addresses at `port` as its host, and no
    /// other, as a browser does for the callback.
    fn host_is_loopback(&self, port: u16) -> bool {
        let allowed = [
            format!("localhost:{port}"),
            format!("127.0.0.1:{port}"),
            format!("[::1]:{port}"),
        ];
        !self.hosts.is_empty()
            && self.hosts.iter().all(|host| {
                allowed
                    .iter()
                    .any(|allowed| host.eq_ignore_ascii_case(allowed))
            })
    }
}

/// The request's head, or `None` when it does not arrive within [`REQUEST_WAIT`], is over
/// [`REQUEST_BYTES`], or has no first line.
async fn read_head(socket: &mut TcpStream) -> Option<Head> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 2048];
    let read = async {
        while !bytes.windows(4).any(|window| window == b"\r\n\r\n")
            && !bytes.windows(2).any(|window| window == b"\n\n")
        {
            match socket.read(&mut buffer).await {
                Ok(0) | Err(_) => return None,
                Ok(count) => bytes.extend_from_slice(&buffer[..count]),
            }
            if bytes.len() > REQUEST_BYTES {
                return None;
            }
        }
        Some(())
    };
    tokio::time::timeout(REQUEST_WAIT, read).await.ok()??;
    let head = String::from_utf8_lossy(&bytes);
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?.to_string(), first.next()?.to_string());
    let hosts = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.trim().eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim().to_string())
        .collect();
    Some(Head {
        method,
        target,
        hosts,
    })
}

/// Answers the browser with the outcome of the login.
async fn answer(socket: &mut TcpStream, outcome: &Result<Saved, SsoError>) {
    match outcome {
        Ok(saved) => {
            let text = format!(
                "Logged in to EVE{}. This tab can be closed; eve_trader has the login.",
                named(saved.character.as_ref())
            );
            reply(socket, "200 OK", &text).await;
        }
        Err(error @ SsoError::Callback(_)) => {
            reply(socket, "400 Bad Request", &format!("eve_trader: {error}")).await;
        }
        Err(error) => reply(socket, "502 Bad Gateway", &format!("eve_trader: {error}")).await,
    }
}

/// Answers in plain text, which shows nothing of the SSO's as markup, and closes.
async fn reply(socket: &mut TcpStream, status: &str, text: &str) {
    let reply = format!(
        "HTTP/1.1 {status}\r\ncontent-type: text/plain; charset=utf-8\r\n\
         x-content-type-options: nosniff\r\ncache-control: no-store\r\nconnection: close\r\n\
         content-length: {}\r\n\r\n{text}\n",
        text.len() + 1
    );
    let _ = socket.write_all(reply.as_bytes()).await;
    let _ = socket.shutdown().await;
}

/// `--logout N`: logs out the character with the number `number`, as `--list` gives it, and only
/// it, and says which. The file is deleted with the last one. A number not in the list, or a
/// damaged file, changes nothing. `--logout all` deletes the file whatever it holds. Each deletes
/// what stopped writes of the file left, which may hold a login. Returns what to print.
pub fn logout(paths: &Paths, number: Option<&str>) -> Result<String, SsoError> {
    let number = number.ok_or(SsoError::NoNumber)?;
    let store = TokenFile::in_dir(&paths.data);
    if number.trim() == "all" {
        return store.changing(logout_all);
    }
    store.changing(|store| {
        let mut logins = store.logins().map_err(|error| match error {
            SsoError::BadTokenFile { path, problem } => SsoError::DamagedLogout { path, problem },
            error => error,
        })?;
        let not_listed = || SsoError::NotListed(cut(&printable(number), 20));
        let at = number.trim().parse::<usize>().map_err(|_| not_listed())?;
        let gone = logins.remove(at).ok_or_else(not_listed)?;
        let name = name_of(gone.character.as_ref());
        let left = logins.characters.len();
        store.write(&logins)?;
        let done = match left {
            0 => format!(
                "Logged out character {at}, {name}, the last one: deleted {}. The login is not \
                 revoked at EVE",
                store.path().display()
            ),
            left => format!(
                "Logged out character {at}, {name}. {left} character{} still logged in; --list \
                 gives their numbers, which may have changed. The login is not revoked at EVE",
                if left == 1 { " is" } else { "s are" }
            ),
        };
        store.sweep(done)
    })
}

/// `--logout all`: deletes the file, whatever it holds, and what stopped writes of it left.
fn logout_all(store: &TokenFile) -> Result<String, SsoError> {
    let done = match store.delete()? {
        true => format!(
            "Logged out every character: deleted {}. The logins are not revoked at EVE",
            store.path().display()
        ),
        false => format!(
            "No character was logged in: there is no {}",
            store.path().display()
        ),
    };
    store.sweep(done)
}

/// What to add to a logout's text where it deleted `temps` temporary files.
fn temps_deleted(temps: usize) -> String {
    match temps {
        0 => ".".to_string(),
        1 => ". Deleted 1 temporary file that a stopped write of it left.".to_string(),
        temps => format!(". Deleted {temps} temporary files that stopped writes of it left."),
    }
}
