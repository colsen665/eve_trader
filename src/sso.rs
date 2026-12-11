//! The login to EVE's SSO (ADR 0032): OAuth 2.0's authorization code flow with PKCE, for a program
//! that keeps no secret, and the scopes that set waypoints, read a character's location and
//! whether it is in game, and read its assets (ADR 0037). Several characters can be logged in at
//! once ([`Logins`]).
//!
//! What is here builds for the page too: the settings file's form, PKCE, the authorize address,
//! the callback's check, the token requests, and a [`Session`] that hands out a current access
//! token over any [`RefreshStore`]. The terminal's parts, the files and the loopback listener, are
//! in `native`.
//!
//! EVE's endpoints, the fields of its token response, and the claims of its access token are
//! recalled, not checked (README.md, *Unverified*).

use crate::format::{cut, printable, with_sources};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{
    Event, Listener, SavedLogins, TokenFile, finish_refreshes, list, load_config, login,
    login_with, logout, open,
};
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

/// EVE's login page. Recalled, not checked.
pub const AUTHORIZE_URL: &str = "https://login.eveonline.com/v2/oauth/authorize/";
/// Where a code or a refresh token is exchanged for tokens. Recalled, not checked.
pub const TOKEN_URL: &str = "https://login.eveonline.com/v2/oauth/token";
/// The scopes asked for: setting the autopilot's waypoints, reading the character's location and
/// whether it is in game, for the character dialog (P13-5), and reading its assets (ADR 0037,
/// P19-2). The two location scopes and the assets scope are recalled, not checked.
pub const SCOPES: [&str; 4] = [
    "esi-ui.write_waypoint.v1",
    "esi-location.read_location.v1",
    "esi-location.read_online.v1",
    ASSETS_SCOPE,
];
/// The scope that reading a character's assets needs (ADR 0037). Recalled, not checked.
pub const ASSETS_SCOPE: &str = "esi-assets.read_assets.v1";
/// What grants a scope that a login lacks, as `--login`, `--list` and [`SsoError::LacksScope`]
/// say it.
pub const GRANTS_SCOPE: &str = "--login with the character again grants it, once the application \
                                on EVE's developer site has the scope";
/// The file in the configuration directory with the application's client ID and callback port.
pub const CONFIG_FILE: &str = "sso.json";
/// The file in the data directory with the refresh token.
pub const TOKEN_FILE: &str = "login.json";
/// The lock file beside [`TOKEN_FILE`] that one change of it at a time holds, across processes.
#[cfg(not(target_arch = "wasm32"))]
pub const LOCK_FILE: &str = "login.lock";
/// The path of the callback, on `localhost` at the port of [`CONFIG_FILE`].
pub const CALLBACK_PATH: &str = "/callback";
/// How long before its expiry an access token is refreshed.
const MARGIN_SECONDS: i64 = 60;
/// The shortest and longest lifetime of an access token that is believed; one outside is taken
/// as the nearer of the two.
const LIFETIME_SECONDS: (i64, i64) = (60, 24 * 60 * 60);
/// How long a request to the token endpoint may take.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a refresh that EVE refused waits before it is sent once more (chosen by the user on
/// 2026-12-10, P13-6).
const REFUSAL_PAUSE: Duration = Duration::from_secs(2);
/// The largest answer of the token endpoint that is read.
const REPLY_BYTES: usize = 64 * 1024;
/// The most characters of text from the SSO that an error shows.
const SHOWN_CHARS: usize = 200;
/// The most characters of a failed request's causes that an error shows: they name the address
/// and, through a proxy, the proxy's fault, which run past [`SHOWN_CHARS`].
const CAUSE_CHARS: usize = 600;
/// The most characters of a character's name that are kept. EVE's names are shorter (recalled).
const NAME_CHARS: usize = 64;

/// Where the SSO is: EVE's, or a stand-in in tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
}

impl Endpoints {
    pub fn eve() -> Self {
        Self {
            authorize: AUTHORIZE_URL.to_string(),
            token: TOKEN_URL.to_string(),
        }
    }
}

/// The application registered on EVE's developer site, as [`CONFIG_FILE`] gives it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SsoConfig {
    pub client_id: String,
    /// The port of the callback on the loopback addresses.
    pub port: u16,
}

impl SsoConfig {
    /// Reads the file's text, `{"client_id": "...", "port": 8642}`, or says what is wrong with it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self =
            serde_json::from_str(text).map_err(|error| untrusted(&error.to_string()))?;
        let id_letter =
            |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
        if config.client_id.is_empty()
            || config.client_id.len() > 128
            || !config.client_id.chars().all(id_letter)
        {
            return Err(
                "client_id is to be the application's client ID: letters, digits, - and _"
                    .to_string(),
            );
        }
        if config.port == 0 {
            return Err("port is to be a port from 1 to 65535".to_string());
        }
        Ok(config)
    }

    /// The callback the application is registered with, which the SSO checks exactly (recalled).
    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}{CALLBACK_PATH}", self.port)
    }
}

/// How [`CONFIG_FILE`] is written, in lines under the text of an error past `error: `.
fn config_how() -> String {
    let mut lines = vec![
        "Register an application on EVE's developer site,".to_string(),
        "https://developers.eveonline.com/, with the scopes".to_string(),
    ];
    lines.extend(SCOPES.iter().map(|scope| format!("  {scope}")));
    lines.extend([
        format!("and the callback http://localhost:PORT{CALLBACK_PATH} for a free port, then"),
        "write its client ID and that port to the file, such as:".to_string(),
        r#"{"client_id": "the application's client ID", "port": 8642}"#.to_string(),
    ]);
    lines.join("\n       ")
}

/// A verifier (RFC 7636), of 32 random bytes in base64url, 43 characters.
#[derive(Clone, PartialEq, Eq)]
pub struct Pkce {
    pub verifier: String,
}

impl Pkce {
    pub fn new() -> Self {
        Self {
            verifier: URL_SAFE_NO_PAD.encode(random_bytes::<32>()),
        }
    }

    pub fn challenge(&self) -> String {
        challenge_of(&self.verifier)
    }
}

impl Default for Pkce {
    fn default() -> Self {
        Self::new()
    }
}

/// The `S256` challenge of a verifier: its SHA-256, in base64url without padding.
pub fn challenge_of(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// A `state` of 16 random bytes, that the callback must carry back.
pub fn new_state() -> String {
    URL_SAFE_NO_PAD.encode(random_bytes::<16>())
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes
}

/// The address of the login page for this application, `state`, and challenge.
pub fn authorize_url(
    endpoints: &Endpoints,
    config: &SsoConfig,
    state: &str,
    pkce: &Pkce,
) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &config.redirect_uri())
        .append_pair("client_id", &config.client_id)
        .append_pair("scope", &SCOPES.join(" "))
        .append_pair("code_challenge", &pkce.challenge())
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state)
        .finish();
    format!("{}?{query}", endpoints.authorize)
}

/// What a request with the target `target`, such as `/callback?code=..&state=..`, is to the login
/// whose state is `state`. `None` where it is not the login's callback: another path, or no
/// `state` or another, which says nothing of what it carries. Otherwise the login's callback: its
/// code, or why it is refused, an `error` or no code.
pub fn read_callback(target: &str, state: &str) -> Option<Result<String, SsoError>> {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let field = |name: &str| {
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(given, _)| given == name)
            .map(|(_, value)| value)
    };
    if path != CALLBACK_PATH || !field("state").is_some_and(|given| same(&given, state)) {
        return None;
    }
    if let Some(error) = field("error") {
        let detail = field("error_description")
            .map(|text| format!(" ({})", untrusted(&text)))
            .unwrap_or_default();
        return Some(Err(SsoError::Callback(format!(
            "EVE's login answered with the error {}{detail}",
            untrusted(&error)
        ))));
    }
    Some(match field("code") {
        Some(code) if !code.is_empty() => Ok(code.into_owned()),
        _ => Err(SsoError::Callback("it carries no code".to_string())),
    })
}

/// Whether two texts are the same, in a time that does not depend on where they differ.
fn same(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0, |differs, (one, two)| differs | (one ^ two))
            == 0
}

/// Text from outside, made printable and cut to [`SHOWN_CHARS`].
fn untrusted(text: &str) -> String {
    cut(&printable(text), SHOWN_CHARS)
}

/// The character a token is for, as its claims name it. The name is printable, and cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    pub id: u64,
    pub name: String,
}

impl Character {
    /// The name made fit to show: printable, and at most [`NAME_CHARS`] characters.
    fn shown(mut self) -> Self {
        self.name = cut(&printable(&self.name), NAME_CHARS);
        self
    }
}

/// The character of an access token, from its claims (`sub` as `CHARACTER:EVE:<id>`, and
/// `name`, as recalled), with the name made printable. The signature is not checked: the token
/// comes straight from the token endpoint, over TLS, in answer to this program's request, and the
/// character is only shown (ADR 0032).
pub fn character_of(access_token: &str) -> Option<Character> {
    let claims = claims(access_token)?;
    let id = claims.sub?.strip_prefix("CHARACTER:EVE:")?.parse().ok()?;
    Some(
        Character {
            id,
            name: claims.name?,
        }
        .shown(),
    )
}

/// The scopes an access token was granted, from its `scp` claim: one scope as a string, or a
/// list of them, as recalled of EVE's tokens and not checked (ADR 0037). `None` where the token has
/// no such claim or it reads as neither. A scope that is not printable text, or one too long, is
/// left out, so that what is kept can be shown.
pub fn scopes_of(access_token: &str) -> Option<Vec<String>> {
    let scopes = match claims(access_token)?.scp? {
        Granted::One(scope) => vec![scope],
        Granted::Several(scopes) => scopes,
    };
    Some(fit_scopes(scopes))
}

/// The scopes that can be shown as they are, at most [`MOST_SCOPES`] of at most [`SCOPE_CHARS`]
/// printable ASCII characters each, sorted, each once: of a token's claim, and of a login read back
/// from a file that could have been edited.
fn fit_scopes(scopes: Vec<String>) -> Vec<String> {
    let fit = |scope: &String| {
        !scope.is_empty()
            && scope.len() <= SCOPE_CHARS
            && scope.chars().all(|c| c.is_ascii_graphic())
    };
    let mut scopes: Vec<String> = scopes.into_iter().filter(fit).take(MOST_SCOPES).collect();
    scopes.sort();
    scopes.dedup();
    scopes
}

/// The most scopes of a token that are kept, and the most characters of each: EVE's scopes are a
/// few dozen, each under 64 characters (recalled).
const MOST_SCOPES: usize = 100;
const SCOPE_CHARS: usize = 100;

#[derive(Deserialize)]
struct Claims {
    sub: Option<String>,
    name: Option<String>,
    exp: Option<i64>,
    /// Read leniently: a claim of another shape is no claim, not a token that does not read.
    #[serde(default, deserialize_with = "lenient")]
    scp: Option<Granted>,
}

/// The `scp` claim's two recalled shapes.
#[derive(Deserialize)]
#[serde(untagged)]
enum Granted {
    One(String),
    Several(Vec<String>),
}

/// `Some` where the value reads as a `T`, else `None`, never an error.
fn lenient<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

fn claims(token: &str) -> Option<Claims> {
    let payload = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// What is kept of a login: the refresh token, the character it is for where the access token
/// named one, and the scopes the access token was granted where it named them (ADR 0037).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub refresh_token: String,
    #[serde(default)]
    pub character: Option<Character>,
    /// The `scp` claim of the access token of the login, or of its latest refresh that handed out
    /// a new refresh token. `None` for a login kept before the program read the claim, before
    /// P19-2, or one whose token had no such claim. Left out of the file where `None`, and read
    /// as `None` where it is not a list of texts, so that a damaged value loses no login.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient"
    )]
    pub scopes: Option<Vec<String>>,
}

impl Saved {
    /// A login read back, which could have been edited: its name made fit to show, and its scopes
    /// those of them a token's claim keeps.
    pub fn shown(mut self) -> Self {
        self.character = self.character.map(Character::shown);
        self.scopes = self.scopes.map(fit_scopes);
        self
    }

    /// Whether the login holds `scope`, as its token's scopes say. A login whose scopes are not
    /// known is taken not to: every login kept before the scopes were read was asked for the
    /// three of P13-5 alone (inferred from the code of that time), and a token without the claim
    /// is not as recalled.
    pub fn holds_scope(&self, scope: &str) -> bool {
        self.scopes
            .as_ref()
            .is_some_and(|scopes| scopes.iter().any(|held| held == scope))
    }

    /// Why the login cannot be used for what needs `scope`, where it lacks it: the error says
    /// which character and that a new `--login` with it grants the scope.
    pub fn lacking(&self, scope: &'static str) -> Option<SsoError> {
        (!self.holds_scope(scope)).then(|| SsoError::LacksScope {
            name: name_of(self.character.as_ref()).to_string(),
            scope,
            unnamed: self.scopes.is_none(),
        })
    }
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saved")
            .field("refresh_token", &"(hidden)")
            .field("character", &self.character)
            .field("scopes", &self.scopes)
            .finish()
    }
}

impl Saved {
    /// Whether `self` is the login of `other`'s character, or the login `other` itself where
    /// neither names a character.
    pub(crate) fn same_as(&self, other: &Saved) -> bool {
        match (&self.character, &other.character) {
            (Some(one), Some(two)) => one.id == two.id,
            _ => self.refresh_token == other.refresh_token,
        }
    }
}

/// The characters logged in, in the order of their login (P13-5, ADR 0032). A character's number
/// is its position in this order, from 1, and changes when one before it is logged out.
///
/// Kept as `{"characters": [{"refresh_token": "...", "character": {"id": ..., "name": "..."}},
/// ...]}`. The single login of P13-1, `{"refresh_token": "...", "character": ...}`, reads as a list
/// of one, character 1, and is written in the list's form at the next write.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logins {
    #[serde(default)]
    pub characters: Vec<Saved>,
}

impl Logins {
    /// The logins in `text`, in either form. Its error is serde's, for the caller to say without
    /// any of the text.
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        // An object with `characters`, or an empty one, is the list; any other is P13-1's single
        // login, so that its faults are said as faults of a login. Each is read from the text, so
        // that a fault is said with its line and column.
        let value: serde_json::Value = serde_json::from_str(text)?;
        let listed = value
            .as_object()
            .is_some_and(|object| object.contains_key("characters") || object.is_empty());
        let logins = match listed {
            true => serde_json::from_str(text)?,
            false => Logins {
                characters: vec![serde_json::from_str(text)?],
            },
        };
        Ok(Logins {
            characters: logins.characters.into_iter().map(Saved::shown).collect(),
        })
    }

    pub fn text(&self) -> String {
        serde_json::to_string(self).expect("logins serialize")
    }

    /// Keeps `saved`. A new login (`before` is `None`) replaces the entry of its own character,
    /// which keeps its number, or else is added at the end. A login that was refreshed (`before`
    /// is the login as it was last saved) replaces the entry that still holds `before`'s refresh
    /// token, and only it: where there is none, the login was logged out or replaced by a new
    /// login of the character meanwhile, and nothing is kept. Returns the number of its entry.
    pub fn put(&mut self, saved: Saved, before: Option<&Saved>) -> Option<usize> {
        let own = self.characters.iter().position(|kept| match before {
            Some(before) => kept.refresh_token == before.refresh_token,
            None => kept.same_as(&saved),
        });
        match (own, before) {
            (Some(at), _) => {
                self.characters[at] = saved;
                Some(at + 1)
            }
            (None, None) => {
                self.characters.push(saved);
                Some(self.characters.len())
            }
            (None, Some(_)) => None,
        }
    }

    /// Takes out the login with the number `number`, from 1, where there is one.
    pub fn remove(&mut self, number: usize) -> Option<Saved> {
        let at = number
            .checked_sub(1)
            .filter(|at| *at < self.characters.len())?;
        Some(self.characters.remove(at))
    }
}

/// What the program shows for a character: its name, or that its token named none.
pub fn name_of(character: Option<&Character>) -> &str {
    character.map_or("(a character the login did not name)", |character| {
        &character.name
    })
}

/// Where the refresh tokens are kept: a file in the terminal, the browser's storage in the page.
pub trait RefreshStore {
    /// Keeps `saved` among the logins, as [`Logins::put`] does with `before`.
    fn save(&self, saved: &Saved, before: Option<&Saved>) -> Result<(), SsoError>;

    /// The same, waiting at most `wait` for another program's hold of the store, and no longer
    /// once `stop` is set. A store that never waits saves as [`Self::save`] does.
    fn save_within(
        &self,
        saved: &Saved,
        before: Option<&Saved>,
        wait: Duration,
        stop: &AtomicBool,
    ) -> Result<(), SsoError> {
        let _ = (wait, stop);
        self.save(saved, before)
    }
}

/// A stop that is never set.
static NEVER: AtomicBool = AtomicBool::new(false);

/// Why a login, or a token for one, could not be had.
#[derive(Debug, thiserror::Error)]
pub enum SsoError {
    #[error(
        "no EVE application is set up for the login: {} does not exist.\n       {}",
        path.display(),
        config_how()
    )]
    NoConfig { path: PathBuf },
    #[error("{} cannot be used: {problem}.\n       {}", path.display(), config_how())]
    BadConfig { path: PathBuf, problem: String },
    #[error("not logged in to EVE. Log in with --login")]
    NotLoggedIn,
    /// The login of a character does not hold a scope that a request needs, as its token's
    /// scopes say; `unnamed` where the login kept none, as one from before they were read.
    #[error(
        "the login of {name} does not hold the scope {scope}{}: {GRANTS_SCOPE}",
        match unnamed {
            true => " (its login names no scopes, as one from before it was asked for)",
            false => "",
        }
    )]
    LacksScope {
        name: String,
        scope: &'static str,
        unnamed: bool,
    },
    #[error(
        "--logout takes the number of the character to log out, such as --logout 1. --list gives \
         the numbers, and --logout all logs out every character"
    )]
    NoNumber,
    #[error("there is no character {0} to log out. --list gives the numbers. Nothing was changed")]
    NotListed(String),
    #[error(
        "the saved login in {} cannot be read ({problem}). Log in again with --login, which \
         replaces it, or delete it with --logout all",
        path.display()
    )]
    BadTokenFile { path: PathBuf, problem: String },
    #[error(
        "{} cannot be read ({problem}), so no character in it can be logged out alone. \
         --logout all deletes it, and with it every character's login. Nothing was changed",
        path.display()
    )]
    DamagedLogout { path: PathBuf, problem: String },
    #[error(
        "another program held the lock {} for {waited} s, as an eve_trader changing the logins \
         would, so the logins were not changed",
        path.display()
    )]
    Locked { path: PathBuf, waited: f64 },
    #[error(
        "{done}. A temporary file that a stopped write of the login file left could not be \
         deleted, and may hold a login: {}: {error}",
        path.display()
    )]
    NotSwept {
        done: String,
        path: PathBuf,
        error: std::io::Error,
    },
    /// EVE's login refused the grant or the token. `retry` is whether one more try may help: the
    /// answer was no 429 and had no `Retry-After`, and it is not one remembered.
    #[error("EVE's login refused {what}: {detail}. Log in again with --login")]
    Refused {
        what: &'static str,
        detail: String,
        retry: bool,
    },
    /// EVE's login refused the request itself, `invalid_request` or `invalid_scope`: a fault that
    /// lasts, which trying again does not mend. `code` is the one of those two it gave.
    #[error(
        "EVE's login refused the request for {what} ({code}): {detail}{}",
        match *code {
            "invalid_scope" => ". --login with the character logs it in with the needed permissions",
            _ => "",
        }
    )]
    RequestRefused {
        what: &'static str,
        code: &'static str,
        detail: String,
    },
    /// EVE's login does not take the application: its client ID, in [`CONFIG_FILE`].
    #[error(
        "EVE's login refused the application of {CONFIG_FILE} for {what}: {detail}. Check the \
         client ID in {CONFIG_FILE} against the application on EVE's developer site"
    )]
    BadClient { what: &'static str, detail: String },
    /// A client error of the token endpoint that refuses neither the login nor the application,
    /// such as a rate limit: the same request may work later. `retry_at` is when `Retry-After`
    /// said to try again, in Unix seconds of this machine's clock.
    #[error("EVE's login did not answer {what} now: {detail}. Try again {}", again(*retry_at))]
    NotNow {
        what: &'static str,
        status: u16,
        retry_at: Option<i64>,
        detail: String,
    },
    #[error("EVE's login could not be reached for {what}: {detail}")]
    Unreachable { what: &'static str, detail: String },
    #[error("EVE's login answered {what} with something unexpected: {detail}")]
    Unexpected { what: &'static str, detail: String },
    #[error("the login's callback was refused: {0}. Nothing was saved")]
    Callback(String),
    #[error("the login's callback did not come in {} minutes. Nothing was saved", .0.as_secs() / 60)]
    NoCallback(Duration),
    #[error(
        "{0} requests came to the callback's port and none was the login's callback. Nothing was \
         saved"
    )]
    TooManyRequests(usize),
    #[error(
        "cannot listen for the callback on {address}: {error}. The port is set in {CONFIG_FILE}"
    )]
    Listen {
        address: String,
        error: std::io::Error,
    },
    #[error("{what} {}: {error}", path.display())]
    Io {
        what: &'static str,
        path: PathBuf,
        error: std::io::Error,
    },
}

/// When to try again, for [`SsoError::NotNow`]'s text: after a time in UTC, or later.
fn again(retry_at: Option<i64>) -> String {
    retry_at
        .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
        .map_or_else(
            || "later".to_string(),
            |at| format!("after {}", at.format("%Y-%m-%d %H:%M:%S UTC")),
        )
}

impl SsoError {
    /// Whether only a new login helps: there is none, it cannot be read, or EVE refused it.
    pub fn needs_login(&self) -> bool {
        matches!(
            self,
            Self::NotLoggedIn
                | Self::BadTokenFile { .. }
                | Self::Refused { .. }
                | Self::LacksScope { .. }
        )
    }
}

/// The client the token requests are sent with: ESI's User-Agent, and natively no redirect
/// followed and HTTPS only, so a code, verifier, or refresh token goes to the token endpoint
/// alone. In the browser, fetch follows a 307 or 308 with the body (P13-3, ADR 0032).
pub fn http_client() -> reqwest::Client {
    client(true)
}

/// [`http_client`], or one that also sends over `http://`, for the local stand-in in tests.
pub(crate) fn client(https_only: bool) -> reqwest::Client {
    let builder = reqwest::Client::builder();
    #[cfg(not(target_arch = "wasm32"))]
    let builder = builder
        .user_agent(crate::esi::USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .https_only(https_only);
    #[cfg(target_arch = "wasm32")]
    let _ = https_only;
    builder.build().expect("failed to build the HTTP client")
}

/// What the token endpoint gave.
pub struct Tokens {
    pub access_token: String,
    /// Unix seconds.
    pub expires_at: i64,
    pub refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct TokenReply {
    access_token: String,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
}

/// Exchanges the code of a callback for tokens, with the verifier of its login.
pub async fn exchange_code(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    config: &SsoConfig,
    code: &str,
    verifier: &str,
    now: i64,
) -> Result<Tokens, SsoError> {
    let redirect = config.redirect_uri();
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", config.client_id.as_str()),
        ("code_verifier", verifier),
        ("redirect_uri", redirect.as_str()),
    ];
    token_request(http, endpoints, &form, "the login's code", now).await
}

/// Asks for a new access token with a refresh token.
pub(crate) async fn refresh(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    config: &SsoConfig,
    refresh_token: &str,
    now: i64,
) -> Result<Tokens, SsoError> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", config.client_id.as_str()),
    ];
    token_request(http, endpoints, &form, "the saved login", now).await
}

async fn token_request(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    form: &[(&str, &str)],
    what: &'static str,
    now: i64,
) -> Result<Tokens, SsoError> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    let unreachable = |error: reqwest::Error| SsoError::Unreachable {
        what,
        detail: cut(&printable(&with_sources(&error)), CAUSE_CHARS),
    };
    let unexpected = |detail: String| SsoError::Unexpected { what, detail };
    let sent = crate::rt::time::Instant::now();
    let response = http
        .post(&endpoints.token)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .timeout(TOKEN_TIMEOUT)
        .send()
        .await
        .map_err(unreachable)?;
    // The time the answer came, which the expiry and `Retry-After` count from.
    let now = later(now, sent);
    let status = response.status();
    let retry_at = retry_at(response.headers(), now);
    let body = read_capped(response)
        .await
        .map_err(unreachable)?
        .ok_or_else(|| unexpected(format!("an answer of over {} KiB", REPLY_BYTES / 1024)))?;
    if status.is_client_error() {
        // Only OAuth's codes for a grant or a token that is not valid ask for a new login, those
        // for a client that is not valid name the settings, and those for a request that is not
        // valid are a fault that lasts; any other client error, such as a rate limit, a timeout,
        // or a server in front of the SSO refusing with a page of its own, may pass (chosen by
        // the user on 2026-12-10, P13-6).
        let (code, detail) = oauth_error(status.as_u16(), &body);
        return Err(match code.as_deref() {
            Some("invalid_grant" | "invalid_token") => SsoError::Refused {
                what,
                detail,
                retry: status != reqwest::StatusCode::TOO_MANY_REQUESTS && retry_at.is_none(),
            },
            Some("invalid_client" | "unauthorized_client") => SsoError::BadClient { what, detail },
            Some("invalid_request") => SsoError::RequestRefused {
                what,
                code: "invalid_request",
                detail,
            },
            Some("invalid_scope") => SsoError::RequestRefused {
                what,
                code: "invalid_scope",
                detail,
            },
            _ => SsoError::NotNow {
                what,
                status: status.as_u16(),
                retry_at,
                detail,
            },
        });
    }
    if !status.is_success() {
        return Err(unexpected(format!("HTTP {}", status.as_u16())));
    }
    let reply: TokenReply =
        serde_json::from_slice(&body).map_err(|error| unexpected(untrusted(&error.to_string())))?;
    let lifetime = match reply.expires_in {
        Some(seconds) => seconds,
        None => claims(&reply.access_token)
            .and_then(|claims| claims.exp)
            .ok_or_else(|| unexpected("no expiry for the access token".to_string()))?
            .saturating_sub(now),
    };
    let (shortest, longest) = LIFETIME_SECONDS;
    Ok(Tokens {
        access_token: reply.access_token,
        expires_at: now.saturating_add(lifetime.clamp(shortest, longest)),
        refresh_token: reply.refresh_token.filter(|token| !token.is_empty()),
    })
}

/// The body of `response`, or `None` where it is over [`REPLY_BYTES`].
async fn read_capped(response: reqwest::Response) -> reqwest::Result<Option<Vec<u8>>> {
    if response
        .content_length()
        .is_some_and(|length| length > REPLY_BYTES as u64)
    {
        return Ok(None);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let body = {
        let (mut response, mut body) = (response, Vec::new());
        while let Some(chunk) = response.chunk().await? {
            body.extend_from_slice(&chunk);
            if body.len() > REPLY_BYTES {
                return Ok(None);
            }
        }
        body
    };
    // The browser's response is read whole.
    #[cfg(target_arch = "wasm32")]
    let body = response.bytes().await?.to_vec();
    Ok((body.len() <= REPLY_BYTES).then_some(body))
}

/// `now`, the Unix time at `since`, moved on by the whole seconds gone since.
fn later(now: i64, since: crate::rt::time::Instant) -> i64 {
    now.saturating_add(i64::try_from(since.elapsed().as_secs()).unwrap_or(i64::MAX))
}

/// The longest wait of `Retry-After` that is believed; a longer one is taken as none.
const RETRY_AFTER_SECONDS: i64 = 24 * 60 * 60;

/// When `Retry-After` says to try again, in Unix seconds of this machine's clock, whose time is
/// `now`: a number of seconds from now, or an HTTP date taken against the answer's `Date`, so that
/// a clock that is off does not move it, as ESI's `Expires` is taken. A wait over a day, as a date
/// against a `Date` far from it, or one that cannot be read, is no `Retry-After`.
fn retry_at(headers: &reqwest::header::HeaderMap, now: i64) -> Option<i64> {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let date = |text: &str| {
        chrono::DateTime::parse_from_rfc2822(text.trim())
            .ok()
            .map(|time| time.timestamp())
    };
    let given = text(reqwest::header::RETRY_AFTER)?.trim();
    let wait = match given.parse::<u64>() {
        Ok(seconds) => i64::try_from(seconds).ok()?,
        Err(_) => {
            let at = date(given)?;
            let then = text(reqwest::header::DATE).and_then(date).unwrap_or(now);
            at.checked_sub(then)?.max(0)
        }
    };
    (wait <= RETRY_AFTER_SECONDS).then(|| now.saturating_add(wait))
}

/// OAuth's `error` where the body has one, and the text of the answer: the status, and the
/// `error` and `error_description`, made printable and cut.
fn oauth_error(status: u16, body: &[u8]) -> (Option<String>, String) {
    #[derive(Default, Deserialize)]
    struct OauthError {
        error: Option<String>,
        error_description: Option<String>,
    }
    let parsed: OauthError = serde_json::from_slice(body).unwrap_or_default();
    let mut text = format!("HTTP {status}");
    if let Some(error) = &parsed.error {
        text += &format!(", {}", untrusted(error));
        if let Some(description) = parsed.error_description {
            text += &format!(" ({})", untrusted(&description));
        }
    }
    (parsed.error, text)
}

/// A login in use: it hands out a current access token, refreshing it when it has expired, and
/// keeps the access token in memory only.
pub struct Session<S> {
    /// The character as the login named it when the session was made, for the screen.
    named: Option<Character>,
    config: SsoConfig,
    endpoints: Endpoints,
    http: reqwest::Client,
    kept: Arc<Kept<S>>,
    /// How long a refused refresh waits before it is sent once more.
    pause: Duration,
    /// What counts its refreshes and saves what is unsaved as the program quits.
    #[cfg(not(target_arch = "wasm32"))]
    tracker: Arc<native::Tracker>,
}

/// What a session keeps of its login, shared with its refreshes.
struct Kept<S> {
    store: S,
    held: Arc<tokio::sync::Mutex<Held>>,
    /// The login as the store last took it: set when a new refresh token is saved, not before,
    /// so that it is what the file holds for this session even after a save failed. Readable
    /// without waiting for a refresh in flight.
    filed: std::sync::Mutex<Saved>,
}

struct Held {
    /// The login as the session uses it, which a refresh may change.
    saved: Saved,
    /// The access token and when it expires, in Unix seconds.
    access: Option<(String, i64)>,
    /// The refusal of the refresh token held, once it is final: later requests get it without
    /// asking EVE, until the token changes.
    refused: Option<Refusal>,
}

/// A final refusal of a refresh token.
struct Refusal {
    refresh_token: String,
    what: &'static str,
    detail: String,
}

impl<S: RefreshStore> Kept<S> {
    fn filed(&self) -> std::sync::MutexGuard<'_, Saved> {
        self.filed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Saves `saved`, the login the session uses, where it is not the one last saved, in its
    /// place; a save that failed before is so tried again. It waits for another program's hold
    /// of the store as the store does, or as `within` says. The caller holds the session's login.
    fn save_held(
        &self,
        saved: &Saved,
        within: Option<(Duration, &AtomicBool)>,
    ) -> Result<(), SsoError> {
        let before = self.filed().clone();
        if saved.refresh_token == before.refresh_token {
            return Ok(());
        }
        match within {
            Some((wait, stop)) => self.store.save_within(saved, Some(&before), wait, stop)?,
            None => self.store.save(saved, Some(&before))?,
        }
        *self.filed() = saved.clone();
        Ok(())
    }
}

/// [`Kept::save_held`] natively on a thread for blocking work, so that a wait for the lock file
/// holds up no task; `wait` as `within` there, with a stop never set.
async fn save_off<S: RefreshStore + Send + Sync + 'static>(
    kept: Arc<Kept<S>>,
    saved: Saved,
    wait: Option<Duration>,
) -> Result<(), SsoError> {
    let save = move || kept.save_held(&saved, wait.map(|wait| (wait, &NEVER)));
    #[cfg(not(target_arch = "wasm32"))]
    return tokio::task::spawn_blocking(save).await.unwrap_or_else(|_| {
        Err(SsoError::Unexpected {
            what: "the saved login",
            detail: "its save stopped".to_string(),
        })
    });
    #[cfg(target_arch = "wasm32")]
    save()
}

/// What the program saves as it quits: a new refresh token that could not be saved before.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) trait Unsaved: Send + Sync {
    /// Saves it where there is one and no refresh holds the login; else nothing. It waits at
    /// most `wait` for another program's lock, and no longer once `stop` is set.
    fn save_unsaved(&self, wait: Duration, stop: &AtomicBool) -> Result<(), SsoError>;
}

#[cfg(not(target_arch = "wasm32"))]
impl<S: RefreshStore + Send + Sync> Unsaved for Kept<S> {
    fn save_unsaved(&self, wait: Duration, stop: &AtomicBool) -> Result<(), SsoError> {
        match self.held.try_lock() {
            Ok(held) => self.save_held(&held.saved, Some((wait, stop))),
            Err(_) => Ok(()),
        }
    }
}

impl<S: RefreshStore + Send + Sync + 'static> Session<S> {
    /// A session on the login `saved`, which `store` holds, that asks for tokens with `http`.
    pub fn new(
        config: SsoConfig,
        endpoints: Endpoints,
        store: S,
        saved: Saved,
        http: reqwest::Client,
    ) -> Self {
        let session = Self {
            named: saved.character.clone(),
            config,
            endpoints,
            http,
            kept: Arc::new(Kept {
                store,
                filed: std::sync::Mutex::new(saved.clone()),
                held: Arc::new(tokio::sync::Mutex::new(Held {
                    saved,
                    access: None,
                    refused: None,
                })),
            }),
            pause: REFUSAL_PAUSE,
            #[cfg(not(target_arch = "wasm32"))]
            tracker: native::Tracker::process(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        session.tracker.track(&session.kept);
        session
    }

    /// The same session, counted and saved at the end by `tracker` instead of the process's.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn tracked_by(mut self, tracker: Arc<native::Tracker>) -> Self {
        tracker.track(&self.kept);
        self.tracker = tracker;
        self
    }

    /// The same session, waiting `pause` before a refused refresh is sent once more.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn pausing(mut self, pause: Duration) -> Self {
        self.pause = pause;
        self
    }

    /// The character the login is for, where its token named one.
    pub async fn character(&self) -> Option<Character> {
        self.kept.held.lock().await.saved.character.clone()
    }

    /// The character the login named when the session was made.
    pub fn named(&self) -> Option<&Character> {
        self.named.as_ref()
    }

    /// Why the login cannot be used for what needs `scope`, where it lacks it, as
    /// [`Saved::lacking`] says of the login as the session holds it: after a refresh, with the
    /// scopes of the latest access token where it named them.
    pub async fn lacking(&self, scope: &'static str) -> Option<SsoError> {
        self.kept.held.lock().await.saved.lacking(scope)
    }

    /// Whether `saved`, as the file holds it, is this session's login as last saved: its
    /// character's, with the same refresh token, so that a login of the character made since, as
    /// after a logout, is not taken for it. A session whose last new refresh token could not be
    /// saved still holds the login the file has, and uses the new token.
    pub fn holds(&self, saved: &Saved) -> bool {
        let filed = self.kept.filed();
        filed.same_as(saved) && filed.refresh_token == saved.refresh_token
    }

    /// A current access token for an authorized request, as `Bearer` takes it. It is refreshed
    /// when there is none yet or it expires within a minute; a refusal of the refresh is an error
    /// whose [`SsoError::needs_login`] is true.
    pub async fn access_token(&self) -> Result<String, SsoError> {
        self.access_token_at(crate::esi::unix_now()).await
    }

    /// The same at the Unix time `now`. A new refresh token that could not be saved before is
    /// saved now, without waiting for another program's lock and without failing the request
    /// where it still cannot be. A refresh, and the save of a new refresh token, run to their end
    /// natively even where the caller is stopped, as by closing the character dialog, so that a
    /// refresh token the SSO handed out is not lost; once the program quits, none is started. A
    /// refresh that EVE refuses is sent once more after a pause, unless the program quits meanwhile;
    /// once refused for good, the refresh token is not sent again, and the refusal is the answer.
    pub(crate) async fn access_token_at(&self, now: i64) -> Result<String, SsoError> {
        let asked = crate::rt::time::Instant::now();
        let held = self.kept.held.clone().lock_owned().await;
        // The time after the wait for a refresh of another caller.
        let now = later(now, asked);
        if let Some((token, expires_at)) = &held.access
            && now + MARGIN_SECONDS < *expires_at
        {
            // Said where it failed first; it is not the request's fault.
            let saving = save_off(self.kept.clone(), held.saved.clone(), Some(Duration::ZERO));
            let _ = saving.await;
            return Ok(token.clone());
        }
        if let Some(refusal) = &held.refused
            && refusal.refresh_token == held.saved.refresh_token
        {
            return Err(SsoError::Refused {
                what: refusal.what,
                detail: refusal.detail.clone(),
                retry: false,
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let quitting = {
            let tracker = self.tracker.clone();
            move || tracker.quitting()
        };
        #[cfg(target_arch = "wasm32")]
        let quitting = || false;
        let refreshing = refresh_held(
            held,
            Asking {
                http: self.http.clone(),
                endpoints: self.endpoints.clone(),
                config: self.config.clone(),
                pause: self.pause,
            },
            self.kept.clone(),
            now,
            quitting,
        );
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(refreshing) = self.tracker.refreshing(refreshing) else {
                return Err(SsoError::Unexpected {
                    what: "the saved login",
                    detail: "the program is quitting, so it was not refreshed".to_string(),
                });
            };
            tokio::spawn(refreshing).await.unwrap_or_else(|_| {
                Err(SsoError::Unexpected {
                    what: "the saved login",
                    detail: "its refresh stopped".to_string(),
                })
            })
        }
        #[cfg(target_arch = "wasm32")]
        refreshing.await
    }
}

/// `error`, the answer to a second try after the refusal `first`, with that refusal in its text
/// where it has one, so that the log keeps both answers. A second refusal is said alone.
fn after_refusal(error: SsoError, first: &str) -> SsoError {
    // Cut short, so that the cut of the log keeps the second answer.
    let first = cut(first, 60);
    let both = |detail: String| format!("after a refusal ({first}), {detail}");
    match error {
        SsoError::BadClient { what, detail } => SsoError::BadClient {
            what,
            detail: both(detail),
        },
        SsoError::RequestRefused { what, code, detail } => SsoError::RequestRefused {
            what,
            code,
            detail: both(detail),
        },
        SsoError::NotNow {
            what,
            status,
            retry_at,
            detail,
        } => SsoError::NotNow {
            what,
            status,
            retry_at,
            detail: both(detail),
        },
        SsoError::Unreachable { what, detail } => SsoError::Unreachable {
            what,
            detail: both(detail),
        },
        SsoError::Unexpected { what, detail } => SsoError::Unexpected {
            what,
            detail: both(detail),
        },
        error => error,
    }
}

/// What a refresh is asked with, and how long a refused one waits to be sent once more.
struct Asking {
    http: reqwest::Client,
    endpoints: Endpoints,
    config: SsoConfig,
    pause: Duration,
}

/// Waits `pause`, ending early once `stop` says so; whether it waited it all with `stop` unset.
async fn paused(pause: Duration, stop: &impl Fn() -> bool) -> bool {
    const STEP: Duration = Duration::from_millis(50);
    let mut left = pause;
    while !left.is_zero() && !stop() {
        let step = left.min(STEP);
        crate::rt::time::sleep(step).await;
        left -= step;
    }
    !stop()
}

/// Refreshes the access token of `held`, keeps a new refresh token in it, and saves it in place
/// of the login as last saved. A refusal is sent once more after the pause, which ends, and sends
/// nothing more, once `quitting` says the program quits; only a refresh is so sent again, never a
/// login's code.
async fn refresh_held<S: RefreshStore + Send + Sync + 'static>(
    mut held: tokio::sync::OwnedMutexGuard<Held>,
    asking: Asking,
    kept: Arc<Kept<S>>,
    now: i64,
    quitting: impl Fn() -> bool,
) -> Result<String, SsoError> {
    let Asking {
        http,
        endpoints,
        config,
        pause,
    } = asking;
    let token = held.saved.refresh_token.clone();
    let started = crate::rt::time::Instant::now();
    let answer = match refresh(&http, &endpoints, &config, &token, now).await {
        // A refusal of a token that works a moment later was seen once, on 2026-12-10, though
        // what EVE answered then is not known (P13-6): one more try before a new login is asked,
        // unless EVE said when to try again. No second request starts once the program quits.
        Err(SsoError::Refused {
            what,
            detail,
            retry: true,
        }) => {
            if !paused(pause, &quitting).await {
                return Err(SsoError::Refused {
                    what,
                    detail,
                    retry: false,
                });
            }
            let again = refresh(&http, &endpoints, &config, &token, later(now, started)).await;
            again.map_err(|error| after_refusal(error, &detail))
        }
        answer => answer,
    };
    if let Err(SsoError::Refused { what, detail, .. }) = &answer {
        held.refused = Some(Refusal {
            refresh_token: token,
            what,
            detail: detail.clone(),
        });
    }
    let tokens = answer?;
    held.access = Some((tokens.access_token.clone(), tokens.expires_at));
    // The scopes of the latest access token, where it names them, for what the session lacks; a
    // file is written with them only along with a new refresh token, below.
    let scopes = scopes_of(&tokens.access_token).or_else(|| held.saved.scopes.clone());
    held.saved.scopes = scopes.clone();
    // The SSO may hand out a new refresh token with each refresh (recalled). The session
    // keeps it even where it cannot be saved, says so, and tries again at its next use and as
    // the program quits; a failure of that try is not said again.
    let rotated = tokens
        .refresh_token
        .filter(|rotated| *rotated != held.saved.refresh_token);
    let new = rotated.is_some();
    if let Some(rotated) = rotated {
        let character = character_of(&tokens.access_token).or_else(|| held.saved.character.clone());
        held.saved = Saved {
            refresh_token: rotated,
            character,
            scopes,
        };
    }
    let saved = save_off(kept, held.saved.clone(), None).await;
    if new {
        saved?;
    }
    Ok(tokens.access_token)
}
