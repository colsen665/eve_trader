//! A local HTTP server for tests: it answers each request by calling a function on it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, Clone)]
pub(crate) struct Request {
    pub method: String,
    /// The path with its query.
    pub target: String,
    pub headers: HashMap<String, String>,
    pub body: String,
    /// How many requests came before this one.
    pub index: usize,
    pub arrived: Instant,
}

impl Request {
    pub fn page(&self) -> u32 {
        self.query("page")
            .and_then(|page| page.parse().ok())
            .unwrap_or(1)
    }

    pub fn query(&self, name: &str) -> Option<String> {
        let (_, query) = self.target.split_once('?')?;
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
    pub delay: Duration,
    /// Closes the connection without answering.
    pub hang_up: bool,
    /// Sends no `content-length`, so the body ends where the connection closes.
    pub no_length: bool,
}

impl Reply {
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into(),
            delay: Duration::ZERO,
            hang_up: false,
            no_length: false,
        }
    }

    pub fn header(mut self, name: &'static str, value: impl ToString) -> Self {
        self.headers.push((name, value.to_string()));
        self
    }

    pub fn budget(self, limit: &str, remaining: u32) -> Self {
        self.header("x-ratelimit-group", "test")
            .header("x-ratelimit-limit", limit)
            .header("x-ratelimit-remaining", remaining)
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn without_length(mut self) -> Self {
        self.no_length = true;
        self
    }

    pub fn hang_up() -> Self {
        Self {
            hang_up: true,
            ..Self::new(200, "")
        }
    }
}

pub(crate) struct Server {
    pub base: String,
    requests: Arc<Mutex<Vec<Request>>>,
    in_flight: Arc<Mutex<(usize, usize)>>,
}

impl Server {
    pub async fn start(answer: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
        let in_flight: Arc<Mutex<(usize, usize)>> = Arc::default();
        let answer = Arc::new(answer);
        let (seen, counts) = (requests.clone(), in_flight.clone());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (answer, seen, counts) = (answer.clone(), seen.clone(), counts.clone());
                tokio::spawn(async move {
                    let Some(mut request) = read_request(&mut socket).await else {
                        return;
                    };
                    {
                        let mut seen = seen.lock().unwrap();
                        request.index = seen.len();
                        seen.push(request.clone());
                        let mut counts = counts.lock().unwrap();
                        counts.0 += 1;
                        counts.1 = counts.1.max(counts.0);
                    }
                    let reply = answer(&request);
                    tokio::time::sleep(reply.delay).await;
                    counts.lock().unwrap().0 -= 1;
                    if reply.hang_up {
                        return;
                    }
                    let mut text =
                        format!("HTTP/1.1 {} Test\r\nconnection: close\r\n", reply.status);
                    if reply.status != 304 && !reply.no_length {
                        text.push_str(&format!("content-length: {}\r\n", reply.body.len()));
                    }
                    for (name, value) in &reply.headers {
                        text.push_str(&format!("{name}: {value}\r\n"));
                    }
                    text.push_str("\r\n");
                    if reply.status != 304 {
                        text.push_str(&reply.body);
                    }
                    let _ = socket.write_all(text.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        Self {
            base,
            requests,
            in_flight,
        }
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    /// The most requests that were being answered at once.
    pub fn most_in_flight(&self) -> usize {
        self.in_flight.lock().unwrap().1
    }
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Request> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 4096];
    let end = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end;
        }
        match socket.read(&mut buffer).await {
            Ok(0) | Err(_) => return None,
            Ok(count) => bytes.extend_from_slice(&buffer[..count]),
        }
    };
    let head = String::from_utf8_lossy(&bytes[..end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?.to_string(), first.next()?.to_string());
    let headers: HashMap<String, String> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_lowercase(), value.trim().to_string()))
        .collect();
    let length: usize = headers
        .get("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    while bytes.len() < end + 4 + length {
        match socket.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(count) => bytes.extend_from_slice(&buffer[..count]),
        }
    }
    Some(Request {
        method,
        target,
        headers,
        body: String::from_utf8_lossy(&bytes[end + 4..]).to_string(),
        index: 0,
        arrived: Instant::now(),
    })
}

/// A stand-in for a character's assets (ADR 0037), `GET /characters/{character_id}/assets/`, as
/// ESI is recalled to serve them: the records in pages, with `X-Pages`, `Expires`,
/// `Last-Modified` and an ETag, for the access token of the character alone. A request without
/// `Authorization: Bearer <token>` is answered 401, and one for another character 403, as
/// recalled; a page in `failing` is answered with its status.
#[derive(Debug, Clone)]
pub(crate) struct Assets {
    pub character: u64,
    pub token: String,
    /// The records of each page, in order.
    pub pages: Vec<Vec<serde_json::Value>>,
    /// Pages answered with a status of their own.
    pub failing: Vec<(u32, u16)>,
    /// `Last-Modified` of every page, in unix seconds, but those of `modified_at`.
    pub modified: i64,
    pub modified_at: Vec<(u32, i64)>,
    /// How long the pages are current by their `Expires`, against their `Date`, in seconds.
    pub lifetime: i64,
}

impl Assets {
    pub fn new(character: u64, token: &str, pages: Vec<Vec<serde_json::Value>>) -> Self {
        Self {
            character,
            token: token.to_string(),
            pages,
            failing: Vec::new(),
            modified: 1_700_000_000,
            modified_at: Vec::new(),
            lifetime: 3600,
        }
    }

    /// The answer to `request`, or `None` where it is not for a character's assets.
    pub fn answer(&self, request: &Request) -> Option<Reply> {
        let path = request.target.split('?').next().unwrap_or("");
        let character: u64 = path
            .strip_prefix("/characters/")?
            .strip_suffix("/assets/")?
            .parse()
            .ok()?;
        let bearer = format!("Bearer {}", self.token);
        if request.headers.get("authorization") != Some(&bearer) {
            return Some(Reply::new(401, r#"{"error":"authentication failure"}"#));
        }
        if character != self.character {
            return Some(Reply::new(403, r#"{"error":"token not valid for scope"}"#));
        }
        let number = request.page();
        if let Some((_, status)) = self.failing.iter().find(|(page, _)| *page == number) {
            return Some(Reply::new(*status, r#"{"error":"a failing page"}"#));
        }
        let Some(records) = (number as usize)
            .checked_sub(1)
            .and_then(|at| self.pages.get(at))
        else {
            return Some(Reply::new(
                404,
                r#"{"error":"Requested page does not exist!"}"#,
            ));
        };
        let now = chrono::Utc::now().timestamp();
        // The tag follows the records, as a real one follows the answer: a page that changed is
        // not answered 304 to the tag of what it was.
        let body = serde_json::Value::from(records.clone()).to_string();
        let etag = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            body.hash(&mut hasher);
            format!("\"assets-{number}-{:x}\"", hasher.finish())
        };
        if request.headers.get("if-none-match") == Some(&etag) {
            return Some(
                Reply::new(304, "")
                    .header("date", http_date(now))
                    .header("expires", http_date(now + self.lifetime)),
            );
        }
        let modified = self
            .modified_at
            .iter()
            .find(|(page, _)| *page == number)
            .map_or(self.modified, |(_, at)| *at);
        // The route's group and the cost of a 200, as P19-3 measured them.
        Some(
            Reply::new(200, body)
                .header("x-ratelimit-group", "char-asset")
                .header("x-ratelimit-limit", "1800/15m")
                .header("x-ratelimit-remaining", 1798)
                .header("x-ratelimit-used", 2)
                .header("x-pages", self.pages.len())
                .header("date", http_date(now))
                .header("expires", http_date(now + self.lifetime))
                .header("last-modified", http_date(modified))
                .header("etag", etag),
        )
    }
}

/// The unix time `seconds` as an HTTP date, as in `Date` and `Expires`.
pub(crate) fn http_date(seconds: i64) -> String {
    let time = chrono::DateTime::from_timestamp(seconds, 0).unwrap();
    time.to_rfc2822().replace("+0000", "GMT")
}

/// An asset record in ESI's recalled shape (ADR 0037).
pub(crate) fn asset_json(
    item_id: i64,
    type_id: i32,
    quantity: i64,
    location: (i64, &str),
    location_flag: &str,
    is_singleton: bool,
) -> serde_json::Value {
    let (location_id, location_type) = location;
    serde_json::json!({
        "item_id": item_id,
        "type_id": type_id,
        "quantity": quantity,
        "location_id": location_id,
        "location_type": location_type,
        "location_flag": location_flag,
        "is_singleton": is_singleton,
    })
}
