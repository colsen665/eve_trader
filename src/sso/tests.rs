//! Against a local stand-in for EVE's SSO; nothing goes to the real one.

use super::*;
use crate::Paths;
use crate::esi::cache::scratch_dir;
use crate::esi::test_server::{Reply, Request, Server};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// An access token as the SSO is recalled to give one: a JWT whose claims name the character.
fn jwt(name: &str, exp: i64) -> String {
    jwt_of(2_112_000_001, name, exp)
}

/// The same for the character `id`.
fn jwt_of(id: u64, name: &str, exp: i64) -> String {
    let claims = serde_json::json!({
        "sub": format!("CHARACTER:EVE:{id}"),
        "name": name,
        "exp": exp,
        "scp": SCOPES,
    });
    format!(
        "{}.{}.signature",
        URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    )
}

fn field(request: &Request, name: &str) -> Option<String> {
    url::form_urlencoded::parse(request.body.as_bytes())
        .find(|(given, _)| given == name)
        .map(|(_, value)| value.into_owned())
}

fn tokens(access: &str, refresh: &str) -> Reply {
    Reply::new(
        200,
        serde_json::json!({
            "access_token": access,
            "expires_in": 1199,
            "token_type": "Bearer",
            "refresh_token": refresh,
        })
        .to_string(),
    )
    .header("content-type", "application/json")
}

fn config(port: u16) -> SsoConfig {
    SsoConfig {
        client_id: "0123456789abcdef".to_string(),
        port,
    }
}

fn endpoints(server: &Server) -> Endpoints {
    Endpoints {
        authorize: "https://sso.invalid/v2/oauth/authorize/".to_string(),
        token: format!("{}/v2/oauth/token", server.base),
    }
}

/// The client of the tests, which sends over `http://` to the stand-in.
fn plain() -> reqwest::Client {
    client(false)
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn the_verifier_and_challenge_are_those_of_rfc_7636() {
    // RFC 7636, Appendix B.
    let octets = [
        116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186, 22, 212, 37,
        77, 105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121,
    ];
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    assert_eq!(URL_SAFE_NO_PAD.encode(octets), verifier);
    assert_eq!(
        challenge_of(verifier),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let (one, two) = (Pkce::new(), Pkce::new());
    assert_ne!(one.verifier, two.verifier);
    assert_eq!(one.verifier.len(), 43);
    assert!(
        one.verifier
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
    );
    assert_eq!(one.challenge(), challenge_of(&one.verifier));
    assert_ne!(new_state(), new_state());
}

#[test]
fn the_authorize_url_carries_the_client_the_scope_the_callback_and_the_challenge() {
    let pkce = Pkce::new();
    let url = authorize_url(&Endpoints::eve(), &config(8642), "the-state", &pkce);
    assert!(
        url.starts_with("https://login.eveonline.com/v2/oauth/authorize/?"),
        "{url}"
    );
    let parsed = url::Url::parse(&url).unwrap();
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    let challenge = pkce.challenge();
    let expected = [
        ("response_type", "code"),
        ("redirect_uri", "http://localhost:8642/callback"),
        ("client_id", "0123456789abcdef"),
        (
            "scope",
            "esi-ui.write_waypoint.v1 esi-location.read_location.v1 esi-location.read_online.v1 \
             esi-assets.read_assets.v1",
        ),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", "the-state"),
    ];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    assert_eq!(pairs, expected);
}

#[test]
fn only_a_request_with_the_state_is_the_callback_and_says_nothing_before() {
    assert_eq!(
        read_callback("/callback?code=abc&state=s1", "s1").map(Result::unwrap),
        Some("abc".to_string())
    );
    for other in [
        "/callback?code=abc&state=s2",
        "/callback?code=abc&state=s",
        "/callback?code=abc",
        "/callback?error=access_denied",
        "/other?code=abc&state=s1",
        "/callback",
    ] {
        assert!(read_callback(other, "s1").is_none(), "{other}");
    }
    let refused = |target: &str| match read_callback(target, "s1") {
        Some(Err(SsoError::Callback(text))) => text,
        other => panic!("{target}: {other:?}"),
    };
    let error = refused("/callback?error=access_denied&error_description=No%1b%5b2J&state=s1");
    assert!(error.contains("access_denied"), "{error}");
    assert!(!error.contains('\u{1b}'), "{error}");
    assert!(refused("/callback?state=s1").contains("no code"));
    assert!(refused("/callback?code=&state=s1").contains("no code"));
    assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
}

#[test]
fn the_settings_file_is_read_or_said_to_be_wrong() {
    assert_eq!(
        SsoConfig::parse(r#"{"client_id": "0123456789abcdef", "port": 8642}"#),
        Ok(config(8642))
    );
    for text in [
        r#"{"client_id": "0123456789abcdef"}"#,
        r#"{"client_id": "0123456789abcdef", "port": 0}"#,
        r#"{"client_id": "0123456789abcdef", "port": 70000}"#,
        r#"{"client_id": "has space", "port": 8642}"#,
        r#"{"client_id": "", "port": 8642}"#,
        "not json",
    ] {
        assert!(SsoConfig::parse(text).is_err(), "{text}");
    }
}

#[test]
fn the_character_comes_from_the_token_with_its_name_made_printable_and_cut() {
    let character = character_of(&jwt("Evil\u{1b}[2J\u{202e}Name", 0)).unwrap();
    assert_eq!(character.id, 2_112_000_001);
    assert!(
        !character.name.chars().any(char::is_control),
        "{character:?}"
    );
    assert!(!character.name.contains('\u{202e}'));
    assert!(character.name.starts_with("Evil") && character.name.ends_with("Name"));
    let long = character_of(&jwt(&"x".repeat(1000), 0)).unwrap();
    assert_eq!(long.name, format!("{}...", "x".repeat(NAME_CHARS)));
    assert_eq!(character_of("not.a-token"), None);
}

fn paths(dir: &Path) -> Paths {
    Paths {
        cache: dir.join("cache"),
        data: dir.join("data"),
        config: dir.join("config"),
    }
}

#[tokio::test]
async fn without_the_settings_file_login_says_where_and_how_and_writes_nothing() {
    let dir = scratch_dir("sso_no_config");
    let paths = paths(&dir);
    let error = login(&paths).await.unwrap_err();
    let text = error.to_string();
    let path = paths.config.join("sso.json");
    assert!(text.contains(&path.display().to_string()), "{text}");
    for part in [
        "client_id",
        "port",
        "esi-ui.write_waypoint.v1",
        "esi-assets.read_assets.v1",
        "http://localhost:PORT/callback",
        "developers.eveonline.com",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!paths.data.exists());
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(&path, r#"{"client_id": "x y", "port": 8642}"#).unwrap();
    let text = login(&paths).await.unwrap_err().to_string();
    assert!(
        text.contains("cannot be used") && text.contains("client_id"),
        "{text}"
    );
    assert!(!paths.data.exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// Whether the host can listen on ::1.
async fn has_ipv6() -> bool {
    TcpListener::bind("[::1]:0").await.is_ok()
}

#[tokio::test]
async fn the_listener_takes_both_loopback_addresses_and_refuses_a_taken_one() {
    let listener = Listener::bind(0).await.unwrap();
    let port = listener.port();
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_ok());
    if has_ipv6().await {
        assert_eq!(listener.addresses(), "127.0.0.1 and [::1]");
        assert!(TcpStream::connect(("::1", port)).await.is_ok());
        let taken = TcpListener::bind("[::1]:0").await.unwrap();
        let port = taken.local_addr().unwrap().port();
        match Listener::bind(port).await {
            Err(SsoError::Listen { address, .. }) => assert_eq!(address, format!("[::1]:{port}")),
            Err(other) => panic!("{other:?}"),
            Ok(_) => panic!("[::1]:{port} is taken"),
        }
    }
}

/// A request for `target` with the host `host`.
fn get(target: &str, host: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nhost: {host}\r\nuser-agent: test\r\n\r\n")
}

/// The answer to `request` sent to `address`.
async fn send(address: (&str, u16), request: &str) -> String {
    let mut socket = TcpStream::connect(address).await.unwrap();
    socket.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    socket.read_to_string(&mut answer).await.unwrap();
    answer
}

/// What a login against the stand-in gave: its result, the answers to the requests, the
/// authorize URL, the port it listened on, and how many requests it refused.
struct Run {
    result: Result<Saved, SsoError>,
    answers: Vec<String>,
    url: url::Url,
    port: u16,
    refused: usize,
}

/// A login against `server`, sent the requests that `requests` makes of the authorize URL and the
/// port, one after another, after a connection that sends nothing where `idle` is set.
async fn run_login(
    server: &Server,
    store: &TokenFile,
    idle: bool,
    requests: impl FnOnce(&url::Url, u16) -> Vec<(&'static str, String)> + Send + 'static,
) -> Run {
    let listener = Listener::bind(0).await.unwrap();
    let port = listener.port();
    let (sender, receiver) = tokio::sync::oneshot::channel::<String>();
    let browser = tokio::spawn(async move {
        let url = url::Url::parse(&receiver.await.unwrap()).unwrap();
        let silent = match idle {
            true => Some(TcpStream::connect(("127.0.0.1", port)).await.unwrap()),
            false => None,
        };
        let mut answers = Vec::new();
        for (address, request) in requests(&url, port) {
            answers.push(send((address, port), &request).await);
        }
        drop(silent);
        (url, answers)
    });
    let mut sender = Some(sender);
    let mut refused = 0;
    let result = login_with(
        &config(port),
        &endpoints(server),
        listener,
        store,
        &plain(),
        |event| match event {
            Event::Address(url) => sender.take().unwrap().send(url.to_string()).unwrap(),
            Event::Refused => refused += 1,
        },
        Duration::from_secs(20),
    )
    .await;
    let (url, answers) = browser.await.unwrap();
    Run {
        result,
        answers,
        url,
        port,
        refused,
    }
}

fn query_of(url: &url::Url, name: &str) -> String {
    url.query_pairs()
        .find(|(given, _)| given == name)
        .map(|(_, value)| value.into_owned())
        .unwrap()
}

/// The callback with the state of `url` and the code `code`.
fn callback_of(url: &url::Url, code: &str) -> String {
    format!("/callback?code={code}&state={}", query_of(url, "state"))
}

async fn listening(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).await.is_ok()
}

#[tokio::test]
async fn without_a_callback_in_time_the_listener_ends_and_nothing_is_written() {
    let server = Server::start(|_| tokens("a", "r")).await;
    let dir = scratch_dir("sso_no_callback");
    let listener = Listener::bind(0).await.unwrap();
    let port = listener.port();
    let result = login_with(
        &config(port),
        &endpoints(&server),
        listener,
        &TokenFile::in_dir(&dir),
        &plain(),
        |_| {},
        Duration::from_millis(50),
    )
    .await;
    assert!(matches!(result, Err(SsoError::NoCallback(_))), "{result:?}");
    assert!(!listening(port).await);
    assert!(server.requests().is_empty());
    assert!(!dir.exists());
}

fn exchanging() -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    |request| {
        if request.method == "POST" && request.target == "/v2/oauth/token" {
            tokens(&jwt("Some Pilot", 2_000_000_000), "refresh-1")
        } else {
            Reply::new(404, "")
        }
    }
}

#[tokio::test]
async fn other_requests_are_refused_and_the_callback_that_follows_is_exchanged() {
    let server = Server::start(exchanging()).await;
    let dir = scratch_dir("sso_exchange");
    let store = TokenFile::in_dir(&dir);
    // A file left with a wider mode is replaced by one of the user's alone.
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(store.path(), "{}").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let wide = std::fs::Permissions::from_mode(0o644);
        std::fs::set_permissions(store.path(), wide).unwrap();
    }
    let ipv6 = has_ipv6().await;
    let run = run_login(&server, &store, false, move |url, port| {
        let host = format!("localhost:{port}");
        let last = if ipv6 { "::1" } else { "127.0.0.1" };
        vec![
            ("127.0.0.1", get("/callback?code=c&state=wrong", &host)),
            ("127.0.0.1", get("/callback?code=c", &host)),
            ("127.0.0.1", get("/favicon.ico", &host)),
            (
                "127.0.0.1",
                get(&callback_of(url, "c"), &format!("evil.example:{port}")),
            ),
            (last, get(&callback_of(url, "the-code"), &host)),
        ]
    })
    .await;
    let saved = run.result.unwrap();
    assert_eq!(run.refused, 4);
    for answer in &run.answers[..4] {
        assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
        assert!(answer.contains("not the login's callback"), "{answer}");
        assert!(
            answer.contains("x-content-type-options: nosniff"),
            "{answer}"
        );
    }
    assert_eq!(saved.refresh_token, "refresh-1");
    assert_eq!(
        saved.character,
        Some(Character {
            id: 2_112_000_001,
            name: "Some Pilot".to_string()
        })
    );
    assert!(
        run.answers[4].starts_with("HTTP/1.1 200"),
        "{}",
        run.answers[4]
    );
    assert!(run.answers[4].contains("Some Pilot"));
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(
        request.headers.get("content-type").map(String::as_str),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        field(request, "grant_type").as_deref(),
        Some("authorization_code")
    );
    assert_eq!(field(request, "code").as_deref(), Some("the-code"));
    assert_eq!(
        field(request, "client_id").as_deref(),
        Some("0123456789abcdef")
    );
    let verifier = field(request, "code_verifier").unwrap();
    assert_eq!(
        challenge_of(&verifier),
        query_of(&run.url, "code_challenge")
    );
    #[cfg(unix)]
    assert_eq!(mode(&store.path()), 0o600);
    assert_eq!(store.logins().unwrap().characters, vec![saved]);
    assert_eq!(
        files_in(&dir),
        ["login.json", "login.lock"],
        "no temporary file"
    );
    assert!(!listening(run.port).await);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_connection_that_sends_nothing_holds_up_no_callback() {
    let server = Server::start(exchanging()).await;
    let dir = scratch_dir("sso_idle");
    let started = Instant::now();
    let run = run_login(&server, &TokenFile::in_dir(&dir), true, |url, port| {
        vec![(
            "127.0.0.1",
            get(&callback_of(url, "c"), &format!("127.0.0.1:{port}")),
        )]
    })
    .await;
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn the_callback_with_an_error_ends_the_login_and_nothing_is_written() {
    let server = Server::start(|_| tokens("a", "r")).await;
    let dir = scratch_dir("sso_refused");
    let store = TokenFile::in_dir(&dir);
    let run = run_login(&server, &store, false, |url, port| {
        let target = format!(
            "/callback?error=access_denied&state={}",
            query_of(url, "state")
        );
        vec![("127.0.0.1", get(&target, &format!("localhost:{port}")))]
    })
    .await;
    let error = run.result.unwrap_err();
    assert!(matches!(error, SsoError::Callback(_)), "{error:?}");
    assert!(error.to_string().contains("access_denied"), "{error}");
    assert!(
        run.answers[0].starts_with("HTTP/1.1 400"),
        "{}",
        run.answers[0]
    );
    assert!(!listening(run.port).await);
    assert!(server.requests().is_empty(), "no code was exchanged");
    assert!(!dir.exists(), "nothing was written");
}

#[tokio::test]
async fn too_many_other_requests_end_the_login() {
    let server = Server::start(|_| tokens("a", "r")).await;
    let dir = scratch_dir("sso_too_many");
    let run = run_login(&server, &TokenFile::in_dir(&dir), false, |_, port| {
        (0..32)
            .map(|_| {
                (
                    "127.0.0.1",
                    get("/callback?state=x", &format!("localhost:{port}")),
                )
            })
            .collect()
    })
    .await;
    assert!(
        matches!(run.result, Err(SsoError::TooManyRequests(32))),
        "{:?}",
        run.result
    );
    assert!(!listening(run.port).await);
    assert!(server.requests().is_empty() && !dir.exists());
}

#[tokio::test]
async fn a_failed_exchange_is_said_and_writes_nothing() {
    let server = Server::start(|_| {
        Reply::new(
            400,
            r#"{"error":"invalid_grant","error_description":"bad code"}"#,
        )
    })
    .await;
    let dir = scratch_dir("sso_failed_exchange");
    let store = TokenFile::in_dir(&dir);
    let run = run_login(&server, &store, false, |url, port| {
        vec![(
            "127.0.0.1",
            get(&callback_of(url, "made-up"), &format!("localhost:{port}")),
        )]
    })
    .await;
    let error = run.result.unwrap_err();
    assert!(error.to_string().contains("invalid_grant"), "{error}");
    assert_eq!(server.requests().len(), 1, "a code is never sent again");
    assert!(
        run.answers[0].starts_with("HTTP/1.1 502"),
        "{}",
        run.answers[0]
    );
    assert!(!dir.exists());

    // And where the SSO cannot be reached at all.
    let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let unreachable = Endpoints {
        authorize: "https://sso.invalid/".to_string(),
        token: format!("{base}/v2/oauth/token"),
    };
    let error = exchange_code(&plain(), &unreachable, &config(1), "c", "v", 0)
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SsoError::Unreachable { .. }), "{error:?}");
    assert!(!error.needs_login());
}

#[tokio::test]
async fn no_redirect_is_followed_and_no_plain_http_is_sent_outside_tests() {
    let elsewhere = Server::start(|_| tokens("a", "r")).await;
    let target = format!("{}/v2/oauth/token", elsewhere.base);
    for status in [307, 308, 302] {
        let target = target.clone();
        let server =
            Server::start(move |_| Reply::new(status, "").header("location", &target)).await;
        let error = exchange_code(&plain(), &endpoints(&server), &config(1), "c", "v", 0)
            .await
            .err()
            .unwrap();
        assert!(
            matches!(&error, SsoError::Unexpected { detail, .. } if detail.contains(&status.to_string())),
            "{error:?}"
        );
        assert_eq!(server.requests().len(), 1);
    }
    assert!(
        elsewhere.requests().is_empty(),
        "the redirect was not followed"
    );
    let error = exchange_code(
        &http_client(),
        &endpoints(&elsewhere),
        &config(1),
        "c",
        "v",
        0,
    )
    .await
    .err()
    .unwrap();
    assert!(matches!(error, SsoError::Unreachable { .. }), "{error:?}");
    assert!(elsewhere.requests().is_empty(), "nothing went over http://");
}

#[tokio::test]
async fn a_long_answer_is_refused_and_the_lifetime_is_kept_plausible() {
    let long = format!("{{\"access_token\": \"{}\"}}", "x".repeat(REPLY_BYTES));
    let (with, without) = (long.clone(), long);
    for server in [
        Server::start(move |_| Reply::new(200, with.clone())).await,
        Server::start(move |_| Reply::new(200, without.clone()).without_length()).await,
    ] {
        let error = exchange_code(&plain(), &endpoints(&server), &config(1), "c", "v", 0)
            .await
            .err()
            .unwrap();
        assert!(
            matches!(&error, SsoError::Unexpected { detail, .. } if detail.contains("KiB")),
            "{error:?}"
        );
    }
    for (expires_in, lifetime) in [(10, 60), (1199, 1199), (1_000_000_000, 86_400)] {
        let server = Server::start(move |_| {
            Reply::new(
                200,
                serde_json::json!({"access_token": "a", "expires_in": expires_in}).to_string(),
            )
        })
        .await;
        let tokens = exchange_code(&plain(), &endpoints(&server), &config(1), "c", "v", 1000)
            .await
            .ok()
            .unwrap();
        assert_eq!(tokens.expires_at, 1000 + lifetime, "{expires_in}");
    }
}

fn session_on<S: RefreshStore + Send + Sync + 'static>(
    server: &Server,
    store: S,
    refresh_token: &str,
) -> Session<S> {
    Session::new(
        config(8642),
        endpoints(server),
        store,
        Saved {
            refresh_token: refresh_token.to_string(),
            character: None,
            scopes: None,
        },
        plain(),
    )
}

/// A stand-in that counts the refreshes, and gives each access token its count.
async fn refreshing() -> (Server, Arc<Mutex<usize>>) {
    let count = Arc::new(Mutex::new(0));
    let seen = count.clone();
    let server = Server::start(move |request| {
        let mut count = seen.lock().unwrap();
        *count += 1;
        assert_eq!(
            field(request, "grant_type").as_deref(),
            Some("refresh_token")
        );
        assert_eq!(
            field(request, "client_id").as_deref(),
            Some("0123456789abcdef")
        );
        let given = field(request, "refresh_token").unwrap();
        assert!(given == "refresh-1" || given == "refresh-2", "{given}");
        tokens(&format!("{}-{count}", jwt("Some Pilot", 0)), "refresh-2")
    })
    .await;
    (server, count)
}

#[tokio::test]
async fn the_access_token_is_refreshed_when_it_has_expired_and_a_new_refresh_token_kept() {
    let (server, count) = refreshing().await;
    let dir = scratch_dir("sso_refresh");
    let store = TokenFile::in_dir(&dir);
    // The login as `--login` kept it, which named no character.
    let saved = Saved {
        refresh_token: "refresh-1".to_string(),
        character: None,
        scopes: None,
    };
    store.save(&saved, None).unwrap();
    let session = session_on(&server, store.clone(), "refresh-1");
    let start = 1_800_000_000;
    let first = session.access_token_at(start).await.unwrap();
    assert!(first.ends_with("-1"), "{first}");
    assert_eq!(
        store.logins().unwrap().characters[0].refresh_token,
        "refresh-2"
    );
    #[cfg(unix)]
    assert_eq!(mode(&store.path()), 0o600);
    assert_eq!(
        session.character().await.map(|character| character.name),
        Some("Some Pilot".to_string())
    );
    // Current: no request.
    assert_eq!(session.access_token_at(start + 600).await.unwrap(), first);
    assert_eq!(*count.lock().unwrap(), 1);
    // Within a minute of its expiry, and past it: refreshed.
    let second = session.access_token_at(start + 1199 - 30).await.unwrap();
    assert!(second.ends_with("-2"), "{second}");
    let third = session.access_token_at(start + 5000).await.unwrap();
    assert!(third.ends_with("-3"), "{third}");
    assert_eq!(server.requests().len(), 3);
    let _ = std::fs::remove_dir_all(dir);
}

/// A store that cannot save.
struct Unwritable;

impl RefreshStore for Unwritable {
    fn save(&self, _: &Saved, _: Option<&Saved>) -> Result<(), SsoError> {
        Err(SsoError::Io {
            what: "cannot write",
            path: PathBuf::from("nowhere"),
            error: std::io::Error::other("full"),
        })
    }
}

#[tokio::test]
async fn a_new_refresh_token_that_cannot_be_saved_is_said_and_kept_by_the_session() {
    let (server, count) = refreshing().await;
    let session = session_on(&server, Unwritable, "refresh-1");
    let error = session.access_token_at(0).await.unwrap_err();
    assert!(matches!(error, SsoError::Io { .. }), "{error:?}");
    let token = session.access_token_at(0).await.unwrap();
    assert!(token.ends_with("-1"), "{token}");
    assert_eq!(*count.lock().unwrap(), 1, "the access token was kept");
    assert!(session.character().await.is_some());
    // The next refresh sends the new refresh token, which the stand-in checks.
    assert!(
        session
            .access_token_at(10_000)
            .await
            .unwrap()
            .ends_with("-2")
    );
}

/// P13-6: a refusal of the grant is sent once more after about 2 s, with the same refresh token,
/// and refused again, asks to log in again.
#[tokio::test]
async fn a_refused_refresh_is_tried_once_more_and_then_asks_to_log_in_again() {
    let server = Server::start(|_| {
        Reply::new(
            400,
            r#"{"error":"invalid_grant","error_description":"Invalid refresh token."}"#,
        )
    })
    .await;
    let dir = scratch_dir("sso_refused_refresh");
    let session = session_on(&server, TokenFile::in_dir(&dir), "refresh-1");
    let error = session.access_token_at(0).await.unwrap_err();
    assert!(error.needs_login(), "{error:?}");
    let text = error.to_string();
    assert!(
        text.contains("invalid_grant") && text.contains("--login"),
        "{text}"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 2, "once more, and no more");
    let gap = requests[1].arrived - requests[0].arrived;
    assert!(
        gap >= REFUSAL_PAUSE && gap < REFUSAL_PAUSE + std::time::Duration::from_secs(1),
        "{gap:?}"
    );
    for request in &requests {
        assert_eq!(
            field(request, "refresh_token").as_deref(),
            Some("refresh-1")
        );
    }
    assert_eq!(REFUSAL_PAUSE, std::time::Duration::from_secs(2));
    assert!(!dir.exists(), "nothing was written");
    // Fix round: the refusal is final, so a later request gets it without asking EVE.
    let again = session.access_token_at(10).await.unwrap_err();
    assert!(again.needs_login() && again.to_string().contains("invalid_grant"));
    assert_eq!(server.requests().len(), 2, "not sent again");

    let server = Server::start(|_| Reply::new(503, "")).await;
    let session = session_on(&server, TokenFile::in_dir(&dir), "refresh-1");
    let error = session.access_token_at(0).await.unwrap_err();
    assert!(
        !error.needs_login(),
        "a server error is not a refusal: {error:?}"
    );
}

/// The pause of the tests that do not measure it.
const SHORT_PAUSE: std::time::Duration = std::time::Duration::from_millis(200);

/// P13-6: `invalid_token` is taken as `invalid_grant` is.
#[tokio::test]
async fn an_invalid_token_is_tried_once_more_and_then_asks_to_log_in_again() {
    let server = Server::start(|_| Reply::new(400, r#"{"error":"invalid_token"}"#)).await;
    let dir = scratch_dir("sso_invalid_token");
    let session = session_on(&server, TokenFile::in_dir(&dir), "refresh-1").pausing(SHORT_PAUSE);
    let error = session.access_token_at(0).await.unwrap_err();
    assert!(error.needs_login(), "{error:?}");
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].arrived - requests[0].arrived >= SHORT_PAUSE);
    assert!(!dir.exists(), "nothing was written");
}

/// P13-6: a refusal that the second try turns into tokens saves the new refresh token and gives
/// the access token, so nothing is said.
#[tokio::test]
async fn a_refusal_followed_by_success_saves_and_says_nothing() {
    let refused = Arc::new(Mutex::new(false));
    let server = Server::start(move |_| {
        let mut refused = refused.lock().unwrap();
        if !*refused {
            *refused = true;
            return Reply::new(400, r#"{"error":"invalid_grant"}"#);
        }
        tokens(&format!("{}-ok", jwt("Some Pilot", 0)), "refresh-2")
    })
    .await;
    let dir = scratch_dir("sso_refused_then_taken");
    let store = TokenFile::in_dir(&dir);
    store
        .save(
            &Saved {
                refresh_token: "refresh-1".to_string(),
                character: None,
                scopes: None,
            },
            None,
        )
        .unwrap();
    let (session, _tracker) = tracked(&server, store.clone());
    let session = session.pausing(SHORT_PAUSE);
    let token = session.access_token_at(0).await.unwrap();
    assert!(token.ends_with("-ok"), "{token}");
    assert_eq!(server.requests().len(), 2);
    assert_eq!(token_in(&store), "refresh-2");
    let _ = std::fs::remove_dir_all(dir);
}

/// P13-6: a client that EVE's login does not take names `sso.json`, asks for no new login, and is
/// not sent again.
#[tokio::test]
async fn an_application_refused_names_the_settings_and_asks_for_no_new_login() {
    for code in ["invalid_client", "unauthorized_client"] {
        let body = format!(r#"{{"error":"{code}","error_description":"bad\u001b[2J client"}}"#);
        let server = Server::start(move |_| Reply::new(401, body.clone())).await;
        let dir = scratch_dir("sso_bad_client");
        let session =
            session_on(&server, TokenFile::in_dir(&dir), "refresh-1").pausing(SHORT_PAUSE);
        let error = session.access_token_at(0).await.unwrap_err();
        assert!(matches!(error, SsoError::BadClient { .. }), "{error:?}");
        assert!(!error.needs_login(), "{error:?}");
        let text = error.to_string();
        assert!(
            text.contains(CONFIG_FILE) && text.contains(code) && !text.contains("--login"),
            "{text}"
        );
        assert!(!text.contains('\u{1b}'), "{text}");
        assert_eq!(server.requests().len(), 1, "{code} is not sent again");
        assert!(!dir.exists(), "nothing was written");
    }
}

/// P13-6: a refused refresh that waits for its second try as the program quits sends no more, and
/// the wait at the end does not wait for the pause.
#[tokio::test]
async fn the_pause_before_the_second_try_ends_as_the_program_quits() {
    let server = Server::start(|_| Reply::new(400, r#"{"error":"invalid_grant"}"#)).await;
    let dir = scratch_dir("sso_pause_quit");
    let (session, tracker) = tracked(&server, TokenFile::in_dir(&dir));
    let session = Arc::new(session.pausing(std::time::Duration::from_secs(20)));
    let asking = session.clone();
    let refreshing = tokio::spawn(async move { asking.access_token_at(0).await });
    while server.requests().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let started = Instant::now();
    let finished = tracker
        .finish(
            std::time::Duration::from_secs(10),
            || {},
            std::future::pending(),
        )
        .await;
    assert!(finished.refreshes_ended && finished.saves_tried);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    let error = refreshing.await.unwrap().unwrap_err();
    assert!(error.needs_login(), "{error:?}");
    assert_eq!(server.requests().len(), 1, "no second try");
    assert!(!dir.exists(), "nothing was written");
}

#[test]
fn retry_after_is_seconds_or_an_http_date_against_the_answers_date() {
    use reqwest::header::{DATE, HeaderMap, HeaderValue, RETRY_AFTER};
    let headers = |pairs: &[(reqwest::header::HeaderName, &'static str)]| {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(name.clone(), HeaderValue::from_static(value));
        }
        map
    };
    assert_eq!(retry_at(&headers(&[]), 1000), None);
    assert_eq!(
        retry_at(&headers(&[(RETRY_AFTER, " 120 ")]), 1000),
        Some(1120)
    );
    assert_eq!(retry_at(&headers(&[(RETRY_AFTER, "soon")]), 1000), None);
    // A date 90 s after the answer's `Date`, on a machine whose clock is far from it.
    let dated = headers(&[
        (RETRY_AFTER, "Thu, 10 Dec 2026 12:01:30 GMT"),
        (DATE, "Thu, 10 Dec 2026 12:00:00 GMT"),
    ]);
    assert_eq!(retry_at(&dated, 1000), Some(1090));
    // Without `Date`, against this machine's clock; a date gone by is now.
    let undated = headers(&[(RETRY_AFTER, "Thu, 10 Dec 2026 12:01:30 GMT")]);
    let at = chrono::DateTime::parse_from_rfc2822("Thu, 10 Dec 2026 12:01:30 GMT")
        .unwrap()
        .timestamp();
    assert_eq!(retry_at(&undated, at - 30), Some(at));
    assert_eq!(retry_at(&undated, at + 30), Some(at + 30));
    assert_eq!(
        retry_at(&headers(&[(RETRY_AFTER, "99999999999999999999")]), 1000),
        None,
        "past u64: not a number of seconds, nor a date"
    );
    // Fix round: a wait of up to a day is believed, and a longer one is no `Retry-After`.
    let seconds = |text: &'static str| retry_at(&headers(&[(RETRY_AFTER, text)]), 1000);
    assert_eq!(seconds("86400"), Some(1000 + 86_400));
    for text in ["86401", "99999999999", "18446744073709551615"] {
        assert_eq!(seconds(text), None, "{text}");
    }
    // A present date against a `Date` of 1970 is a wait of 57 years: none.
    let far = headers(&[
        (RETRY_AFTER, "Thu, 10 Dec 2026 12:01:30 GMT"),
        (DATE, "Thu, 01 Jan 1970 00:00:00 GMT"),
    ]);
    assert_eq!(retry_at(&far, 1000), None);
}

/// Fix round of P13-6, the user's choice: `invalid_request` and `invalid_scope` are a fault that
/// lasts, which asks for no new login, is not sent again, and does not say to try again.
#[tokio::test]
async fn a_refused_request_is_a_lasting_fault_and_not_sent_again() {
    for code in ["invalid_request", "invalid_scope"] {
        let body = format!(r#"{{"error":"{code}"}}"#);
        let server = Server::start(move |_| Reply::new(400, body.clone())).await;
        let dir = scratch_dir("sso_refused_request");
        let session =
            session_on(&server, TokenFile::in_dir(&dir), "refresh-1").pausing(SHORT_PAUSE);
        let error = session.access_token_at(0).await.unwrap_err();
        assert!(
            matches!(&error, SsoError::RequestRefused { code: given, .. } if *given == code),
            "{error:?}"
        );
        assert!(!error.needs_login());
        let text = error.to_string();
        assert!(!text.contains("Try again"), "{text}");
        assert_eq!(
            text.contains("--login with the character logs it in with the needed permissions"),
            code == "invalid_scope",
            "{text}"
        );
        assert_eq!(server.requests().len(), 1, "{code}");
        assert!(!dir.exists());
    }
}

/// Fix round of P13-6: a refused grant whose answer is a 429 or has `Retry-After` is not sent
/// again at once, whatever its code.
#[tokio::test]
async fn a_refusal_with_a_429_or_retry_after_is_not_tried_again_at_once() {
    for (status, retry_after) in [(429, None), (400, Some(5))] {
        let server = Server::start(move |_| {
            let reply = Reply::new(status, r#"{"error":"invalid_grant"}"#);
            match retry_after {
                Some(seconds) => reply.header("retry-after", seconds),
                None => reply,
            }
        })
        .await;
        let dir = scratch_dir("sso_refused_no_retry");
        let session =
            session_on(&server, TokenFile::in_dir(&dir), "refresh-1").pausing(SHORT_PAUSE);
        let error = session.access_token_at(0).await.unwrap_err();
        assert!(error.needs_login(), "{status}: {error:?}");
        assert_eq!(server.requests().len(), 1, "{status}");
    }
}

/// Fix round of P13-6: where the second try gets another answer than a refusal, its error keeps
/// the first refusal too, for the log.
#[tokio::test]
async fn a_second_try_with_another_answer_keeps_the_first_refusal() {
    let refused = Arc::new(Mutex::new(false));
    let server = Server::start(move |_| {
        let mut refused = refused.lock().unwrap();
        if !*refused {
            *refused = true;
            return Reply::new(
                400,
                r#"{"error":"invalid_grant","error_description":"first"}"#,
            );
        }
        Reply::new(429, "").header("retry-after", 30)
    })
    .await;
    let dir = scratch_dir("sso_refused_then_429");
    let session = session_on(&server, TokenFile::in_dir(&dir), "refresh-1").pausing(SHORT_PAUSE);
    let error = session.access_token_at(1000).await.unwrap_err();
    let SsoError::NotNow {
        status, retry_at, ..
    } = &error
    else {
        panic!("{error:?}")
    };
    assert_eq!((*status, retry_at.is_some()), (429, true));
    let text = error.to_string();
    assert!(
        text.contains("after a refusal (HTTP 400, invalid_grant (first)), HTTP 429"),
        "{text}"
    );
    assert!(!error.needs_login());
    assert_eq!(server.requests().len(), 2);
}

/// Fix round of P13-6: callers that wait for a refresh that ends refused get the refusal without
/// sending the refused token again.
#[tokio::test]
async fn callers_waiting_for_a_refused_refresh_do_not_send_it_again() {
    let server = Server::start(|_| {
        Reply::new(400, r#"{"error":"invalid_grant"}"#).delay(std::time::Duration::from_millis(100))
    })
    .await;
    let dir = scratch_dir("sso_refused_queued");
    let (session, _tracker) = tracked(&server, TokenFile::in_dir(&dir));
    let session = Arc::new(session.pausing(SHORT_PAUSE));
    let callers: Vec<_> = (0..3)
        .map(|_| {
            let session = session.clone();
            tokio::spawn(async move { session.access_token_at(0).await })
        })
        .collect();
    for caller in callers {
        assert!(caller.await.unwrap().unwrap_err().needs_login());
    }
    assert_eq!(server.requests().len(), 2, "the first and its second try");
}

/// Fix round of P13-6: the expiry and `Retry-After` count from when the answer came, not from
/// when the request was asked for.
#[tokio::test]
async fn times_count_from_when_the_answer_came() {
    let server =
        Server::start(|_| tokens("a", "r").delay(std::time::Duration::from_millis(1200))).await;
    let got = exchange_code(&plain(), &endpoints(&server), &config(1), "c", "v", 1000)
        .await
        .ok()
        .unwrap();
    assert!(
        (1000 + 1 + 1199..=1000 + 2 + 1199).contains(&got.expires_at),
        "{}",
        got.expires_at
    );
    let server = Server::start(|_| {
        Reply::new(429, "")
            .header("retry-after", 5)
            .delay(std::time::Duration::from_millis(1200))
    })
    .await;
    let error = exchange_code(&plain(), &endpoints(&server), &config(1), "c", "v", 1000)
        .await
        .err()
        .unwrap();
    let SsoError::NotNow {
        retry_at: Some(at), ..
    } = error
    else {
        panic!("{error:?}")
    };
    assert!((1000 + 1 + 5..=1000 + 2 + 5).contains(&at), "{at}");
    // The second try of a refused refresh counts from its own answer, after the pause.
    let refused = Arc::new(Mutex::new(false));
    let server = Server::start(move |_| {
        let mut refused = refused.lock().unwrap();
        if !*refused {
            *refused = true;
            return Reply::new(400, r#"{"error":"invalid_grant"}"#);
        }
        tokens("a", "refresh-1")
    })
    .await;
    let dir = scratch_dir("sso_times_after_pause");
    let session = session_on(&server, TokenFile::in_dir(&dir), "refresh-1")
        .pausing(std::time::Duration::from_millis(1100));
    session.access_token_at(1000).await.unwrap();
    let expires_at = session.kept.held.lock().await.access.as_ref().unwrap().1;
    assert!(
        (1000 + 1 + 1199..=1000 + 2 + 1199).contains(&expires_at),
        "{expires_at}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn open_says_there_is_no_login_before_it_looks_at_the_settings() {
    let dir = scratch_dir("sso_open");
    let paths = paths(&dir);
    assert!(matches!(open(&paths, &[]), Err(SsoError::NotLoggedIn)));
    let store = TokenFile::in_dir(&paths.data);
    store
        .save(
            &Saved {
                refresh_token: "r".to_string(),
                character: None,
                scopes: None,
            },
            None,
        )
        .unwrap();
    assert!(matches!(open(&paths, &[]), Err(SsoError::NoConfig { .. })));
    // A damaged file is said without any of its text.
    for text in [
        "{SECRET",
        r#"{"refresh_token": "SECRET", "character": "SECRET"}"#,
        r#"{"refresh_token": "SECRET""#,
    ] {
        std::fs::write(store.path(), text).unwrap();
        let error = open(&paths, &[]).err().unwrap();
        assert!(
            matches!(error, SsoError::BadTokenFile { .. }) && error.needs_login(),
            "{error:?}"
        );
        let shown = error.to_string();
        assert!(
            !shown.contains("SECRET") && shown.contains("line 1"),
            "{shown}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn pilot(id: u64, name: &str, refresh_token: &str) -> Saved {
    Saved {
        refresh_token: refresh_token.to_string(),
        character: Some(Character {
            id,
            name: name.to_string(),
        }),
        scopes: Some(fit_scopes(SCOPES.iter().map(ToString::to_string).collect())),
    }
}

/// Two characters in the store of `paths`, as the program writes them.
fn two_logged_in(paths: &Paths) -> TokenFile {
    let store = TokenFile::in_dir(&paths.data);
    store.save(&pilot(1, "First Pilot", "r-1"), None).unwrap();
    store.save(&pilot(2, "Second Pilot", "r-2"), None).unwrap();
    store
}

#[test]
fn a_login_adds_a_character_and_one_logged_in_again_keeps_its_number() {
    let dir = scratch_dir("sso_several");
    let store = two_logged_in(&paths(&dir));
    let names = |store: &TokenFile| -> Vec<(String, String)> {
        let logins = store.logins().unwrap().characters;
        logins
            .into_iter()
            .map(|saved| (saved.character.unwrap().name, saved.refresh_token))
            .collect()
    };
    let pair = |name: &str, token: &str| (name.to_string(), token.to_string());
    assert_eq!(
        names(&store),
        [pair("First Pilot", "r-1"), pair("Second Pilot", "r-2")]
    );
    // The first again, renamed: its entry is replaced where it is.
    store.save(&pilot(1, "First Renamed", "r-3"), None).unwrap();
    store.save(&pilot(3, "Third Pilot", "r-4"), None).unwrap();
    assert_eq!(
        names(&store),
        [
            pair("First Renamed", "r-3"),
            pair("Second Pilot", "r-2"),
            pair("Third Pilot", "r-4"),
        ]
    );
    #[cfg(unix)]
    assert_eq!(mode(&store.path()), 0o600);
    // A refreshed login replaces its own entry, and one logged out meanwhile is not added again.
    let mut logins = store.logins().unwrap();
    let before = pilot(2, "Second Pilot", "r-2");
    assert_eq!(
        logins.put(pilot(2, "Second Pilot", "r-5"), Some(&before)),
        Some(2)
    );
    let gone = pilot(9, "Gone", "r-9");
    assert_eq!(logins.put(pilot(9, "Gone", "r-10"), Some(&gone)), None);
    assert_eq!(logins.characters.len(), 3);
    // A login that named no character is its own entry, found by its refresh token.
    let unnamed = Saved {
        refresh_token: "r-u".to_string(),
        character: None,
        scopes: None,
    };
    assert_eq!(logins.put(unnamed.clone(), None), Some(4));
    let renewed = Saved {
        refresh_token: "r-u2".to_string(),
        character: None,
        scopes: None,
    };
    assert_eq!(logins.put(renewed, Some(&unnamed)), Some(4));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_single_login_of_p13_1_is_character_1_and_is_kept_by_the_next_login() {
    let dir = scratch_dir("sso_old_form");
    let paths = paths(&dir);
    std::fs::create_dir_all(&paths.data).unwrap();
    let store = TokenFile::in_dir(&paths.data);
    std::fs::write(
        store.path(),
        r#"{"refresh_token": "r-old", "character": {"id": 1, "name": "Old Pilot"}}"#,
    )
    .unwrap();
    // Kept before the scopes were read, so without the assets scope (ADR 0037).
    let lacking = format!("  (without the scope {ASSETS_SCOPE}: {GRANTS_SCOPE})");
    assert_eq!(list(&paths).unwrap(), format!(" 1  Old Pilot{lacking}"));
    store.save(&pilot(2, "New Pilot", "r-2"), None).unwrap();
    assert_eq!(
        list(&paths).unwrap(),
        format!(" 1  Old Pilot{lacking}\n 2  New Pilot")
    );
    let written = std::fs::read_to_string(store.path()).unwrap();
    assert!(written.starts_with(r#"{"characters":["#), "{written}");
    // An empty object is no login; a damaged file is replaced by a new login alone.
    std::fs::write(store.path(), "{}").unwrap();
    assert!(store.logins().unwrap().characters.is_empty());
    std::fs::write(store.path(), "{damaged").unwrap();
    assert!(matches!(
        store.save(
            &pilot(2, "New Pilot", "r-3"),
            Some(&pilot(2, "New Pilot", "r-2"))
        ),
        Err(SsoError::BadTokenFile { .. })
    ));
    store.save(&pilot(2, "New Pilot", "r-2"), None).unwrap();
    assert_eq!(list(&paths).unwrap(), " 1  New Pilot");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn the_login_keeps_the_characters_logged_in_before() {
    let server = Server::start(exchanging()).await;
    let dir = scratch_dir("sso_login_keeps");
    let store = two_logged_in(&paths(&dir));
    let run = run_login(&server, &store, false, |url, port| {
        let host = format!("localhost:{port}");
        vec![("127.0.0.1", get(&callback_of(url, "the-code"), &host))]
    })
    .await;
    run.result.unwrap();
    let names: Vec<String> = store
        .logins()
        .unwrap()
        .characters
        .into_iter()
        .map(|saved| saved.character.unwrap().name)
        .collect();
    assert_eq!(names, ["First Pilot", "Second Pilot", "Some Pilot"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn list_prints_each_character_with_its_number_or_says_how_to_log_in() {
    let dir = scratch_dir("sso_list");
    let paths = paths(&dir);
    let none = list(&paths).unwrap();
    assert!(
        none.starts_with("No character is logged in") && none.contains("--login"),
        "{none}"
    );
    two_logged_in(&paths);
    assert_eq!(list(&paths).unwrap(), " 1  First Pilot\n 2  Second Pilot");
    // A name from a file edited by hand is made printable.
    let store = TokenFile::in_dir(&paths.data);
    store
        .save(&pilot(3, "Evil\u{1b}[2JName", "r-3"), None)
        .unwrap();
    assert!(!list(&paths).unwrap().contains('\u{1b}'));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn logout_n_logs_out_that_character_alone_and_a_number_not_listed_changes_nothing() {
    let dir = scratch_dir("sso_logout");
    let paths = paths(&dir);
    let store = two_logged_in(&paths);
    let before = std::fs::read(store.path()).unwrap();
    for number in [Some("3"), Some("0"), Some("x"), Some("-1"), None] {
        let error = logout(&paths, number).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("--list"), "{number:?}: {text}");
        assert_eq!(std::fs::read(store.path()).unwrap(), before, "{number:?}");
    }
    assert!(matches!(logout(&paths, None), Err(SsoError::NoNumber)));
    let first = logout(&paths, Some("1")).unwrap();
    assert!(
        first.starts_with("Logged out character 1, First Pilot."),
        "{first}"
    );
    assert!(first.contains("1 character is still logged in"), "{first}");
    assert_eq!(list(&paths).unwrap(), " 1  Second Pilot");
    #[cfg(unix)]
    assert_eq!(mode(&store.path()), 0o600);
    // The last one takes the file, and what a stopped write of it left.
    std::fs::write(paths.data.join("login.4242.tmp"), "half").unwrap();
    let last = logout(&paths, Some("1")).unwrap();
    assert!(
        last.starts_with("Logged out character 1, Second Pilot, the last one: deleted"),
        "{last}"
    );
    assert!(last.contains("1 temporary file that"), "{last}");
    assert_eq!(files_in(&paths.data), ["login.lock"]);
    let error = logout(&paths, Some("1")).unwrap_err().to_string();
    assert!(error.contains("there is no character 1"), "{error}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The names of the files in `dir`, sorted.
fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// S3 of P13-5's review: a stopped write may hold the token of the character logged out.
#[test]
fn every_logout_deletes_what_stopped_writes_left() {
    let dir = scratch_dir("sso_logout_sweep");
    let paths = paths(&dir);
    two_logged_in(&paths);
    std::fs::write(paths.data.join("login.4242-7.tmp"), "half").unwrap();
    let text = logout(&paths, Some("2")).unwrap();
    assert!(text.contains("Deleted 1 temporary file that"), "{text}");
    assert_eq!(files_in(&paths.data), ["login.json", "login.lock"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// S4 of P13-5's review, as the user decided: a damaged file is named, and `--logout all` deletes
/// it, as it does an intact one.
#[test]
fn logout_n_names_a_damaged_file_and_logout_all_deletes_it_whatever_it_holds() {
    let dir = scratch_dir("sso_logout_damaged");
    let paths = paths(&dir);
    let store = TokenFile::in_dir(&paths.data);
    std::fs::create_dir_all(&paths.data).unwrap();
    std::fs::write(store.path(), "{\"characters\": [").unwrap();
    let error = logout(&paths, Some("1")).unwrap_err();
    assert!(matches!(error, SsoError::DamagedLogout { .. }), "{error}");
    let text = error.to_string();
    assert!(text.contains(&store.path().display().to_string()), "{text}");
    assert!(text.contains("--logout all deletes it"), "{text}");
    assert_eq!(
        std::fs::read_to_string(store.path()).unwrap(),
        "{\"characters\": ["
    );
    std::fs::write(paths.data.join("login.99.tmp"), "half").unwrap();
    let all = logout(&paths, Some("all")).unwrap();
    assert!(
        all.starts_with("Logged out every character: deleted"),
        "{all}"
    );
    assert!(all.contains("Deleted 1 temporary file that"), "{all}");
    assert_eq!(files_in(&paths.data), ["login.lock"]);
    // An intact file too; and none at all.
    two_logged_in(&paths);
    let all = logout(&paths, Some("all")).unwrap();
    assert!(all.starts_with("Logged out every character"), "{all}");
    assert!(
        list(&paths)
            .unwrap()
            .starts_with("No character is logged in")
    );
    let none = logout(&paths, Some("all")).unwrap();
    assert!(none.starts_with("No character was logged in"), "{none}");
    let _ = std::fs::remove_dir_all(dir);
}

/// S1 of P13-5's review: saves of two characters' new refresh tokens at once both land, as one
/// session's task each does in a view.
#[test]
fn saves_at_once_of_two_characters_both_land() {
    let dir = scratch_dir("sso_saves_at_once");
    let paths = paths(&dir);
    let store = two_logged_in(&paths);
    // Each rotation replaces the refresh token before it.
    store.save(&pilot(1, "First Pilot", "r-1-0"), None).unwrap();
    store
        .save(&pilot(2, "Second Pilot", "r-2-0"), None)
        .unwrap();
    let rotations: Vec<_> = [(1, "First Pilot"), (2, "Second Pilot")]
        .into_iter()
        .map(|(id, name)| {
            let store = store.clone();
            std::thread::spawn(move || {
                for turn in 0..200 {
                    let before = pilot(id, name, &format!("r-{id}-{turn}"));
                    let after = pilot(id, name, &format!("r-{id}-{}", turn + 1));
                    store.save(&after, Some(&before)).unwrap();
                }
            })
        })
        .collect();
    for rotation in rotations {
        rotation.join().unwrap();
    }
    let tokens: Vec<_> = store
        .logins()
        .unwrap()
        .characters
        .into_iter()
        .map(|saved| saved.refresh_token)
        .collect();
    assert_eq!(tokens, ["r-1-200", "r-2-200"]);
    assert_eq!(files_in(&paths.data), ["login.json", "login.lock"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// S1 of P13-5's review: a logout while a view saves new refresh tokens is not undone by them.
#[test]
fn a_logout_while_another_character_is_refreshed_is_not_undone() {
    let dir = scratch_dir("sso_logout_while_saving");
    let paths = paths(&dir);
    let store = two_logged_in(&paths);
    store
        .save(&pilot(2, "Second Pilot", "r-2-0"), None)
        .unwrap();
    let rotation = {
        let store = store.clone();
        std::thread::spawn(move || {
            for turn in 0..300 {
                let before = pilot(2, "Second Pilot", &format!("r-2-{turn}"));
                let after = pilot(2, "Second Pilot", &format!("r-2-{}", turn + 1));
                store.save(&after, Some(&before)).unwrap();
            }
        })
    };
    // The logout lands among the saves.
    while !std::fs::read_to_string(store.path())
        .unwrap()
        .contains("r-2-50")
    {
        std::thread::yield_now();
    }
    logout(&paths, Some("1")).unwrap();
    rotation.join().unwrap();
    let left = store.logins().unwrap().characters;
    assert_eq!(left, [pilot(2, "Second Pilot", "r-2-300")]);
    let _ = std::fs::remove_dir_all(dir);
}

/// S1 of P13-5's review: a save waits for the lock file that another process holds, as
/// `--logout` does while a view runs.
#[test]
fn a_save_waits_for_the_lock_file_that_another_holds() {
    let dir = scratch_dir("sso_lock_file");
    let paths = paths(&dir);
    let store = two_logged_in(&paths);
    // A file opened apart is locked apart, as another process's is.
    let other = std::fs::File::open(paths.data.join("login.lock")).unwrap();
    other.lock().unwrap();
    let save = {
        let store = store.clone();
        std::thread::spawn(move || {
            let before = pilot(1, "First Pilot", "r-1");
            store
                .save(&pilot(1, "First Pilot", "r-1-1"), Some(&before))
                .unwrap();
        })
    };
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!save.is_finished(), "the save waits");
    assert!(
        !std::fs::read_to_string(store.path())
            .unwrap()
            .contains("r-1-1")
    );
    other.unlock().unwrap();
    save.join().unwrap();
    assert!(
        std::fs::read_to_string(store.path())
            .unwrap()
            .contains("r-1-1")
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// S6 of P13-5's review: a refresh whose caller is stopped, as a check is when the character
/// dialog closes, still saves the refresh token the SSO handed out.
#[tokio::test]
async fn a_refresh_stopped_by_its_caller_still_saves_its_new_refresh_token() {
    let server = Server::start(|_| {
        tokens(&jwt("Some Pilot", 0), "refresh-2").delay(std::time::Duration::from_millis(300))
    })
    .await;
    let dir = scratch_dir("sso_refresh_stopped");
    let store = TokenFile::in_dir(&dir);
    let saved = Saved {
        refresh_token: "refresh-1".to_string(),
        character: None,
        scopes: None,
    };
    store.save(&saved, None).unwrap();
    let session = Arc::new(session_on(&server, store.clone(), "refresh-1"));
    let asking = {
        let session = session.clone();
        tokio::spawn(async move { session.access_token_at(0).await })
    };
    while server.requests().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while store.logins().unwrap().characters[0].refresh_token != "refresh-2" {
        assert!(
            Instant::now() < deadline,
            "the new refresh token was not saved"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    // The session holds it too, and its access token: nothing more is asked.
    let saved = store.logins().unwrap().characters[0].clone();
    assert!(session.holds(&saved));
    session.access_token_at(0).await.unwrap();
    assert_eq!(server.requests().len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// S5 of P13-5's review: a session is used again only while the file holds its login; a login of
/// the character made since, as after a logout, gets a session of its own.
#[tokio::test]
async fn a_session_is_kept_only_while_the_file_holds_its_login() {
    let dir = scratch_dir("sso_open_kept");
    let paths = paths(&dir);
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(
        paths.config.join(CONFIG_FILE),
        r#"{"client_id": "0123456789abcdef", "port": 8642}"#,
    )
    .unwrap();
    let store = two_logged_in(&paths);
    let first = open(&paths, &[]).unwrap();
    let again = open(&paths, &first).unwrap();
    assert!(Arc::ptr_eq(&first[0], &again[0]) && Arc::ptr_eq(&first[1], &again[1]));
    // Character 2 logged out and in again: a new refresh token in its entry.
    logout(&paths, Some("2")).unwrap();
    store
        .save(&pilot(2, "Second Pilot", "r-2-new"), None)
        .unwrap();
    let after = open(&paths, &again).unwrap();
    assert!(Arc::ptr_eq(&again[0], &after[0]));
    assert!(
        !Arc::ptr_eq(&again[1], &after[1]),
        "the old session is not taken for the new login"
    );
    assert!(after[1].holds(&pilot(2, "Second Pilot", "r-2-new")));
    let _ = std::fs::remove_dir_all(dir);
}

/// R1 of P13-5's second review: a rotation replaces only the entry that still holds the refresh
/// token it rotated from; a login of the character made since is kept.
#[test]
fn a_rotation_does_not_replace_a_login_of_its_character_made_since() {
    let dir = scratch_dir("sso_rotation_after_login");
    let paths = paths(&dir);
    let store = two_logged_in(&paths);
    logout(&paths, Some("2")).unwrap();
    store
        .save(&pilot(2, "Second Pilot", "r-2-new"), None)
        .unwrap();
    let before = pilot(2, "Second Pilot", "r-2");
    store
        .save(&pilot(2, "Second Pilot", "r-2-rotated"), Some(&before))
        .unwrap();
    let tokens: Vec<_> = store
        .logins()
        .unwrap()
        .characters
        .into_iter()
        .map(|saved| saved.refresh_token)
        .collect();
    assert_eq!(tokens, ["r-1", "r-2-new"]);
    let mut logins = store.logins().unwrap();
    assert_eq!(
        logins.put(pilot(2, "Second Pilot", "r-x"), Some(&before)),
        None
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A store that refuses the next save it is asked for, then saves to `TokenFile`.
struct RefusesOnce {
    file: TokenFile,
    refused: Mutex<bool>,
}

impl RefreshStore for RefusesOnce {
    fn save(&self, saved: &Saved, before: Option<&Saved>) -> Result<(), SsoError> {
        let mut refused = self.refused.lock().unwrap();
        if !*refused {
            *refused = true;
            return Err(SsoError::Unexpected {
                what: "the test's store",
                detail: "it refuses once".to_string(),
            });
        }
        self.file.save(saved, before)
    }
}

/// R2 of P13-5's second review: after a new refresh token could not be saved, the session still
/// holds the login the file has, so the dialog keeps it, and its next new refresh token replaces
/// that login in the file.
#[tokio::test]
async fn a_session_whose_save_failed_still_holds_the_filed_login_and_saves_the_next() {
    let count = Arc::new(Mutex::new(0));
    let seen = count.clone();
    let server = Server::start(move |request| {
        let mut count = seen.lock().unwrap();
        *count += 1;
        let given = field(request, "refresh_token").unwrap();
        tokens(&jwt("Some Pilot", 0), &format!("{given}+"))
    })
    .await;
    let dir = scratch_dir("sso_save_failed");
    let file = TokenFile::in_dir(&dir);
    let filed = pilot(2_112_000_001, "Some Pilot", "refresh-1");
    file.save(&filed, None).unwrap();
    let store = RefusesOnce {
        file: file.clone(),
        refused: Mutex::new(false),
    };
    let session = Session::new(
        config(8642),
        endpoints(&server),
        store,
        filed.clone(),
        plain(),
    );
    assert!(session.access_token_at(0).await.is_err(), "the save failed");
    assert!(session.holds(&file.logins().unwrap().characters[0]));
    // The next refresh sends the token the SSO handed out, and its answer lands.
    session.access_token_at(1_000_000).await.unwrap();
    let saved = &file.logins().unwrap().characters[0];
    assert_eq!(saved.refresh_token, "refresh-1++");
    assert!(session.holds(saved));
    assert_eq!(*count.lock().unwrap(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

/// R3 of P13-5's second review: a directory of a temporary file's name is left, a link is
/// deleted as a link, and `--logout all` deletes the file whatever else is there.
#[test]
fn a_logout_leaves_a_directory_of_a_temporary_files_name_and_deletes_the_file() {
    let dir = scratch_dir("sso_logout_odd_temps");
    let paths = paths(&dir);
    two_logged_in(&paths);
    std::fs::create_dir(paths.data.join("login.123.tmp")).unwrap();
    #[cfg(unix)]
    {
        std::fs::write(dir.join("elsewhere"), "kept").unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), paths.data.join("login.124.tmp"))
            .unwrap();
    }
    let one = logout(&paths, Some("1")).unwrap();
    assert!(one.starts_with("Logged out character 1"), "{one}");
    let all = logout(&paths, Some("all")).unwrap();
    assert!(
        all.starts_with("Logged out every character: deleted"),
        "{all}"
    );
    assert_eq!(files_in(&paths.data), ["login.123.tmp", "login.lock"]);
    #[cfg(unix)]
    assert!(dir.join("elsewhere").exists(), "the link's target stays");
    let _ = std::fs::remove_dir_all(dir);
}

/// R4 of P13-5's second review: a refresh in flight when the view quits is waited for before the
/// runtime ends, so that its new refresh token is saved.
#[test]
fn a_refresh_in_flight_as_the_program_quits_is_waited_for_and_saved() {
    let stand_in = tokio::runtime::Runtime::new().unwrap();
    let server = stand_in.block_on(Server::start(|_| {
        tokens(&jwt("Some Pilot", 0), "refresh-2").delay(std::time::Duration::from_millis(300))
    }));
    let dir = scratch_dir("sso_refresh_quit");
    let store = TokenFile::in_dir(&dir);
    let saved = Saved {
        refresh_token: "refresh-1".to_string(),
        character: None,
        scopes: None,
    };
    store.save(&saved, None).unwrap();
    let view = tokio::runtime::Runtime::new().unwrap();
    // A tracker of its own, which the refreshes of other tests do not count in (N7).
    let tracker = native::Tracker::new();
    let session =
        Arc::new(session_on(&server, store.clone(), "refresh-1").tracked_by(tracker.clone()));
    view.spawn(async move {
        let _ = session.access_token_at(0).await;
    });
    while server.requests().is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let said = Mutex::new(false);
    let finished = view.block_on(tracker.finish(
        std::time::Duration::from_secs(10),
        || *said.lock().unwrap() = true,
        std::future::pending(),
    ));
    drop(view);
    assert!(finished.refreshes_ended && finished.saves_tried && finished.unsaved.is_empty());
    assert!(native::said_at_the_end(&finished).is_empty());
    assert!(!*said.lock().unwrap(), "a wait of 300 ms is not said");
    let token = &store.logins().unwrap().characters[0].refresh_token;
    assert_eq!(token, "refresh-2");
    let _ = std::fs::remove_dir_all(dir);
}

/// A session on `store` asking the stand-in `server`, with a tracker of its own.
fn tracked<S: RefreshStore + Send + Sync + 'static>(
    server: &Server,
    store: S,
) -> (Session<S>, Arc<native::Tracker>) {
    let tracker = native::Tracker::new();
    let session = session_on(server, store, "refresh-1").tracked_by(tracker.clone());
    (session, tracker)
}

/// A stand-in whose every refresh hands out the refresh token `refresh-2`.
async fn handing_out_refresh_2() -> Server {
    Server::start(|_| tokens(&jwt("Some Pilot", 0), "refresh-2")).await
}

/// `TokenFile` in `dir` holding `refresh-1`, behind a store that refuses its first save.
fn refusing_once(dir: &Path) -> (TokenFile, RefusesOnce) {
    let file = TokenFile::in_dir(dir);
    let saved = Saved {
        refresh_token: "refresh-1".to_string(),
        character: None,
        scopes: None,
    };
    file.save(&saved, None).unwrap();
    let store = RefusesOnce {
        file: file.clone(),
        refused: Mutex::new(false),
    };
    (file, store)
}

fn token_in(file: &TokenFile) -> String {
    file.logins().unwrap().characters[0].refresh_token.clone()
}

/// N1 of P13-5's third review: a new refresh token that could not be saved is saved at the next
/// use of the session, though the access token is current and the SSO hands out the same one.
#[tokio::test]
async fn a_failed_save_is_tried_again_at_the_next_use() {
    let server = handing_out_refresh_2().await;
    let dir = scratch_dir("sso_save_again");
    let (file, store) = refusing_once(&dir);
    let (session, _tracker) = tracked(&server, store);
    assert!(session.access_token_at(0).await.is_err(), "the save failed");
    assert_eq!(token_in(&file), "refresh-1");
    session.access_token_at(0).await.unwrap();
    assert_eq!(token_in(&file), "refresh-2");
    assert_eq!(server.requests().len(), 1, "no refresh for it");
    let _ = std::fs::remove_dir_all(dir);
}

/// N1 of P13-5's third review: the same as the program quits.
#[tokio::test]
async fn a_failed_save_is_tried_again_as_the_program_quits() {
    let server = handing_out_refresh_2().await;
    let dir = scratch_dir("sso_save_at_quit");
    let (file, store) = refusing_once(&dir);
    let (session, tracker) = tracked(&server, store);
    assert!(session.access_token_at(0).await.is_err(), "the save failed");
    let finished = tracker
        .finish(
            std::time::Duration::from_secs(5),
            || {},
            std::future::pending(),
        )
        .await;
    assert!(finished.refreshes_ended && finished.unsaved.is_empty());
    assert_eq!(token_in(&file), "refresh-2");
    let _ = std::fs::remove_dir_all(dir);
}

/// N2 of P13-5's third review: once the program quits, no refresh starts, so none is dropped
/// with the runtime after the wait looked.
#[tokio::test]
async fn no_refresh_starts_once_the_program_quits() {
    let server = handing_out_refresh_2().await;
    let dir = scratch_dir("sso_no_refresh_at_quit");
    let (file, store) = refusing_once(&dir);
    let (session, tracker) = tracked(&server, store);
    tracker
        .finish(
            std::time::Duration::from_secs(5),
            || {},
            std::future::pending(),
        )
        .await;
    let error = session.access_token_at(0).await.unwrap_err();
    assert!(error.to_string().contains("quitting"), "{error}");
    assert!(server.requests().is_empty());
    assert_eq!(token_in(&file), "refresh-1");
    let _ = std::fs::remove_dir_all(dir);
}

/// N3 of P13-5's third review: the wait as the program quits ends where it is stopped, as by
/// Ctrl-C, before its bound.
#[tokio::test]
async fn the_wait_as_the_program_quits_ends_when_stopped() {
    let server = Server::start(|_| {
        tokens(&jwt("Some Pilot", 0), "refresh-2").delay(std::time::Duration::from_secs(5))
    })
    .await;
    let dir = scratch_dir("sso_wait_stopped");
    let (_file, store) = refusing_once(&dir);
    let (session, tracker) = tracked(&server, store);
    let session = Arc::new(session);
    let asking = session.clone();
    tokio::spawn(async move { asking.access_token_at(0).await });
    while server.requests().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let started = Instant::now();
    let stop = tokio::time::sleep(std::time::Duration::from_millis(100));
    let finished = tracker
        .finish(std::time::Duration::from_secs(30), || {}, stop)
        .await;
    assert!(!finished.refreshes_ended);
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    // L2 of P13-5's fourth review: the end says that a new token may be lost, and what to do.
    let said = native::said_at_the_end(&finished).join("\n");
    assert!(
        said.contains("may be lost") && said.contains("--login"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Two sessions whose new refresh tokens could not be saved, since another program holds the
/// lock file: the file, their tracker, the sessions, and the other program's hold. A save waits
/// `lock_wait` for the lock.
async fn unsaved_behind_a_held_lock(
    server: &Server,
    dir: &Path,
    lock_wait: std::time::Duration,
) -> (
    TokenFile,
    Arc<native::Tracker>,
    Vec<Session<TokenFile>>,
    std::fs::File,
) {
    let file = TokenFile::in_dir(dir);
    let logins = [
        pilot(1, "First Pilot", "r-1"),
        pilot(2, "Second Pilot", "r-2"),
    ];
    for saved in &logins {
        file.save(saved, None).unwrap();
    }
    let tracker = native::Tracker::new();
    let sessions: Vec<_> = logins
        .into_iter()
        .map(|saved| {
            let store = file.clone().waiting(lock_wait);
            Session::new(config(8642), endpoints(server), store, saved, plain())
                .tracked_by(tracker.clone())
        })
        .collect();
    let other = std::fs::File::open(dir.join("login.lock")).unwrap();
    other.lock().unwrap();
    for session in &sessions {
        let error = session.access_token_at(0).await.unwrap_err();
        assert!(matches!(error, SsoError::Locked { .. }), "{error}");
    }
    (file, tracker, sessions, other)
}

/// L1 of P13-5's fourth review: the save tried again at a session's next use does not wait for
/// another program's lock, so a token request is not held up.
#[tokio::test]
async fn a_save_tried_again_does_not_hold_up_a_token_request() {
    let server = handing_out_refresh_2().await;
    let dir = scratch_dir("sso_retry_locked");
    let wait = std::time::Duration::from_millis(400);
    let (file, _tracker, sessions, other) = unsaved_behind_a_held_lock(&server, &dir, wait).await;
    let started = Instant::now();
    for _ in 0..5 {
        sessions[0].access_token_at(0).await.unwrap();
    }
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_millis(200), "{took:?}");
    other.unlock().unwrap();
    sessions[0].access_token_at(0).await.unwrap();
    let tokens: Vec<_> = file
        .logins()
        .unwrap()
        .characters
        .into_iter()
        .map(|it| it.refresh_token)
        .collect();
    assert_eq!(tokens, ["refresh-2", "r-2"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// L1 of P13-5's fourth review: the saves at the program's end stop at Ctrl-C (a stop already
/// given here), however long each would wait.
#[tokio::test]
async fn the_saves_at_the_end_stop_at_ctrl_c() {
    let server = handing_out_refresh_2().await;
    let dir = scratch_dir("sso_end_saves_stopped");
    let wait = std::time::Duration::from_millis(400);
    let (file, tracker, _sessions, _other) = unsaved_behind_a_held_lock(&server, &dir, wait).await;
    let started = Instant::now();
    let finished = tracker
        .finish(
            std::time::Duration::from_secs(10),
            || {},
            std::future::ready(()),
        )
        .await;
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_millis(300), "{took:?}");
    assert!(!finished.saves_tried);
    assert!(!native::said_at_the_end(&finished).is_empty());
    assert_eq!(token_in(&file), "r-1");
    let _ = std::fs::remove_dir_all(dir);
}

/// L1 of P13-5's fourth review: the saves at the program's end share one bound.
#[tokio::test]
async fn the_saves_at_the_end_share_one_bound() {
    let server = handing_out_refresh_2().await;
    let dir = scratch_dir("sso_end_saves_bound");
    let wait = std::time::Duration::from_millis(400);
    let (_file, tracker, _sessions, _other) = unsaved_behind_a_held_lock(&server, &dir, wait).await;
    let started = Instant::now();
    let finished = tracker
        .finish(
            std::time::Duration::from_millis(500),
            || {},
            std::future::pending(),
        )
        .await;
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_millis(700), "{took:?}");
    assert_eq!(finished.unsaved.len(), 2);
    assert!(native::said_at_the_end(&finished)[0].contains("could not be saved"));
    let _ = std::fs::remove_dir_all(dir);
}

/// N4 of P13-5's third review: a change of the file waits a bounded time for another program's
/// lock, then fails and says so, changing nothing.
#[test]
fn a_change_gives_up_on_a_lock_another_holds_too_long() {
    let dir = scratch_dir("sso_lock_held");
    let paths = paths(&dir);
    let store = two_logged_in(&paths).waiting(std::time::Duration::from_millis(200));
    let before = std::fs::read(store.path()).unwrap();
    let other = std::fs::File::open(paths.data.join("login.lock")).unwrap();
    other.lock().unwrap();
    let save = {
        let store = store.clone();
        std::thread::spawn(move || {
            let before = pilot(1, "First Pilot", "r-1");
            store.save(&pilot(1, "First Pilot", "r-1-1"), Some(&before))
        })
    };
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while !save.is_finished() {
        assert!(Instant::now() < deadline, "the save still waits");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let error = save.join().unwrap().unwrap_err();
    assert!(matches!(error, SsoError::Locked { .. }), "{error}");
    assert!(error.to_string().contains("login.lock"), "{error}");
    assert_eq!(std::fs::read(store.path()).unwrap(), before);
    other.unlock().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

/// R6 of P13-5's second review: `--list` on a damaged file names both ways out.
#[test]
fn list_on_a_damaged_file_names_login_and_logout_all() {
    let dir = scratch_dir("sso_list_damaged");
    let paths = paths(&dir);
    std::fs::create_dir_all(&paths.data).unwrap();
    std::fs::write(paths.data.join(TOKEN_FILE), "{").unwrap();
    let text = list(&paths).unwrap_err().to_string();
    assert!(
        text.contains("--login") && text.contains("--logout all"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_refresh_of_one_character_keeps_its_new_refresh_token_in_its_own_entry() {
    let (server, _) = refreshing().await;
    let dir = scratch_dir("sso_refresh_several");
    let store = TokenFile::in_dir(&dir);
    store.save(&pilot(1, "First Pilot", "r-1"), None).unwrap();
    store
        .save(&pilot(2_112_000_001, "Some Pilot", "refresh-1"), None)
        .unwrap();
    let session = Session::new(
        config(8642),
        endpoints(&server),
        store.clone(),
        pilot(2_112_000_001, "Some Pilot", "refresh-1"),
        plain(),
    );
    assert_eq!(session.named().map(|it| it.id), Some(2_112_000_001));
    session.access_token_at(0).await.unwrap();
    let tokens: Vec<String> = store
        .logins()
        .unwrap()
        .characters
        .into_iter()
        .map(|saved| saved.refresh_token)
        .collect();
    assert_eq!(tokens, ["r-1", "refresh-2"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_readme_names_the_files_the_callback_and_the_scope() {
    let readme: String = include_str!("../../README.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for part in [
        "### Login",
        "`sso.json`",
        "`login.json`",
        "`http://localhost:PORT/callback`",
        "`esi-ui.write_waypoint.v1`",
        "`esi-location.read_location.v1`",
        "`esi-location.read_online.v1`",
        "`esi-assets.read_assets.v1`",
        "`127.0.0.1`",
        "`::1`",
        "`--login`",
        "`--list`",
        "`--logout N`",
    ] {
        assert!(readme.contains(part), "{part}");
    }
    assert_eq!((CONFIG_FILE, TOKEN_FILE), ("sso.json", "login.json"));
    let help = crate::cli::help();
    for part in ["--login", "--list", "--logout [N]", "sso.json"] {
        assert!(help.contains(part), "{part}");
    }
}

/// A stand-in that rotates: each refresh hands out `c<id>-<n+1>` for `c<id>-<n>`, the latest of its
/// character, and refuses every earlier token with `invalid_grant`. The latest token issued for
/// each character is in the map.
async fn rotating(
    names: &'static [(u64, &'static str)],
) -> (Server, Arc<Mutex<std::collections::HashMap<u64, u32>>>) {
    let latest = Arc::new(Mutex::new(
        names
            .iter()
            .map(|(id, _)| (*id, 0))
            .collect::<std::collections::HashMap<_, _>>(),
    ));
    let seen = latest.clone();
    let server = Server::start(move |request| {
        let given = field(request, "refresh_token").unwrap();
        let (id, n) = given.strip_prefix('c').unwrap().split_once('-').unwrap();
        let (id, n): (u64, u32) = (id.parse().unwrap(), n.parse().unwrap());
        let mut latest = seen.lock().unwrap();
        let current = latest.get_mut(&id).unwrap();
        if n != *current {
            return Reply::new(
                400,
                r#"{"error":"invalid_grant","error_description":"Invalid refresh token."}"#,
            );
        }
        *current += 1;
        let name = names.iter().find(|(known, _)| *known == id).unwrap().1;
        tokens(&jwt_of(id, name, 0), &format!("c{id}-{current}"))
    })
    .await;
    (server, latest)
}

/// Reproduction of the live fault after c74e08c: two logins, the dialog's refreshes, its reuse,
/// the waypoints, the quit, `--logout 2`, and a new view's refresh of character 1, against an SSO
/// that rotates. At each step the file holds the latest refresh token the SSO issued.
#[test]
fn repro_the_file_follows_a_rotating_sso_through_logout_2() {
    const NAMES: &[(u64, &str)] = &[(1, "Havanice Day"), (2, "Master jacob")];
    let stand_in = tokio::runtime::Runtime::new().unwrap();
    let (server, latest) = stand_in.block_on(rotating(NAMES));
    let dir = scratch_dir("sso_repro_rotation");
    let paths = paths(&dir);
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(
        paths.config.join(CONFIG_FILE),
        r#"{"client_id": "0123456789abcdef", "port": 8642}"#,
    )
    .unwrap();
    let store = TokenFile::in_dir(&paths.data);
    // Two `--login`s, which save with no `before`.
    store.save(&pilot(1, "Havanice Day", "c1-0"), None).unwrap();
    store.save(&pilot(2, "Master jacob", "c2-0"), None).unwrap();
    let filed = |store: &TokenFile| -> Vec<String> {
        let logins = store.logins().unwrap();
        logins
            .characters
            .into_iter()
            .map(|saved| saved.refresh_token)
            .collect()
    };
    let issued = |id: u64| format!("c{id}-{}", latest.lock().unwrap()[&id]);
    let check = |step: &str| {
        let file = filed(&store);
        let want: Vec<String> = (1..=file.len() as u64).map(issued).collect();
        assert_eq!(file, want, "after {step}");
    };
    check("the logins");

    let view = tokio::runtime::Runtime::new().unwrap();
    let tracker = native::Tracker::new();
    // The view's first dialog: `open` with nothing kept, as `Run::logins` calls it. Its sessions
    // point at EVE, so the same logins get sessions on the stand-in.
    let opened = open(&paths, &[]).unwrap();
    assert_eq!(opened.len(), 2);
    let sessions: Vec<Arc<Session<TokenFile>>> = store
        .logins()
        .unwrap()
        .characters
        .into_iter()
        .map(|saved| {
            Arc::new(
                Session::new(
                    config(8642),
                    endpoints(&server),
                    store.clone(),
                    saved,
                    plain(),
                )
                .tracked_by(tracker.clone()),
            )
        })
        .collect();
    let now = 1_800_000_000;
    // Each character's check, at once, on tasks of their own.
    view.block_on(async {
        let checks: Vec<_> = sessions
            .iter()
            .map(|session| {
                let session = session.clone();
                tokio::spawn(async move { session.access_token_at(now).await })
            })
            .collect();
        for check in checks {
            check.await.unwrap().unwrap();
        }
    });
    check("the dialog's refreshes");
    // `g` on character 1 closes the dialog; `g` on a deal opens it again and keeps both sessions.
    let again = open(&paths, &sessions).unwrap();
    assert!(Arc::ptr_eq(&again[0], &sessions[0]) && Arc::ptr_eq(&again[1], &sessions[1]));
    // The waypoints, the question asked again, and `G`: current access tokens, no refresh.
    view.block_on(async {
        sessions[0].access_token_at(now + 10).await.unwrap();
        sessions[1].access_token_at(now + 20).await.unwrap();
        sessions[1].access_token_at(now + 30).await.unwrap();
    });
    assert_eq!(server.requests().len(), 2);
    // A view kept open past the access token's life refreshes again.
    view.block_on(sessions[0].access_token_at(now + 5000))
        .unwrap();
    check("a second refresh of character 1");
    // The quit.
    let finished = view.block_on(tracker.finish(
        std::time::Duration::from_secs(10),
        || {},
        std::future::pending(),
    ));
    assert!(finished.refreshes_ended && finished.saves_tried && finished.unsaved.is_empty());
    drop(view);
    check("the quit");
    // `--logout 2`.
    logout(&paths, Some("2")).unwrap();
    assert_eq!(filed(&store), [issued(1)], "after --logout 2");
    // A new view: a session from the file refreshes character 1.
    let view = tokio::runtime::Runtime::new().unwrap();
    let saved = store.logins().unwrap().characters.remove(0);
    let session = Session::new(
        config(8642),
        endpoints(&server),
        store.clone(),
        saved,
        plain(),
    )
    .tracked_by(native::Tracker::new());
    view.block_on(session.access_token_at(now + 10_000))
        .unwrap();
    check("the new view's refresh");
    let _ = std::fs::remove_dir_all(dir);
}

/// The investigation's reproduction, turned around by P13-6: a token endpoint's 4xx that refuses
/// neither the grant nor the application, such as a rate limit, was taken for a refused login at
/// c74e08c (observed); now it says that EVE's login did not answer now, with the status and the
/// time of `Retry-After` where given, asks for no new login, is not sent again, and shows no
/// page's text.
#[tokio::test]
async fn a_rate_limited_or_passing_refusal_of_a_refresh_asks_for_no_new_login() {
    let now = 1_800_000_000;
    for (status, body, retry_after) in [
        (429, "", Some(5)),
        (429, "<html>Too Many Requests</html>", None),
        (408, "", None),
        (403, "<html>blocked</html>", Some(60)),
        (400, r#"{"error":"temporarily_unavailable"}"#, Some(5)),
    ] {
        let server = Server::start(move |_| match retry_after {
            Some(seconds) => Reply::new(status, body).header("retry-after", seconds),
            None => Reply::new(status, body),
        })
        .await;
        let dir = scratch_dir("sso_repro_429");
        let session =
            session_on(&server, TokenFile::in_dir(&dir), "refresh-1").pausing(SHORT_PAUSE);
        let error = session.access_token_at(now).await.unwrap_err();
        assert!(!error.needs_login(), "{status}: {error:?}");
        let SsoError::NotNow {
            status: said,
            retry_at,
            ..
        } = &error
        else {
            panic!("{status}: {error:?}")
        };
        assert_eq!(*said, status);
        assert_eq!(*retry_at, retry_after.map(|seconds| now + seconds));
        let text = error.to_string();
        assert!(
            text.contains("did not answer") && text.contains(&format!("HTTP {status}")),
            "{text}"
        );
        assert!(
            !text.contains("--login") && !text.contains("html"),
            "{text}"
        );
        match retry_after {
            Some(_) => assert!(text.contains("Try again after 2027-01-15"), "{text}"),
            None => assert!(text.ends_with("Try again later"), "{text}"),
        }
        assert_eq!(server.requests().len(), 1, "{status}: not sent again");
        assert!(!dir.exists(), "nothing was written");
    }
}

/// An access token whose `scp` claim is `scp`, or that has none where it is `None`.
fn jwt_granting(scp: Option<serde_json::Value>) -> String {
    let mut claims = serde_json::json!({
        "sub": "CHARACTER:EVE:2112000001",
        "name": "Some Pilot",
        "exp": 2_000_000_000,
    });
    if let Some(scp) = scp {
        claims["scp"] = scp;
    }
    format!(
        "{}.{}.signature",
        URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    )
}

/// The waypoint and location scopes of P13-5, without the assets scope.
const BEFORE_ASSETS: [&str; 3] = [SCOPES[0], SCOPES[1], SCOPES[2]];

#[test]
fn the_scopes_of_a_token_are_read_from_a_list_or_one_string() {
    assert_eq!(ASSETS_SCOPE, "esi-assets.read_assets.v1");
    assert_eq!(SCOPES[3], ASSETS_SCOPE);
    let list = jwt_granting(Some(serde_json::json!(SCOPES)));
    let mut all: Vec<String> = SCOPES.iter().map(ToString::to_string).collect();
    all.sort();
    assert_eq!(scopes_of(&list), Some(all));
    let one = jwt_granting(Some(serde_json::json!(ASSETS_SCOPE)));
    assert_eq!(scopes_of(&one), Some(vec![ASSETS_SCOPE.to_string()]));
    assert_eq!(scopes_of(&jwt_granting(None)), None);
    // Another shape is no claim, and the token's character still reads.
    let odd = jwt_granting(Some(serde_json::json!({"scope": ASSETS_SCOPE})));
    assert_eq!(scopes_of(&odd), None);
    assert!(character_of(&odd).is_some());
    // Scopes that could not be shown as they are, or are too long, are left out.
    let long = "x".repeat(101);
    let unprintable = jwt_granting(Some(serde_json::json!([
        "a\u{1b}[2Jb",
        "",
        long,
        ASSETS_SCOPE,
        ASSETS_SCOPE
    ])));
    assert_eq!(
        scopes_of(&unprintable),
        Some(vec![ASSETS_SCOPE.to_string()])
    );
    assert_eq!(scopes_of("not a token"), None);
}

#[test]
fn a_login_without_the_assets_scope_is_said_to_lack_it_with_the_login_that_grants_it() {
    let granted = |scopes: Option<&[&str]>| Saved {
        scopes: scopes.map(|scopes| scopes.iter().map(ToString::to_string).collect()),
        ..pilot(1, "Some Pilot", "r-1")
    };
    assert!(granted(Some(&SCOPES)).holds_scope(ASSETS_SCOPE));
    assert!(granted(Some(&SCOPES)).lacking(ASSETS_SCOPE).is_none());
    for (saved, unnamed) in [
        (granted(Some(&BEFORE_ASSETS)), false),
        (granted(None), true),
    ] {
        assert!(!saved.holds_scope(ASSETS_SCOPE));
        // The others are held as before, where the login names them.
        assert_eq!(
            saved.holds_scope("esi-ui.write_waypoint.v1"),
            !unnamed,
            "{saved:?}"
        );
        let error = saved.lacking(ASSETS_SCOPE).unwrap();
        assert!(error.needs_login());
        let text = error.to_string();
        for part in ["Some Pilot", "esi-assets.read_assets.v1", GRANTS_SCOPE] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert_eq!(text.contains("names no scopes"), unnamed, "{text}");
    }
}

#[test]
fn list_says_which_characters_lack_the_assets_scope() {
    let dir = scratch_dir("sso_list_scope");
    let paths = paths(&dir);
    let store = TokenFile::in_dir(&paths.data);
    store.save(&pilot(1, "First Pilot", "r-1"), None).unwrap();
    let before = Saved {
        scopes: Some(BEFORE_ASSETS.iter().map(ToString::to_string).collect()),
        ..pilot(2, "Second Pilot", "r-2")
    };
    store.save(&before, None).unwrap();
    assert_eq!(
        list(&paths).unwrap(),
        " 1  First Pilot\n 2  Second Pilot  (without the scope esi-assets.read_assets.v1: --login \
         with the character again grants it, once the application on EVE's developer site has \
         the scope)"
    );
    // The scopes are kept in the file, and left out of it where there are none.
    let written = std::fs::read_to_string(store.path()).unwrap();
    assert!(
        written.contains(r#""scopes":["esi-ui.write_waypoint.v1""#),
        "{written}"
    );
    let unnamed = Logins {
        characters: vec![Saved {
            scopes: None,
            ..pilot(3, "Third Pilot", "r-3")
        }],
    };
    assert!(!unnamed.text().contains("scopes"), "{}", unnamed.text());
    let _ = std::fs::remove_dir_all(dir);
}

/// L5 of P19-2's security review: a `scopes` of the wrong kind in the file reads as none, and loses
/// no login; I1: scopes read back keep only what a token's claim keeps.
#[test]
fn scopes_in_the_file_are_read_leniently_and_kept_fit_to_show() {
    let text = r#"{"characters": [
        {"refresh_token": "r-1", "character": {"id": 1, "name": "First"}, "scopes": 5},
        {"refresh_token": "r-2", "character": {"id": 2, "name": "Second"},
         "scopes": ["esi-assets.read_assets.v1", 7]},
        {"refresh_token": "r-3", "character": {"id": 3, "name": "Third"}, "scopes": null},
        {"refresh_token": "r-4", "character": {"id": 4, "name": "Fourth"},
         "scopes": ["esi-ui.write_waypoint.v1", "a\u001b[2Jb", "c\u202ed", "",
                    "esi-assets.read_assets.v1", "esi-assets.read_assets.v1"]}
    ]}"#;
    let logins = Logins::parse(text).unwrap();
    let scopes: Vec<Option<Vec<String>>> = logins
        .characters
        .iter()
        .map(|saved| saved.scopes.clone())
        .collect();
    assert_eq!(
        scopes,
        [
            None,
            None,
            None,
            Some(vec![
                ASSETS_SCOPE.to_string(),
                "esi-ui.write_waypoint.v1".to_string()
            ])
        ]
    );
    // Through the file: the next login keeps every character.
    let dir = scratch_dir("sso_lenient_scopes");
    let paths = paths(&dir);
    std::fs::create_dir_all(&paths.data).unwrap();
    let store = TokenFile::in_dir(&paths.data);
    std::fs::write(store.path(), text).unwrap();
    assert_eq!(list(&paths).unwrap().lines().count(), 4);
    store.save(&pilot(5, "Fifth", "r-5"), None).unwrap();
    assert_eq!(store.logins().unwrap().characters.len(), 5);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_login_keeps_the_scopes_its_token_was_granted() {
    for (scp, holds) in [
        (Some(serde_json::json!(SCOPES)), true),
        (Some(serde_json::json!(BEFORE_ASSETS)), false),
        (None, false),
    ] {
        let access = jwt_granting(scp.clone());
        let server = Server::start(move |request| match request.method.as_str() {
            "POST" => tokens(&access, "refresh-1"),
            _ => Reply::new(404, ""),
        })
        .await;
        let dir = scratch_dir("sso_login_scopes");
        let store = TokenFile::in_dir(&dir);
        let run = run_login(&server, &store, false, |url, port| {
            let host = format!("localhost:{port}");
            vec![("127.0.0.1", get(&callback_of(url, "the-code"), &host))]
        })
        .await;
        let scope = query_of(&run.url, "scope");
        assert!(scope.ends_with(" esi-assets.read_assets.v1"), "{scope}");
        let saved = run.result.unwrap();
        assert_eq!(saved.holds_scope(ASSETS_SCOPE), holds, "{scp:?}");
        assert_eq!(saved.scopes.is_some(), scp.is_some());
        assert_eq!(store.logins().unwrap().characters, vec![saved]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A login kept before the scopes were read lacks the assets scope until a refresh names it; a
/// refresh that hands out a new refresh token keeps the scopes in the file.
#[tokio::test]
async fn a_session_says_what_it_lacks_from_its_latest_token() {
    for (scp, holds) in [
        (Some(serde_json::json!(SCOPES)), true),
        (Some(serde_json::json!(BEFORE_ASSETS)), false),
    ] {
        let access = jwt_granting(scp);
        let server = Server::start(move |_| tokens(&access, "refresh-2")).await;
        let dir = scratch_dir("sso_session_scopes");
        let store = TokenFile::in_dir(&dir);
        let old = Saved {
            refresh_token: "refresh-1".to_string(),
            character: None,
            scopes: None,
        };
        store.save(&old, None).unwrap();
        let session = session_on(&server, store.clone(), "refresh-1");
        let before = session.lacking(ASSETS_SCOPE).await.unwrap();
        assert!(before.to_string().contains("names no scopes"), "{before}");
        assert!(server.requests().is_empty(), "said without a request");
        session.access_token_at(1_800_000_000).await.unwrap();
        assert_eq!(session.lacking(ASSETS_SCOPE).await.is_none(), holds);
        let kept = &store.logins().unwrap().characters[0];
        assert_eq!(kept.refresh_token, "refresh-2");
        assert_eq!(kept.holds_scope(ASSETS_SCOPE), holds);
        assert!(kept.scopes.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}
