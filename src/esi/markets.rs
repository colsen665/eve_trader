//! Market orders and average prices, deserialized straight into compact records.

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
}

/// The longest a player's order lasts, in days. ESI lists buy orders of 365 days.
const LONGEST_PLAYER_ORDER: u16 = 90;

impl MarketOrder {
    /// Whether the order lasts longer than a player's can, so it is taken to be an NPC's. That such
    /// orders stay available is not verified in game (ADR 0020).
    pub fn is_long_lived(&self) -> bool {
        self.duration > LONGEST_PLAYER_ORDER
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

fn unix_seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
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
