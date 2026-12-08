//! Where a buy order can be filled (ADR 0009 and 0010).

use crate::esi::markets::{FIRST_STRUCTURE_ID, MarketOrder, OrderRange};
use crate::graph::Graph;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// The widest range in jumps an order can have.
const WIDEST: u16 = 40;

/// Systems by distance, nearest first.
type Near = Arc<Vec<(u16, usize)>>;

/// Which systems buy orders reach. Distances are found once per origin and kept.
pub struct Reach {
    graph: Arc<Graph>,
    /// For each region, its systems by number.
    regions: HashMap<i32, Vec<usize>>,
    /// For each origin, the systems of its region by distance, nearest first.
    near: RwLock<HashMap<usize, Near>>,
}

impl Reach {
    pub fn new(graph: Arc<Graph>) -> Self {
        let mut regions: HashMap<i32, Vec<usize>> = HashMap::new();
        for number in 0..graph.len() {
            regions
                .entry(graph.region(number))
                .or_default()
                .push(number);
        }
        Self {
            graph,
            regions,
            near: RwLock::default(),
        }
    }

    /// Calls `visit` with every system where the order can be filled at an NPC station or, for an
    /// order in a structure, at that structure. Range is the gate distance on the whole graph, to
    /// systems of the order's own region.
    pub fn for_each_system(&self, order: &MarketOrder, mut visit: impl FnMut(usize)) {
        let Some(origin) = self.graph.number(order.system_id) else {
            return;
        };
        match order.range {
            OrderRange::Station | OrderRange::SolarSystem => visit(origin),
            OrderRange::Region => {
                let region = self.graph.region(origin);
                self.regions[&region]
                    .iter()
                    .for_each(|&number| visit(number));
            }
            OrderRange::Jumps(jumps) => {
                let near = self.near(origin);
                near.iter()
                    .take_while(|(distance, _)| *distance <= u16::from(jumps))
                    .for_each(|&(_, number)| visit(number));
            }
        }
    }

    /// Whether the order reaches a system, by the same rules as [`for_each_system`].
    ///
    /// [`for_each_system`]: Self::for_each_system
    pub fn reaches(&self, order: &MarketOrder, number: usize) -> bool {
        let Some(origin) = self.graph.number(order.system_id) else {
            return false;
        };
        match order.range {
            OrderRange::Station | OrderRange::SolarSystem => origin == number,
            OrderRange::Region => self.graph.region(origin) == self.graph.region(number),
            OrderRange::Jumps(jumps) => {
                origin == number
                    || (self.graph.region(origin) == self.graph.region(number)
                        && self
                            .near(origin)
                            .iter()
                            .take_while(|(distance, _)| *distance <= u16::from(jumps))
                            .any(|&(_, near)| near == number))
            }
        }
    }

    /// Whether the order can be filled at `location`, a place in a system the order reaches.
    ///
    /// A place fills its own orders. An NPC station also fills every order whose range covers its
    /// system. A structure does not: whether it would is not known, so nothing is promised there.
    pub fn fills_at(order: &MarketOrder, location: i64) -> bool {
        if order.location_id == location {
            return true;
        }
        location < FIRST_STRUCTURE_ID && !Self::is_filled_only_there(order)
    }

    /// Whether the order can be filled at its own place alone. Any other can be filled at every NPC
    /// station of the systems it reaches.
    pub fn is_filled_only_there(order: &MarketOrder) -> bool {
        order.range == OrderRange::Station
    }

    fn near(&self, origin: usize) -> Near {
        if let Some(near) = self.near.read().unwrap().get(&origin) {
            return near.clone();
        }
        let distances = self.graph.gate_distances(origin, WIDEST);
        let mut near: Vec<(u16, usize)> = self.regions[&self.graph.region(origin)]
            .iter()
            .map(|&number| (distances[number], number))
            .filter(|(distance, _)| *distance <= WIDEST)
            .collect();
        near.sort_unstable();
        let near = Arc::new(near);
        self.near.write().unwrap().insert(origin, near.clone());
        near
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::graph::tests::world;

    pub(crate) fn order(system: i32, range: OrderRange) -> MarketOrder {
        MarketOrder {
            order_id: 1,
            location_id: 60_000_000 + i64::from(system),
            price: 100.0,
            issued: 0,
            type_id: 1,
            system_id: system,
            volume_remain: 10,
            min_volume: 1,
            duration: 90,
            range,
            is_buy_order: true,
            partly_filled: false,
            npc: false,
        }
    }

    /// Region 1 is 1 - 2 - 3, and region 2 is 4, which also joins 1 and 5. 5 is in region 1, so
    /// 1 to 5 is two jumps by way of region 2.
    fn reach() -> Reach {
        Reach::new(Arc::new(Graph::new(&world(
            &[
                (1, 0.9, 1),
                (2, 0.2, 1),
                (3, 0.9, 1),
                (4, 0.9, 2),
                (5, 0.9, 1),
            ],
            &[(1, 2), (2, 3), (1, 4), (4, 5)],
        ))))
    }

    fn systems(order: MarketOrder) -> Vec<i32> {
        let reach = reach();
        let mut found = Vec::new();
        reach.for_each_system(&order, |number| found.push(reach.graph.id(number)));
        found.sort_unstable();
        found
    }

    #[test]
    fn a_station_or_system_range_stays_in_its_system() {
        assert_eq!(systems(order(1, OrderRange::Station)), [1]);
        assert_eq!(systems(order(1, OrderRange::SolarSystem)), [1]);
    }

    #[test]
    fn a_jump_range_is_gate_distance_whatever_the_security() {
        assert_eq!(systems(order(1, OrderRange::Jumps(1))), [1, 2]);
        assert_eq!(
            systems(order(3, OrderRange::Jumps(2))),
            [1, 2, 3],
            "through low security 2"
        );
    }

    #[test]
    fn a_range_counts_jumps_through_another_region_but_does_not_reach_it() {
        assert_eq!(systems(order(1, OrderRange::Jumps(2))), [1, 2, 3, 5]);
    }

    #[test]
    fn a_region_range_is_the_whole_region() {
        assert_eq!(systems(order(5, OrderRange::Region)), [1, 2, 3, 5]);
    }

    #[test]
    fn an_unknown_system_reaches_nothing() {
        assert!(systems(order(99, OrderRange::Region)).is_empty());
    }

    #[test]
    fn a_station_order_is_filled_only_where_it_is() {
        let station = order(1, OrderRange::Station);
        assert!(Reach::fills_at(&station, 60_000_001));
        assert!(!Reach::fills_at(&station, 60_000_777));
        assert!(Reach::fills_at(
            &order(1, OrderRange::SolarSystem),
            60_000_777
        ));
    }

    #[test]
    fn a_structure_fills_only_its_own_orders() {
        let structure = FIRST_STRUCTURE_ID + 5;
        let ranged = order(1, OrderRange::Region);
        assert!(!Reach::fills_at(&ranged, structure));
        let own = MarketOrder {
            location_id: structure,
            ..ranged
        };
        assert!(Reach::fills_at(&own, structure));
        assert!(
            Reach::fills_at(&own, 60_000_001),
            "and at stations in its range"
        );
    }

    #[test]
    fn asking_about_one_system_agrees_with_listing_them() {
        let reach = reach();
        let ranges = [
            OrderRange::Station,
            OrderRange::SolarSystem,
            OrderRange::Jumps(0),
            OrderRange::Jumps(1),
            OrderRange::Jumps(2),
            OrderRange::Region,
        ];
        for system in 1..=5 {
            for range in ranges {
                let order = order(system, range);
                let mut listed = Vec::new();
                reach.for_each_system(&order, |number| listed.push(number));
                for number in 0..reach.graph.len() {
                    let expected = listed.contains(&number);
                    assert_eq!(
                        reach.reaches(&order, number),
                        expected,
                        "{system} {range:?}"
                    );
                }
            }
        }
    }
}
