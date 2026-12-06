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
