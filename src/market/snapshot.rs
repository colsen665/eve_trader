//! The orders of a scan, grouped by type.

use crate::esi::contracts::{Contract, ContractItem};
use crate::esi::markets::{MarketOrder, Side};
use crate::static_data::StaticData;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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

impl RegionBook {
    /// Whether nothing of it could be fetched, so it says nothing about the market there.
    pub fn is_missing(&self) -> bool {
        self.failed.iter().any(|(number, _)| *number == 1)
    }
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
    /// When ESI took the orders of a type that a re-check fetched apart from its book.
    pub rechecked: BTreeMap<(i32, Side, i32), i64>,
    /// Open item exchanges whose items are known, by start location, in order of ID (ADR 0030).
    pub contracts: BTreeMap<i64, Vec<OpenContract>>,
    /// When ESI took each region's contracts.
    pub contracts_as_of: BTreeMap<i32, i64>,
    /// The characters' assets a scan read with Assets on, by station or structure (ADR 0037).
    pub assets: BTreeMap<i64, HeldAt>,
    /// The names of the characters whose assets were read, by ID, printable.
    pub characters: BTreeMap<u64, String>,
    pub left_out: LeftOut,
}

/// What the characters hold at one station or structure (ADR 0037).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldAt {
    /// Its system.
    pub system: i32,
    /// The units by character and type.
    pub units: BTreeMap<(u64, i32), u64>,
}

/// A public item exchange that anyone can accept and that asks for nothing, with its items (ADR
/// 0030).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenContract {
    pub contract: Contract,
    /// The system of its start location.
    pub system: i32,
    /// What it gives.
    pub items: Vec<ContractItem>,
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
    /// Contracts that ask for items in return, known only from their items (ADR 0030).
    pub contracts_asking: usize,
}

impl Snapshot {
    pub fn new(books: &[RegionBook], structures: bool, statics: &StaticData) -> Self {
        let mut snapshot = Self::default();
        snapshot.add(books, structures, statics);
        snapshot
    }

    /// Adds books that are not in it yet.
    pub fn add(&mut self, books: &[RegionBook], structures: bool, statics: &StaticData) {
        let mut seen: HashSet<(Side, i64)> = HashSet::new();
        for book in books {
            if let Some(as_of) = book.as_of {
                self.as_of.insert((book.region, book.side), as_of);
            }
            for order in &book.orders {
                if order.volume_remain > 0 && seen.insert((book.side, order.order_id)) {
                    self.admit(order, book.side, structures, statics);
                }
            }
        }
        self.sells
            .values_mut()
            .for_each(|orders| sort(orders, Side::Sell));
        self.buys
            .values_mut()
            .for_each(|orders| sort(orders, Side::Buy));
    }

    /// Puts an order with the others of its type, or counts it as left out.
    fn admit(&mut self, order: &MarketOrder, side: Side, structures: bool, statics: &StaticData) {
        if order.in_structure() && !structures {
            self.left_out.structures += 1;
        } else if statics.item(order.type_id).is_none() {
            self.left_out.of_unknown_types += 1;
            self.left_out.unknown_types.insert(order.type_id);
        } else {
            // The one place an order is classified: the search reads the flag (ADR 0029).
            let order = MarketOrder {
                npc: order.is_npc_on(statics, side),
                ..*order
            };
            self.side_mut(side)
                .entry(order.type_id)
                .or_default()
                .push(order);
        }
    }

    fn side_mut(&mut self, side: Side) -> &mut ByType {
        match side {
            Side::Sell => &mut self.sells,
            Side::Buy => &mut self.buys,
        }
    }

    /// Replaces the orders of one type in one region by `book`, which holds only those. What was
    /// left out is not counted again.
    pub fn replace_type(
        &mut self,
        book: &RegionBook,
        type_id: i32,
        structures: bool,
        statics: &StaticData,
    ) {
        let left_out = self.left_out.clone();
        let fresh: HashSet<i64> = book.orders.iter().map(|order| order.order_id).collect();
        let in_region = |order: &MarketOrder| {
            let system = statics.system(order.system_id);
            system.is_some_and(|system| system.region == book.region)
        };
        let orders = self.side_mut(book.side).entry(type_id).or_default();
        orders.retain(|order| !in_region(order) && !fresh.contains(&order.order_id));
        let mut seen = HashSet::new();
        for order in &book.orders {
            if order.volume_remain > 0 && order.type_id == type_id && seen.insert(order.order_id) {
                self.admit(order, book.side, structures, statics);
            }
        }
        self.left_out = left_out;
        let side = self.side_mut(book.side);
        if let Some(orders) = side.get_mut(&type_id) {
            sort(orders, book.side);
            if orders.is_empty() {
                side.remove(&type_id);
            }
        }
        if let Some(as_of) = book.as_of {
            self.rechecked
                .insert((book.region, book.side, type_id), as_of);
        }
    }

    /// Replaces one side of a region by `book`, which holds all of it. A type that a re-check took
    /// after the book keeps those orders. What was left out is not counted again.
    pub fn replace_book(&mut self, book: &RegionBook, structures: bool, statics: &StaticData) {
        let key = (book.region, book.side);
        let newer: HashSet<i32> = self
            .rechecked
            .iter()
            .filter(|((region, side, _), at)| (*region, *side) == key && Some(**at) > book.as_of)
            .map(|((_, _, type_id), _)| *type_id)
            .collect();
        let left_out = self.left_out.clone();
        let fresh: HashSet<i64> = book.orders.iter().map(|order| order.order_id).collect();
        let in_region = |order: &MarketOrder| {
            let system = statics.system(order.system_id);
            system.is_some_and(|system| system.region == book.region)
        };
        let side = self.side_mut(book.side);
        for (type_id, orders) in side.iter_mut() {
            if !newer.contains(type_id) {
                orders.retain(|order| !in_region(order) && !fresh.contains(&order.order_id));
            }
        }
        let mut seen = HashSet::new();
        for order in &book.orders {
            if order.volume_remain > 0
                && !newer.contains(&order.type_id)
                && seen.insert(order.order_id)
            {
                self.admit(order, book.side, structures, statics);
            }
        }
        self.left_out = left_out;
        let side = self.side_mut(book.side);
        side.retain(|_, orders| !orders.is_empty());
        side.values_mut().for_each(|orders| sort(orders, book.side));
        self.rechecked.retain(|&(region, side, type_id), _| {
            (region, side) != key || newer.contains(&type_id)
        });
        if let Some(as_of) = book.as_of {
            self.as_of.insert(key, as_of);
        }
    }

    /// The system of every player structure with orders. ESI gives a contract's start location
    /// without its system, and a structure's system is not known without a login otherwise.
    pub fn structure_systems(&self) -> HashMap<i64, i32> {
        let orders = self.sells.values().chain(self.buys.values()).flatten();
        orders
            .filter(|order| order.in_structure())
            .map(|order| (order.location_id, order.system_id))
            .collect()
    }

    /// Adds contracts with their items, each at the system of its start location. Only an item
    /// exchange that anyone can accept is taken, and not one that asks for any item in return,
    /// which is counted. A contract already here is not added again.
    pub fn add_contracts(&mut self, contracts: impl IntoIterator<Item = OpenContract>) {
        let mut added = BTreeSet::new();
        for open in contracts {
            let contract = &open.contract;
            let Some(location) = contract.start_location_id else {
                continue;
            };
            if !contract.is_open_item_exchange() {
                continue;
            }
            if open.items.iter().any(|item| !item.is_included) {
                self.left_out.contracts_asking += 1;
                continue;
            }
            self.contracts.entry(location).or_default().push(open);
            added.insert(location);
        }
        // Sorted once, as an insert into the middle of each list would move it whole; the sort
        // is stable, so of two with one ID the one here first is kept.
        for location in added {
            let here = self.contracts.get_mut(&location).expect("added here");
            here.sort_by_key(|held| held.contract.contract_id);
            here.dedup_by_key(|held| held.contract.contract_id);
        }
    }

    /// Leaves out the contracts at `location` that a new listing of their region no longer has,
    /// as a re-check does (ADR 0030). A listing with a page that failed changes nothing, and says
    /// why.
    pub fn keep_listed(
        &mut self,
        listing: &crate::market::contracts::RegionContracts,
        location: i64,
    ) -> Result<(), String> {
        if let Some((_, error)) = listing.failed.first() {
            return Err(format!(
                "The contracts of region {} could not be listed again: {error}",
                listing.region
            ));
        }
        let ids: HashSet<i64> = listing.contracts.iter().map(|c| c.contract_id).collect();
        if let Some(here) = self.contracts.get_mut(&location) {
            here.retain(|open| ids.contains(&open.contract.contract_id));
        }
        if let Some(as_of) = listing.as_of {
            self.contracts_as_of.insert(listing.region, as_of);
        }
        Ok(())
    }

    /// How many contracts are here.
    pub fn contract_count(&self) -> usize {
        self.contracts.values().map(Vec::len).sum()
    }

    /// When ESI took the orders of a type in one book.
    pub fn taken(&self, region: i32, side: Side, type_id: i32) -> Option<i64> {
        let rechecked = self.rechecked.get(&(region, side, type_id));
        rechecked
            .or_else(|| self.as_of.get(&(region, side)))
            .copied()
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

/// Sell orders by place and then cheapest first, and buy orders highest first.
fn sort(orders: &mut [MarketOrder], side: Side) {
    match side {
        Side::Sell => orders.sort_unstable_by(|a, b| {
            (a.location_id, a.price)
                .partial_cmp(&(b.location_id, b.price))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.order_id.cmp(&b.order_id))
        }),
        Side::Buy => orders.sort_unstable_by(|a, b| {
            b.price
                .total_cmp(&a.price)
                .then(a.order_id.cmp(&b.order_id))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::markets::{FIRST_STRUCTURE_ID, OrderRange};
    use crate::graph::tests::{traded_world, world};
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
    fn an_order_is_classified_as_an_npcs_once_when_it_enters_the_snapshot() {
        // The owner of every station supplies type 1 and demands type 2.
        let statics = traded_world(&[(1, 0.9, 1)], &[], &[1], &[2]);
        let long = |id, type_id, duration| MarketOrder {
            duration,
            ..with(id, type_id, 60_000_001, 5.0)
        };
        let sells = vec![long(1, 1, 365), long(2, 1, 90), long(3, 2, 365)];
        let buys = vec![long(4, 2, 365), long(5, 2, 90), long(6, 1, 365)];
        let books = [book(Side::Sell, sells), book(Side::Buy, buys)];
        let mut snapshot = Snapshot::new(&books, false, &statics);
        let npcs = |snapshot: &Snapshot| {
            let of = |orders: &ByType| -> Vec<i64> {
                let found = orders.values().flatten().filter(|order| order.npc);
                found.map(|order| order.order_id).collect()
            };
            (of(&snapshot.sells), of(&snapshot.buys))
        };
        assert_eq!(npcs(&snapshot), (vec![1], vec![4]));
        // A re-check puts the orders of a type in again, and they are classified too.
        let again = [long(7, 2, 365), long(8, 2, 30)];
        let mut fresh = book(Side::Buy, again.to_vec());
        fresh.as_of = Some(50);
        snapshot.replace_type(&fresh, 2, false, &statics);
        assert_eq!(npcs(&snapshot), (vec![1], vec![7]));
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

    /// Type 1 on both sides of regions 1 and 2, which are systems 1 and 2, and type 2 in region 1.
    fn two_regions() -> (Snapshot, StaticData) {
        let statics = world(&[(1, 0.9, 1), (2, 0.9, 2)], &[]);
        let at = |id, type_id, system, price| MarketOrder {
            system_id: system,
            ..with(id, type_id, 60_000_000 + i64::from(system), price)
        };
        let book = |region, side, orders| RegionBook {
            region,
            ..book(side, orders)
        };
        let books = [
            book(1, Side::Sell, vec![at(1, 1, 1, 5.0), at(2, 2, 1, 5.0)]),
            book(2, Side::Sell, vec![at(3, 1, 2, 5.0)]),
            book(1, Side::Buy, vec![at(4, 1, 1, 4.0)]),
        ];
        (Snapshot::new(&books, false, &statics), statics)
    }

    fn ids(orders: Option<&Vec<MarketOrder>>) -> Vec<i64> {
        orders.map_or(Vec::new(), |orders| {
            orders.iter().map(|order| order.order_id).collect()
        })
    }

    #[test]
    fn a_type_is_replaced_in_its_own_region_and_side_only() {
        let (mut snapshot, statics) = two_regions();
        let mut fresh = book(
            Side::Sell,
            vec![with(9, 1, 60_000_001, 7.0), with(8, 1, 60_000_001, 6.0)],
        );
        fresh.as_of = Some(50);
        let before = snapshot.left_out.clone();
        snapshot.replace_type(&fresh, 1, false, &statics);
        assert_eq!(
            ids(snapshot.sells.get(&1)),
            [8, 9, 3],
            "sorted, and 1 is gone"
        );
        assert_eq!(ids(snapshot.sells.get(&2)), [2]);
        assert_eq!(ids(snapshot.buys.get(&1)), [4]);
        assert_eq!(snapshot.left_out, before);
        assert_eq!(snapshot.taken(1, Side::Sell, 1), Some(50));
        assert_eq!(snapshot.taken(1, Side::Sell, 2), Some(5));
        assert_eq!(snapshot.taken(2, Side::Sell, 1), Some(5));
        assert_eq!(snapshot.taken(1, Side::Buy, 1), Some(5));
        assert_eq!(snapshot.taken(7, Side::Buy, 1), None);
    }

    #[test]
    fn a_type_with_no_orders_left_is_gone() {
        let (mut snapshot, statics) = two_regions();
        let mut fresh = book(Side::Buy, Vec::new());
        fresh.as_of = Some(50);
        snapshot.replace_type(&fresh, 1, false, &statics);
        assert!(!snapshot.buys.contains_key(&1));
        assert_eq!(snapshot.taken(1, Side::Buy, 1), Some(50), "that is known");
    }

    #[test]
    fn what_cannot_take_part_is_not_put_in_by_a_replacement() {
        let (mut snapshot, statics) = two_regions();
        let mut empty = with(5, 1, 60_000_001, 1.0);
        empty.volume_remain = 0;
        let orders = vec![
            empty,
            with(6, 1, FIRST_STRUCTURE_ID, 1.0),
            with(7, 2, 60_000_001, 1.0),
            with(8, 1, 60_000_001, 1.0),
            with(8, 1, 60_000_001, 1.0),
        ];
        snapshot.replace_type(&book(Side::Sell, orders.clone()), 1, false, &statics);
        assert_eq!(ids(snapshot.sells.get(&1)), [8, 3]);
        assert_eq!(ids(snapshot.sells.get(&2)), [2]);
        assert_eq!(snapshot.left_out, LeftOut::default());
        snapshot.replace_type(&book(Side::Sell, orders), 1, true, &statics);
        assert_eq!(ids(snapshot.sells.get(&1)), [8, 3, 6]);
    }

    #[test]
    fn an_order_that_moved_to_the_replaced_region_is_not_there_twice() {
        let (mut snapshot, statics) = two_regions();
        // An order of a system the static data does not know is in no region.
        let lost = MarketOrder {
            system_id: 99,
            ..with(6, 1, 60_000_001, 5.0)
        };
        snapshot.sells.get_mut(&1).unwrap().push(lost);
        snapshot.replace_type(&book(Side::Sell, vec![lost]), 1, false, &statics);
        assert_eq!(ids(snapshot.sells.get(&1)), [6, 3]);
    }

    #[test]
    fn a_whole_book_keeps_only_what_was_re_checked_after_it() {
        let (mut snapshot, statics) = two_regions();
        let mut fresh = book(Side::Sell, vec![with(9, 1, 60_000_001, 7.0)]);
        fresh.as_of = Some(50);
        snapshot.replace_type(&fresh, 1, false, &statics);
        let mut later = book(Side::Sell, vec![with(8, 2, 60_000_001, 6.0)]);
        later.as_of = Some(60);
        snapshot.replace_type(&later, 2, false, &statics);
        // A book as old as the re-check of type 1, and older than that of type 2.
        let mut whole = book(
            Side::Sell,
            vec![with(11, 1, 60_000_001, 3.0), with(12, 2, 60_000_001, 3.0)],
        );
        whole.as_of = Some(50);
        snapshot.replace_book(&whole, false, &statics);
        assert_eq!(ids(snapshot.sells.get(&1)), [11, 3], "region 2 stays");
        assert_eq!(ids(snapshot.sells.get(&2)), [8]);
        assert_eq!(
            snapshot.rechecked.keys().copied().collect::<Vec<_>>(),
            [(1, Side::Sell, 2)]
        );
        assert_eq!(snapshot.taken(1, Side::Sell, 1), Some(50));
        assert_eq!(snapshot.taken(1, Side::Sell, 2), Some(60));
        assert_eq!(snapshot.as_of[&(1, Side::Sell)], 50);
    }

    #[test]
    fn an_order_that_moved_into_a_whole_book_is_not_there_twice() {
        let (mut snapshot, statics) = two_regions();
        let lost = MarketOrder {
            system_id: 99,
            ..with(6, 1, 60_000_001, 5.0)
        };
        snapshot.sells.get_mut(&1).unwrap().push(lost);
        snapshot.replace_book(&book(Side::Sell, vec![lost]), false, &statics);
        assert_eq!(ids(snapshot.sells.get(&1)), [6, 3]);
        assert_eq!(ids(snapshot.sells.get(&2)), Vec::<i64>::new(), "gone");
    }

    #[test]
    fn added_books_are_sorted_in_with_the_others() {
        let (mut snapshot, statics) = two_regions();
        let high = MarketOrder {
            system_id: 2,
            ..with(7, 1, 60_000_002, 9.0)
        };
        let mut added = book(Side::Buy, vec![high]);
        (added.region, added.as_of) = (2, Some(60));
        snapshot.add(&[added], false, &statics);
        assert_eq!(ids(snapshot.buys.get(&1)), [7, 4], "highest first");
        assert_eq!(snapshot.taken(2, Side::Buy, 1), Some(60));
        assert_eq!(snapshot.taken(1, Side::Buy, 1), Some(5));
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
