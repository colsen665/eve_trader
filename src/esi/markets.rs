//! Market orders and average prices, deserialized straight into compact records.

use crate::static_data::StaticData;
use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;

/// Location IDs from here up are player structures. NPC stations are in the 60 millions.
pub const FIRST_STRUCTURE_ID: i64 = 1_000_000_000_000;

/// How far from its own place a buy order can be filled. Sell orders are always at their place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderRange {
    Station,
    SolarSystem,
    Jumps(u8),
    Region,
}

/// A market order, without the fields nothing here uses.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(from = "RawOrder")]
pub struct MarketOrder {
    pub order_id: i64,
    pub location_id: i64,
    pub price: f64,
    /// Unix seconds.
    #[serde(deserialize_with = "unix_seconds")]
    pub issued: i64,
    pub type_id: i32,
    pub system_id: i32,
    pub volume_remain: i32,
    pub min_volume: i32,
    /// In days.
    pub duration: u16,
    pub range: OrderRange,
    pub is_buy_order: bool,
    /// Whether `volume_remain` is below the order's `volume_total`. Kept as a flag so that the
    /// record stays at 56 bytes.
    pub partly_filled: bool,
    /// Whether the order is taken to be an NPC's (ADR 0029): [`MarketOrder::is_npc_on`], worked
    /// out once when the order enters a snapshot. False as ESI sends it.
    pub npc: bool,
}

/// An order as ESI sends it, with the fields that become `partly_filled`.
#[derive(Deserialize)]
struct RawOrder {
    order_id: i64,
    location_id: i64,
    price: f64,
    #[serde(deserialize_with = "unix_seconds")]
    issued: i64,
    type_id: i32,
    system_id: i32,
    volume_remain: i32,
    volume_total: i32,
    min_volume: i32,
    duration: u16,
    range: OrderRange,
    is_buy_order: bool,
}

impl From<RawOrder> for MarketOrder {
    fn from(raw: RawOrder) -> Self {
        Self {
            order_id: raw.order_id,
            location_id: raw.location_id,
            price: raw.price,
            issued: raw.issued,
            type_id: raw.type_id,
            system_id: raw.system_id,
            volume_remain: raw.volume_remain,
            min_volume: raw.min_volume,
            duration: raw.duration,
            range: raw.range,
            is_buy_order: raw.is_buy_order,
            partly_filled: raw.volume_remain < raw.volume_total,
            npc: false,
        }
    }
}

/// The longest a player's order lasts, in days. ESI lists buy orders of 365 days.
pub const LONGEST_PLAYER_ORDER: u16 = 90;

impl MarketOrder {
    /// Whether the order lasts longer than a player's can.
    pub fn is_long_lived(&self) -> bool {
        self.duration > LONGEST_PLAYER_ORDER
    }

    /// Whether the order, on `side` of the book it is in, is an NPC's (ADR 0029): it is
    /// long-lived, and the corporation that owns its station lists its type as demand for a buy
    /// order and as supply for a sell order. A
    /// long-lived order outside its owner's list counts as a player's. That such orders are NPC
    /// orders, and that they stay available, is not verified in game.
    pub fn is_npc_on(&self, statics: &StaticData, side: Side) -> bool {
        self.is_long_lived()
            && statics.trades_as_npc(self.location_id, self.type_id, side == Side::Buy)
    }

    pub fn in_structure(&self) -> bool {
        self.location_id >= FIRST_STRUCTURE_ID
    }
}

/// CCP's average and adjusted price of one type, over all of New Eden.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct AveragePrice {
    pub type_id: i32,
    pub average_price: Option<f64>,
}

/// Which side of the book to ask ESI for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Sell,
    Buy,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sell => "sell",
            Self::Buy => "buy",
        }
    }
}

/// The path of a region's orders.
pub fn orders_path(region_id: i32) -> String {
    format!("markets/{region_id}/orders/")
}

pub const PRICES_PATH: &str = "markets/prices/";

impl<'de> Deserialize<'de> for OrderRange {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RangeVisitor;
        impl Visitor<'_> for RangeVisitor {
            type Value = OrderRange;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an order range")
            }
            fn visit_str<E: Error>(self, text: &str) -> Result<OrderRange, E> {
                match text {
                    "station" => Ok(OrderRange::Station),
                    "solarsystem" => Ok(OrderRange::SolarSystem),
                    "region" => Ok(OrderRange::Region),
                    jumps => jumps
                        .parse()
                        .map(OrderRange::Jumps)
                        .map_err(|_| E::custom(format!("unknown order range {text:?}"))),
                }
            }
        }
        deserializer.deserialize_str(RangeVisitor)
    }
}

/// An RFC 3339 time, as ESI writes them, in unix seconds.
pub(super) fn unix_seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    struct TimeVisitor;
    impl Visitor<'_> for TimeVisitor {
        type Value = i64;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an RFC 3339 time")
        }
        fn visit_str<E: Error>(self, text: &str) -> Result<i64, E> {
            chrono::DateTime::parse_from_rfc3339(text)
                .map(|time| time.timestamp())
                .map_err(E::custom)
        }
    }
    deserializer.deserialize_str(TimeVisitor)
}

/// [`unix_seconds`] for a time that may be missing or `null`. One that is there and does not read
/// is an error.
pub(super) fn optional_unix_seconds<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<i64>, D::Error> {
    #[derive(Deserialize)]
    struct Time(#[serde(deserialize_with = "unix_seconds")] i64);
    Ok(Option::<Time>::deserialize(deserializer)?.map(|Time(time)| time))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(range: &str) -> Result<MarketOrder, serde_json::Error> {
        serde_json::from_str(&format!(
            r#"{{"duration":90,"is_buy_order":true,"issued":"2026-11-07T13:20:40Z",
            "location_id":60014434,"min_volume":1,"order_id":7465172992,"price":980000.0,
            "range":"{range}","system_id":30000007,"type_id":31045,"volume_remain":5,
            "volume_total":5}}"#
        ))
    }

    #[test]
    fn the_record_stays_56_bytes() {
        assert_eq!(std::mem::size_of::<MarketOrder>(), 56);
    }

    #[test]
    fn an_order_below_its_total_volume_is_partly_filled() {
        let json = |remain: i32| {
            format!(
                r#"{{"duration":365,"is_buy_order":true,"issued":"2026-11-07T13:20:40Z",
                "location_id":60014434,"min_volume":1,"order_id":1,"price":1.0,
                "range":"region","system_id":30000007,"type_id":1,"volume_remain":{remain},
                "volume_total":5}}"#
            )
        };
        let full: MarketOrder = serde_json::from_str(&json(5)).unwrap();
        let part: MarketOrder = serde_json::from_str(&json(4)).unwrap();
        assert!(!full.partly_filled && part.partly_filled);
    }

    #[test]
    fn an_order_is_an_npcs_when_it_lasts_over_90_days_and_its_owner_lists_its_type() {
        use crate::graph::tests::traded_world;
        let at = |buy: bool, duration: u16, type_id: i32, location_id: i64| MarketOrder {
            is_buy_order: buy,
            duration,
            type_id,
            location_id,
            ..order("region").unwrap()
        };
        // The owner of the station, 60,000,001, supplies type 1 and demands type 2.
        let statics = traded_world(&[(1, 0.9, 1)], &[], &[1], &[2]);
        let station = 60_000_001;
        assert!(
            at(false, 365, 1, station).is_npc_on(&statics, Side::Sell),
            "supply, sold"
        );
        assert!(
            at(true, 365, 2, station).is_npc_on(&statics, Side::Buy),
            "demand, bought"
        );
        assert!(
            at(false, 91, 1, station).is_npc_on(&statics, Side::Sell),
            "over 90 days"
        );
        assert!(
            !at(false, 90, 1, station).is_npc_on(&statics, Side::Sell),
            "90 days is a player's"
        );
        assert!(!at(true, 90, 2, station).is_npc_on(&statics, Side::Buy));
        assert!(
            !at(true, 365, 1, station).is_npc_on(&statics, Side::Buy),
            "supply on the buy side"
        );
        assert!(
            !at(false, 365, 2, station).is_npc_on(&statics, Side::Sell),
            "demand on the sell side"
        );
        assert!(
            !at(false, 365, 3, station).is_npc_on(&statics, Side::Sell),
            "a type it does not list"
        );
        assert!(
            !at(false, 365, 1, FIRST_STRUCTURE_ID + 1).is_npc_on(&statics, Side::Sell),
            "a structure"
        );
        assert!(
            !at(false, 365, 1, 60_000_999).is_npc_on(&statics, Side::Sell),
            "an unknown station"
        );
    }

    #[test]
    fn an_order_as_esi_sends_it_is_not_yet_taken_to_be_an_npcs() {
        assert!(!order("region").unwrap().npc);
    }

    #[test]
    fn an_order_is_read_from_esis_shape() {
        let order = order("region").unwrap();
        assert_eq!(order.issued, 1_794_057_640);
        assert_eq!(order.system_id, 30000007);
        assert_eq!(order.range, OrderRange::Region);
        assert!(!order.in_structure());
    }

    #[test]
    fn every_range_is_read() {
        let range = |text| order(text).unwrap().range;
        assert_eq!(range("station"), OrderRange::Station);
        assert_eq!(range("solarsystem"), OrderRange::SolarSystem);
        assert_eq!(range("1"), OrderRange::Jumps(1));
        assert_eq!(range("40"), OrderRange::Jumps(40));
        assert!(order("constellation").is_err());
    }

    #[test]
    fn a_structure_is_told_from_a_station() {
        let mut order = order("1").unwrap();
        order.location_id = 1_035_466_617_946;
        assert!(order.in_structure());
    }
}
