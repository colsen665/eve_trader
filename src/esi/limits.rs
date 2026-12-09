//! ESI's two limits: the token budget of each rate-limit group, and the older error limit. Both
//! hold back requests that have not been sent yet.

use crate::rt::time::Instant;
use reqwest::header::HeaderMap;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the responses to one route said they cost, by `X-Ratelimit-Used`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spent {
    pub tokens: u64,
    /// Every response, retries and refusals included.
    pub responses: u64,
    /// The responses without `X-Ratelimit-Used`, whose cost is not known.
    pub unreported: u64,
}

impl Spent {
    /// What was spent after `earlier`, a reading of the same route.
    #[must_use]
    pub fn since(self, earlier: Self) -> Self {
        Self {
            tokens: self.tokens.saturating_sub(earlier.tokens),
            responses: self.responses.saturating_sub(earlier.responses),
            unreported: self.unreported.saturating_sub(earlier.unreported),
        }
    }
}

/// What the responses to one route said of ESI's older error limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ErrorLimit {
    /// No response to the route has come yet.
    #[default]
    Unanswered,
    /// Its responses came without the `X-ESI-Error-Limit-*` headers.
    NotSent,
    /// What the last response that had them said: errors left, and seconds until the window resets.
    Left { errors: u32, resets_in: u32 },
}

/// What one rate-limit group has left, from the `X-Ratelimit-*` headers of its last response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    pub group: String,
    /// Tokens left in the window. A 200 costs two and a 304 one.
    pub remaining: u32,
    pub limit: u32,
    /// The window as ESI writes it, such as `15m`.
    pub window: String,
}

#[derive(Debug, Clone)]
struct GroupBudget {
    remaining: u32,
    limit: u32,
    window: Duration,
    window_text: String,
}

impl GroupBudget {
    /// Under a tenth of the limit left, which a 429 also reports, with nothing left.
    fn is_low(&self) -> bool {
        u64::from(self.remaining) * 10 < u64::from(self.limit)
    }
}

#[derive(Debug, Default)]
struct Groups {
    /// Which group each route belongs to, learned from responses.
    of_route: HashMap<String, String>,
    budgets: HashMap<String, GroupBudget>,
    next_turn: HashMap<String, Instant>,
    /// The groups that have been paced, so pacing is logged once per client and group.
    paced: HashSet<String>,
    /// One gate per group, held by its one request in flight while the group is low.
    gates: HashMap<String, Arc<tokio::sync::Mutex<()>>>,
}

/// What the client knows about ESI's limits.
#[derive(Debug, Default)]
pub(super) struct Limits {
    groups: Mutex<Groups>,
    hold_until: Mutex<Option<Instant>>,
    /// By route.
    spent: Mutex<HashMap<String, Spent>>,
    error_limits: Mutex<HashMap<String, ErrorLimit>>,
    /// By route: the errors the last response with the error-limit headers said were left, and
    /// when its window ends by this machine's clock.
    error_windows: Mutex<HashMap<String, (u32, Instant)>>,
}

impl Limits {
    /// When requests may be sent again, if ESI said to stop and the time it gave has not passed.
    pub(super) fn held_until(&self) -> Option<Instant> {
        let until = (*self.hold_until.lock().unwrap())?;
        (until > Instant::now()).then_some(until)
    }

    pub(super) async fn wait_for_hold(&self) {
        while let Some(until) = self.held_until() {
            crate::rt::time::sleep_until(until).await;
        }
    }

    /// Holds every request not yet sent for `seconds`, the time ESI gave, plus one: its headers are
    /// whole seconds, so the wait can end up to a second after they say. `true` when this starts or
    /// extends the hold, which is when it is worth a log line.
    pub(super) fn hold(&self, seconds: u64) -> bool {
        let until = Instant::now() + Duration::from_secs(seconds + 1);
        let mut slot = self.hold_until.lock().unwrap();
        // A second of tolerance, so the answers of one burst are one hold and one log line.
        let extends = slot.is_none_or(|current| current + Duration::from_secs(1) < until);
        if slot.is_none_or(|current| current < until) {
            *slot = Some(until);
        }
        extends
    }

    /// The gate of `route`'s group while its budget is low, which lets one of its requests be in
    /// flight at a time. `None` when the group has enough left, or is not known yet.
    pub(super) fn low_gate(&self, route: &str) -> Option<Arc<tokio::sync::Mutex<()>>> {
        let mut groups = self.groups.lock().unwrap();
        let group = groups.of_route.get(route)?.clone();
        if !groups.budgets.get(&group)?.is_low() {
            return None;
        }
        Some(groups.gates.entry(group).or_default().clone())
    }

    /// Waits for this request's turn while its group is low: requests are then spaced at the
    /// window's average rate, two tokens each. Returns a line to log the first time.
    pub(super) async fn pace(&self, route: &str) -> Option<String> {
        let (turn, line) = {
            let mut groups = self.groups.lock().unwrap();
            let group = groups.of_route.get(route)?.clone();
            let budget = groups.budgets.get(&group)?.clone();
            if !budget.is_low() {
                return None;
            }
            let interval = budget.window * 2 / budget.limit.max(1);
            let now = Instant::now();
            let turn = groups
                .next_turn
                .get(&group)
                .copied()
                .unwrap_or(now)
                .max(now);
            groups.next_turn.insert(group.clone(), turn + interval);
            let line = groups.paced.insert(group.clone()).then(|| {
                format!(
                    "[RATE LIMIT] {} has {} of {} tokens left; spacing its requests {}ms apart",
                    group,
                    budget.remaining,
                    budget.limit,
                    interval.as_millis()
                )
            });
            (turn, line)
        };
        crate::rt::time::sleep_until(turn).await;
        line
    }

    /// Records the `X-Ratelimit-*` headers of a response to `route`.
    pub(super) fn record(&self, route: &str, headers: &HeaderMap) {
        let text = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
        let (Some(group), Some(limit), Some(remaining)) = (
            text("x-ratelimit-group"),
            text("x-ratelimit-limit"),
            text("x-ratelimit-remaining").and_then(|value| value.trim().parse().ok()),
        ) else {
            return;
        };
        let Some((tokens, window)) = parse_limit(limit) else {
            return;
        };
        let mut groups = self.groups.lock().unwrap();
        groups.of_route.insert(route.to_string(), group.to_string());
        groups.budgets.insert(
            group.to_string(),
            GroupBudget {
                remaining,
                limit: tokens,
                window,
                window_text: limit
                    .split_once('/')
                    .map_or("", |(_, w)| w)
                    .trim()
                    .to_string(),
            },
        );
    }

    /// Counts what a response to `route` says it cost, and what it says of the error limit. A
    /// response without the error-limit headers keeps what an earlier one said.
    pub(super) fn count(&self, route: &str, headers: &HeaderMap) {
        let number = |name: &str| {
            let text = headers.get(name)?.to_str().ok()?;
            text.trim().parse::<u64>().ok()
        };
        let mut spent = self.spent.lock().unwrap();
        let spent = spent.entry(route.to_string()).or_default();
        spent.responses += 1;
        match number("x-ratelimit-used") {
            Some(tokens) => spent.tokens += tokens,
            None => spent.unreported += 1,
        }
        let said = match (
            number("x-esi-error-limit-remain"),
            number("x-esi-error-limit-reset"),
        ) {
            (Some(errors), Some(resets_in)) => Some(ErrorLimit::Left {
                errors: errors as u32,
                resets_in: resets_in as u32,
            }),
            _ => None,
        };
        if let Some(ErrorLimit::Left { errors, resets_in }) = said {
            let ends = Instant::now() + Duration::from_secs(u64::from(resets_in));
            let mut windows = self.error_windows.lock().unwrap();
            windows.insert(route.to_string(), (errors, ends));
        }
        let mut limits = self.error_limits.lock().unwrap();
        let limit = limits.entry(route.to_string()).or_default();
        match said {
            Some(said) => *limit = said,
            None if *limit == ErrorLimit::Unanswered => *limit = ErrorLimit::NotSent,
            None => {}
        }
    }

    /// What the responses to `route` cost so far.
    pub(super) fn spent(&self, route: &str) -> Spent {
        let spent = self.spent.lock().unwrap();
        spent.get(route).copied().unwrap_or_default()
    }

    /// What the responses to `route` said of the error limit.
    pub(super) fn error_limit(&self, route: &str) -> ErrorLimit {
        let limits = self.error_limits.lock().unwrap();
        limits.get(route).copied().unwrap_or_default()
    }

    /// The errors left in the window that the last response to `route` with the error-limit
    /// headers said, and when that window ends, while it has not ended.
    pub(super) fn errors_left(&self, route: &str) -> Option<(u32, Instant)> {
        let windows = self.error_windows.lock().unwrap();
        let (errors, ends) = *windows.get(route)?;
        (ends > Instant::now()).then_some((errors, ends))
    }

    /// What the group of a route has left, when ESI has said.
    pub(super) fn of_route(&self, route: &str) -> Option<Budget> {
        let groups = self.groups.lock().unwrap();
        let name = groups.of_route.get(route)?;
        groups.budgets.get(name).map(|budget| Budget {
            group: name.clone(),
            remaining: budget.remaining,
            limit: budget.limit,
            window: budget.window_text.clone(),
        })
    }

    /// The group with the smallest share of its budget left.
    pub(super) fn tightest(&self) -> Option<Budget> {
        let groups = self.groups.lock().unwrap();
        groups
            .budgets
            .iter()
            .min_by_key(|(name, budget)| {
                let share =
                    u64::from(budget.remaining) * 1_000_000 / u64::from(budget.limit.max(1));
                (share, name.to_string())
            })
            .map(|(name, budget)| Budget {
                group: name.clone(),
                remaining: budget.remaining,
                limit: budget.limit,
                window: budget.window_text.clone(),
            })
    }
}

/// The route a path belongs to: its numeric segments replaced, so `/markets/10000002/orders/` and
/// `/markets/10000043/orders/` share one and `/markets/prices/` has its own. ESI assigns its
/// rate-limit groups per route.
pub(super) fn route_of(method: &str, path: &str) -> String {
    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            if segment.bytes().all(|byte| byte.is_ascii_digit()) {
                "{id}"
            } else {
                segment
            }
        })
        .collect();
    format!("{method} {}", segments.join("/"))
}

/// Reads an `X-Ratelimit-Limit` value such as `12000/15m` into its tokens and its window.
fn parse_limit(text: &str) -> Option<(u32, Duration)> {
    let (tokens, window) = text.split_once('/')?;
    let tokens = tokens.trim().parse().ok()?;
    let window = window.trim();
    let unit = window.chars().last()?;
    let count: u64 = window[..window.len() - unit.len_utf8()].parse().ok()?;
    let seconds = match unit {
        's' => count,
        'm' => count * 60,
        'h' => count * 3600,
        _ => return None,
    };
    Some((tokens, Duration::from_secs(seconds)))
}

// Native only: tokio's runtime.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_route_is_the_path_with_its_ids_replaced() {
        assert_eq!(
            route_of("GET", "/markets/10000002/orders/"),
            "GET markets/{id}/orders"
        );
        assert_eq!(
            route_of("GET", "/markets/10000043/orders/"),
            route_of("GET", "/markets/10000002/orders")
        );
        assert_ne!(
            route_of("GET", "/markets/prices/"),
            route_of("GET", "/markets/10000002/orders/")
        );
        assert_ne!(
            route_of("GET", "/universe/names/"),
            route_of("POST", "/universe/names/")
        );
    }

    #[test]
    fn a_limit_is_read_into_tokens_and_window() {
        assert_eq!(
            parse_limit("12000/15m"),
            Some((12000, Duration::from_secs(900)))
        );
        assert_eq!(parse_limit("100/10s"), Some((100, Duration::from_secs(10))));
        for bad in ["12000", "x/15m", "12000/15d", "12000/"] {
            assert_eq!(parse_limit(bad), None, "{bad}");
        }
    }

    #[tokio::test]
    async fn a_burst_of_refusals_is_one_hold() {
        let limits = Limits::default();
        assert!(limits.hold(5), "the first starts it");
        assert!(!limits.hold(5), "the next of the burst does not");
        assert!(limits.hold(60), "a longer one extends it");
    }
}
