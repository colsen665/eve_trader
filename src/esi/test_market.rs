//! A market on the local test server, for tests that fetch, change it, and fetch again.

use super::markets::{MarketOrder, OrderRange, Side};
use super::test_server::{Reply, Request, Server};
use crate::graph::tests::traded_world;
use crate::static_data::StaticData;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// When the orders are from, in unix seconds. The real clock does not go this far back, so ages in
/// tests are large and do not depend on it.
pub(crate) const TAKEN: i64 = 1_700_000_000;

pub(crate) struct State {
    /// Orders with their region.
    pub orders: Vec<(i32, MarketOrder)>,
    /// `Last-Modified` of every listing. `None` leaves it out.
    pub modified: Option<i64>,
    /// Parts of the targets that are refused.
    pub refused: Vec<&'static str>,
    /// How many tokens are left of 12,000.
    pub budget: u32,
    pub delay: Duration,
    /// How long a request for names takes more than another.
    pub names_delay: Duration,
    /// Parts of the targets whose second page is from a time before the first.
    pub mixed: Vec<&'static str>,
    /// Parts of the targets that ESI fails to answer, as in its daily downtime: with a status of
    /// 502 or 504, or by dropping the connection for 0.
    pub down: Vec<(&'static str, u16)>,
    /// How long those failures take more than an answer.
    pub down_delay: Duration,
    /// Parts of the targets whose `Last-Modified` is 204 s before that of the others, as ESI's
    /// listings of one type were on 2026-12-02.
    pub older: Vec<&'static str>,
    /// Public contracts with their region, each listed on page 1 of its region (ADR 0030).
    pub contracts: Vec<(i32, serde_json::Value)>,
    /// The items of each contract by its ID. A contract without them answers 404, as one that is
    /// gone. As P11-2 saw, neither contract route sends `X-Ratelimit-*` headers.
    pub items: std::collections::HashMap<i64, serde_json::Value>,
    /// What the contract replies say of ESI's error limit: the errors left, and the seconds until
    /// its window resets.
    pub error_limit: (u32, u32),
    /// How many seconds the contract listing is current by its `Expires`, against its `Date`.
    /// `None` leaves both out, and the client takes its default.
    pub listing_lifetime: Option<i64>,
    /// The characters by their ID: the system each is in, and whether it is in game, as the
    /// routes of a character's location and online status answer (ADR 0032). A character not
    /// here is answered 404.
    pub pilots: std::collections::HashMap<u64, (i32, bool)>,
    /// Parts of the targets that are answered 403, as for a login without the scope.
    pub forbidden: Vec<&'static str>,
    /// The characters' assets (ADR 0037), each answered for its own character alone.
    pub assets: Vec<super::test_server::Assets>,
    /// A stand-in of EVE's token endpoint at `/v2/oauth/token`: the access token it hands out for
    /// each refresh token. Any other refresh token is refused with `invalid_grant`.
    pub access: std::collections::HashMap<String, String>,
}

/// A public item exchange at a station, in ESI's shape as P11-2 read it: issued at `issued` and
/// expiring 30 days later, in unix seconds.
pub(crate) fn contract_json(id: i64, station: i64, price: f64, issued: i64) -> serde_json::Value {
    let time = |at: i64| {
        chrono::DateTime::from_timestamp(at, 0)
            .unwrap()
            .to_rfc3339()
    };
    serde_json::json!({
        "contract_id": id, "type": "item_exchange", "price": price, "volume": 1.0,
        "start_location_id": station, "end_location_id": station, "for_corporation": false,
        "date_issued": time(issued), "date_expired": time(issued + 30 * 86_400),
        "issuer_id": 2_112_000_001, "issuer_corporation_id": 98_000_001, "title": "",
    })
}

/// Items of a contract, each given: a type and a quantity.
pub(crate) fn items_json(items: &[(i32, i64)]) -> serde_json::Value {
    let items: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(record, &(type_id, quantity))| {
            serde_json::json!({"record_id": record, "type_id": type_id, "quantity": quantity,
                "is_included": true, "item_id": record})
        })
        .collect();
    serde_json::json!(items)
}

/// What ESI answered during its downtime on 2026-12-02, measured by the user: a 502 for `/status/`
/// and a 504 for market orders, each with these bodies, with `X-Ratelimit-Used` of 0, and without
/// the error-limit headers or `Retry-After`.
pub(crate) fn downtime(status: u16) -> Reply {
    let body = match status {
        502 => r#"{"status":502,"error":"Bad Gateway"}"#,
        _ => r#"{"error":"Timeout contacting tranquility","timeout":10}"#,
    };
    Reply::new(status, body)
        .header("x-esi-cache-status", "MISS")
        .header("x-ratelimit-used", 0)
}

pub(crate) struct TestMarket {
    pub server: Server,
    pub state: Arc<Mutex<State>>,
}

/// 1 - 2 - 3 in region 1 and 3 - 4 to region 2, all high security, each with one station.
pub(crate) fn statics() -> StaticData {
    traded_statics(&[], &[])
}

/// `statics`, where the owner of every station supplies the types `supply` and demands the types
/// `demand` (ADR 0029).
pub(crate) fn traded_statics(supply: &[i32], demand: &[i32]) -> StaticData {
    traded_world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.7, 1), (4, 0.6, 2)],
        &[(1, 2), (2, 3), (3, 4)],
        supply,
        demand,
    )
}

pub(crate) fn order(
    id: i64,
    side: Side,
    type_id: i32,
    system: i32,
    price: f64,
    units: i32,
) -> MarketOrder {
    MarketOrder {
        order_id: id,
        location_id: 60_000_000 + i64::from(system),
        price,
        issued: 0,
        type_id,
        system_id: system,
        volume_remain: units,
        min_volume: 1,
        duration: 90,
        range: OrderRange::Station,
        is_buy_order: side == Side::Buy,
        partly_filled: false,
        npc: false,
    }
}

impl TestMarket {
    /// Items 1 and 2 are bought in system 1 at 10, and wanted in system 4 at 20 and 15. Item 3 is
    /// bought in system 1 at 10 and wanted in system 2 at 14.
    pub async fn start() -> Self {
        let state = Arc::new(Mutex::new(State {
            orders: vec![
                (1, order(11, Side::Sell, 1, 1, 10.0, 100)),
                (1, order(12, Side::Sell, 2, 1, 10.0, 50)),
                (1, order(13, Side::Sell, 3, 1, 10.0, 20)),
                (2, order(21, Side::Buy, 1, 4, 20.0, 80)),
                (2, order(22, Side::Buy, 2, 4, 15.0, 40)),
                (1, order(23, Side::Buy, 3, 2, 14.0, 20)),
            ],
            modified: Some(TAKEN),
            refused: Vec::new(),
            budget: 11_000,
            delay: Duration::ZERO,
            names_delay: Duration::ZERO,
            mixed: Vec::new(),
            down: Vec::new(),
            down_delay: Duration::ZERO,
            older: Vec::new(),
            contracts: Vec::new(),
            items: std::collections::HashMap::new(),
            error_limit: (100, 55),
            listing_lifetime: None,
            pilots: std::collections::HashMap::new(),
            forbidden: Vec::new(),
            assets: Vec::new(),
            access: std::collections::HashMap::new(),
        }));
        let shared = state.clone();
        let server = Server::start(move |request| answer(&shared.lock().unwrap(), request)).await;
        Self { server, state }
    }

    pub fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap());
    }

    /// The targets asked for since `from` requests ago, without the server's own part.
    pub fn targets(&self, from: usize) -> Vec<String> {
        let requests = self.server.requests();
        requests[from..]
            .iter()
            .map(|request| request.target.clone())
            .collect()
    }
}

fn answer(state: &State, request: &Request) -> Reply {
    let target = request.target.as_str();
    let delay = match target.starts_with("/universe/names") {
        true => state.delay + state.names_delay,
        false => state.delay,
    };
    if let Some((_, status)) = state.down.iter().find(|(part, _)| target.contains(part)) {
        return match status {
            0 => Reply::hang_up(),
            status => downtime(*status).budget("12000/15m", state.budget),
        }
        .delay(delay + state.down_delay);
    }
    // ESI's rate-limiting page gives 5 tokens for a 4xx, and 2 for a 2xx.
    if state.refused.iter().any(|part| target.contains(part)) {
        return Reply::new(400, "refused")
            .header("x-ratelimit-used", 5)
            .delay(delay);
    }
    // The route that sets an autopilot waypoint answers 204 with nothing (recalled, ADR 0032).
    if target.starts_with("/ui/autopilot/waypoint/") {
        return Reply::new(204, "").delay(delay);
    }
    if state.forbidden.iter().any(|part| target.contains(part)) {
        return Reply::new(403, r#"{"error":"token not valid for scope"}"#).delay(delay);
    }
    if target.starts_with("/v2/oauth/token") {
        let given = url::form_urlencoded::parse(request.body.as_bytes())
            .find(|(name, _)| name == "refresh_token")
            .map(|(_, value)| value.into_owned());
        return match given.and_then(|given| state.access.get(&given)) {
            Some(access) => Reply::new(
                200,
                serde_json::json!({
                    "access_token": access,
                    "expires_in": 1199,
                    "token_type": "Bearer",
                })
                .to_string(),
            )
            .header("content-type", "application/json"),
            None => Reply::new(400, r#"{"error":"invalid_grant"}"#)
                .header("content-type", "application/json"),
        }
        .delay(delay);
    }
    let path = target.split('?').next().unwrap_or("");
    if let Some(id) = path
        .strip_prefix("/characters/")
        .and_then(|rest| rest.strip_suffix("/assets/"))
    {
        let held = state
            .assets
            .iter()
            .find(|assets| assets.character.to_string() == id);
        let reply = held.and_then(|assets| assets.answer(request));
        return reply.unwrap_or_else(|| Reply::new(404, "")).delay(delay);
    }
    // A character's location, cached about 5 s, and whether it is in game, about 60 s (recalled,
    // ADR 0032).
    if let Some(rest) = target.strip_prefix("/characters/") {
        let (id, route) = rest.split_once('/').unwrap();
        let Some(&(system, online)) = state.pilots.get(&id.parse().unwrap()) else {
            return Reply::new(404, r#"{"error":"Character not found"}"#).delay(delay);
        };
        let (body, lifetime) = match route {
            "location/" => (serde_json::json!({"solar_system_id": system}), 5),
            "online/" => (serde_json::json!({"online": online, "logins": 7}), 60),
            _ => return Reply::new(404, "").delay(delay),
        };
        let at = |seconds: i64| {
            let time = chrono::Utc::now() + chrono::Duration::seconds(seconds);
            time.to_rfc2822().replace("+0000", "GMT")
        };
        return Reply::new(200, body.to_string())
            .header("date", at(0))
            .header("expires", at(lifetime))
            .delay(delay);
    }
    if let Some(rest) = target.strip_prefix("/contracts/public/items/") {
        let id: i64 = rest.split('/').next().unwrap().parse().unwrap();
        return match state.items.get(&id) {
            Some(items) => Reply::new(200, items.to_string()).header("x-pages", 1),
            None => Reply::new(404, r#"{"error":"Contract not found!"}"#),
        }
        .header("x-esi-error-limit-remain", state.error_limit.0)
        .header("x-esi-error-limit-reset", state.error_limit.1)
        .delay(delay);
    }
    if let Some(rest) = target.strip_prefix("/contracts/public/") {
        let region: i32 = rest.split('/').next().unwrap().parse().unwrap();
        let listed: Vec<_> = state
            .contracts
            .iter()
            .filter(|(of, _)| *of == region && request.page() == 1)
            .map(|(_, contract)| contract.clone())
            .collect();
        let mut reply = Reply::new(200, serde_json::json!(listed).to_string())
            .header("x-pages", 1)
            .header("x-esi-error-limit-remain", 100)
            .header("x-esi-error-limit-reset", 55)
            .delay(delay);
        if let Some(lifetime) = state.listing_lifetime {
            let at = |seconds: i64| {
                let time = chrono::Utc::now() + chrono::Duration::seconds(seconds);
                time.to_rfc2822().replace("+0000", "GMT")
            };
            reply = reply.header("date", at(0)).header("expires", at(lifetime));
        }
        return reply;
    }
    let reply = if target.starts_with("/universe/names") {
        let ids: Vec<i64> = serde_json::from_str(&request.body).unwrap();
        let names: Vec<_> = ids
            .iter()
            .map(|id| serde_json::json!({"id": id, "name": format!("Station {id}")}))
            .collect();
        Reply::new(200, serde_json::json!(names).to_string())
    } else if target.starts_with("/markets/prices") {
        // The route of the average prices has the older error limit, and no budget, as ESI's
        // answers on 2026-12-02 showed.
        return Reply::new(200, r#"[{"type_id": 1, "average_price": 20.0}]"#)
            .header("x-esi-error-limit-remain", 100)
            .header("x-esi-error-limit-reset", 55)
            .delay(delay);
    } else {
        let region = target.split('/').nth(2).unwrap().parse::<i32>().unwrap();
        let side = request.query("order_type").unwrap();
        let type_id = request.query("type_id");
        let orders = state.orders.iter().filter(|(of, order)| {
            *of == region
                && order.is_buy_order == (side == "buy")
                && type_id
                    .as_ref()
                    .is_none_or(|id| *id == order.type_id.to_string())
        });
        let mixed = state.mixed.iter().any(|part| target.contains(part));
        let later = request.page() > 1;
        let orders: Vec<_> = orders.filter(|_| !later).map(|(_, it)| json(it)).collect();
        let reply = Reply::new(200, serde_json::json!(orders).to_string())
            .header("x-pages", if mixed { 2 } else { 1 });
        match state.modified {
            Some(at) => {
                let at = if mixed && later { at - 60 } else { at };
                let older = state.older.iter().any(|part| target.contains(part));
                let at = if older { at - 204 } else { at };
                let time = chrono::DateTime::from_timestamp(at, 0).unwrap();
                reply.header("last-modified", time.to_rfc2822().replace("+0000", "GMT"))
            }
            None => reply,
        }
    };
    reply
        .budget("12000/15m", state.budget)
        .header("x-ratelimit-used", 2)
        .delay(delay)
}

fn json(order: &MarketOrder) -> serde_json::Value {
    let issued = chrono::DateTime::from_timestamp(order.issued, 0).unwrap();
    let range = match order.range {
        OrderRange::Station => "station".to_string(),
        OrderRange::SolarSystem => "solarsystem".to_string(),
        OrderRange::Jumps(jumps) => jumps.to_string(),
        OrderRange::Region => "region".to_string(),
    };
    serde_json::json!({
        "order_id": order.order_id, "location_id": order.location_id, "price": order.price,
        "issued": issued.to_rfc3339(), "type_id": order.type_id, "system_id": order.system_id,
        "volume_remain": order.volume_remain, "volume_total": order.volume_remain,
        "min_volume": order.min_volume, "duration": order.duration, "range": range,
        "is_buy_order": order.is_buy_order,
    })
}
