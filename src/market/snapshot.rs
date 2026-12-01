//! The orders of a scan, grouped by type.

use crate::esi::markets::{MarketOrder, Side};
use crate::static_data::StaticData;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// One side of one region's orders, as downloaded.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionBook {
    pub region: i32,
    pub side: Side,
    pub orders: Vec<MarketOrder>,
    /// When ESI took the oldest of the pages, in unix seconds.
    pub as_of: Option<i64>,
    /// How many pages ESI said there are.
    pub pages: u32,
    /// The pages that could not be fetched, with why. Page 1 alone means nothing was.
    pub failed: Vec<(u32, String)>,
    /// Whether the pages are from different snapshots, even after fetching the older ones again.
    pub mixed: bool,
}

/// Orders of one side by type.
pub type ByType = BTreeMap<i32, Vec<MarketOrder>>;

/// A scan's orders, without those that cannot take part in any haul.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Each type's sell orders, by place and then cheapest first.
    pub sells: ByType,
    /// Each type's buy orders, highest price first.
    pub buys: ByType,
    /// When ESI took each book.
    pub as_of: BTreeMap<(i32, Side), i64>,
    pub left_out: LeftOut,
}

/// How many orders were left out, and why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// In player structures, which were not asked for.
    pub structures: usize,
    /// Of types the static data does not list. They are unpublished, off the market, or newer than
    /// the static data.
    pub unknown_types: BTreeSet<i32>,
    pub of_unknown_types: usize,
}

impl Snapshot {
    pub fn new(books: &[RegionBook], structures: bool, statics: &StaticData) -> Self {
        let mut snapshot = Self::default();
        let mut seen: HashSet<(Side, i64)> = HashSet::new();
        for book in books {
            if let Some(as_of) = book.as_of {
                snapshot.as_of.insert((book.region, book.side), as_of);
            }
            for order in &book.orders {
                if order.volume_remain <= 0 || !seen.insert((book.side, order.order_id)) {
                    continue;
                }
                if order.in_structure() && !structures {
                    snapshot.left_out.structures += 1;
                } else if statics.item(order.type_id).is_none() {
                    snapshot.left_out.of_unknown_types += 1;
                    snapshot.left_out.unknown_types.insert(order.type_id);
                } else {
                    let side = match book.side {
                        Side::Sell => &mut snapshot.sells,
                        Side::Buy => &mut snapshot.buys,
                    };
                    side.entry(order.type_id).or_default().push(*order);
                }
            }
        }
        for orders in snapshot.sells.values_mut() {
            orders.sort_unstable_by(|a, b| {
                (a.location_id, a.price)
                    .partial_cmp(&(b.location_id, b.price))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.order_id.cmp(&b.order_id))
            });
        }
        for orders in snapshot.buys.values_mut() {
            orders.sort_unstable_by(|a, b| {
                b.price
                    .total_cmp(&a.price)
                    .then(a.order_id.cmp(&b.order_id))
            });
        }
        snapshot
    }

    pub fn counts(&self) -> (usize, usize) {
        let count = |side: &ByType| side.values().map(Vec::len).sum();
        (count(&self.sells), count(&self.buys))
    }

    /// How many types have both a sell and a buy order.
    pub fn types_on_both_sides(&self) -> usize {
        self.sells
            .keys()
            .filter(|id| self.buys.contains_key(id))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::markets::{FIRST_STRUCTURE_ID, OrderRange};
    use crate::graph::tests::world;
    use crate::market::reach::tests::order;

    fn with(id: i64, type_id: i32, location_id: i64, price: f64) -> MarketOrder {
        MarketOrder {
            order_id: id,
            type_id,
            location_id,
            price,
            ..order(1, OrderRange::Region)
        }
    }

    fn book(side: Side, orders: Vec<MarketOrder>) -> RegionBook {
        RegionBook {
            region: 1,
            side,
            orders,
            as_of: Some(5),
            pages: 1,
            failed: Vec::new(),
            mixed: false,
        }
    }

    fn snapshot(books: &[RegionBook], structures: bool) -> Snapshot {
        Snapshot::new(books, structures, &world(&[(1, 0.9, 1)], &[]))
    }

    #[test]
    fn sells_are_by_place_then_price_and_buys_by_price() {
        let orders = vec![with(1, 1, 7, 9.0), with(2, 1, 6, 5.0), with(3, 1, 6, 4.0)];
        let snapshot = snapshot(
            &[book(Side::Sell, orders.clone()), book(Side::Buy, orders)],
            false,
        );
        let ids = |side: &ByType| side[&1].iter().map(|o| o.order_id).collect::<Vec<_>>();
        assert_eq!(ids(&snapshot.sells), [3, 2, 1]);
        assert_eq!(ids(&snapshot.buys), [1, 2, 3]);
        assert_eq!(snapshot.as_of[&(1, Side::Buy)], 5);
        assert_eq!(snapshot.types_on_both_sides(), 1);
    }

    #[test]
    fn an_order_listed_twice_counts_once() {
        // Orders move between pages when the data changes partway through.
        let books = [book(
            Side::Buy,
            vec![with(1, 1, 6, 5.0), with(1, 1, 6, 5.0)],
        )];
        assert_eq!(snapshot(&books, false).counts(), (0, 1));
    }

    #[test]
    fn what_is_left_out_is_counted() {
        let mut empty = with(3, 1, 6, 5.0);
        empty.volume_remain = 0;
        let books = [book(
            Side::Sell,
            vec![
                with(1, 1, FIRST_STRUCTURE_ID, 5.0),
                with(2, 777, 6, 5.0),
                empty,
            ],
        )];
        let without = snapshot(&books, false);
        assert_eq!(without.counts(), (0, 0));
        assert_eq!(without.left_out.structures, 1);
        assert_eq!(without.left_out.of_unknown_types, 1);
        assert_eq!(without.left_out.unknown_types, BTreeSet::from([777]));
        assert_eq!(snapshot(&books, true).counts(), (1, 0));
    }
}
