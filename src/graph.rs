//! The stargate graph, with systems numbered so distances are plain arrays.

use crate::static_data::{SecurityFilter, StaticData};
use std::collections::{HashMap, VecDeque};

/// Travel between Zarzakh's gates is restricted, so it is never used as transit (ADR 0008).
const ZARZAKH: i32 = 30100000;

/// The distance of a system that cannot be reached.
pub const UNREACHABLE: u16 = u16::MAX;

#[derive(Debug, Clone, Default)]
pub struct Graph {
    ids: Vec<i32>,
    numbers: HashMap<i32, usize>,
    neighbours: Vec<Vec<usize>>,
    security: Vec<i32>,
    regions: Vec<i32>,
}

impl Graph {
    pub fn new(statics: &StaticData) -> Self {
        let mut systems: Vec<_> = statics.systems().collect();
        systems.sort_unstable_by_key(|system| system.id);
        let numbers: HashMap<i32, usize> = systems
            .iter()
            .enumerate()
            .map(|(number, system)| (system.id, number))
            .collect();
        Self {
            neighbours: systems
                .iter()
                .map(|system| {
                    system
                        .neighbours
                        .iter()
                        .filter_map(|id| numbers.get(id).copied())
                        .collect()
                })
                .collect(),
            security: systems.iter().map(|system| system.security).collect(),
            regions: systems.iter().map(|system| system.region).collect(),
            ids: systems.iter().map(|system| system.id).collect(),
            numbers,
        }
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn number(&self, system_id: i32) -> Option<usize> {
        self.numbers.get(&system_id).copied()
    }

    pub fn id(&self, number: usize) -> i32 {
        self.ids[number]
    }

    pub fn region(&self, number: usize) -> i32 {
        self.regions[number]
    }

    pub fn security(&self, number: usize) -> i32 {
        self.security[number]
    }

    /// The fewest jumps from any of `starts` to every system, passing only through systems that
    /// `through` accepts. The filter is on the systems between the ends: a start or an end may be
    /// one it refuses. Distances above `limit` are not looked for.
    pub fn distances(&self, starts: &[usize], through: SecurityFilter, limit: u16) -> Vec<u16> {
        self.search(starts, limit, |number| {
            through.matches(self.security[number]) && self.ids[number] != ZARZAKH
        })
    }

    /// The gate distance from one system to every other, whatever lies between.
    pub fn gate_distances(&self, start: usize, limit: u16) -> Vec<u16> {
        self.search(&[start], limit, |_| true)
    }

    /// A route with the fewest jumps, both ends included, or `None` without one. Of those, one whose
    /// lowest security between the ends is the highest.
    pub fn route(&self, from: usize, to: usize, through: SecurityFilter) -> Option<Vec<usize>> {
        let distances = self.distances(&[from], through, UNREACHABLE);
        if distances[to] == UNREACHABLE {
            return None;
        }
        // Layer by layer, the way to each system whose lowest security so far is the highest.
        let mut best: HashMap<usize, (i32, usize)> = HashMap::from([(from, (i32::MAX, from))]);
        let mut layer = vec![from];
        for distance in 0..distances[to] {
            let mut next: HashMap<usize, (i32, usize)> = HashMap::new();
            for &number in &layer {
                let passable = number == from
                    || (through.matches(self.security[number]) && self.ids[number] != ZARZAKH);
                if !passable {
                    continue;
                }
                let lowest = match number == from {
                    true => i32::MAX,
                    false => best[&number].0.min(self.security[number]),
                };
                for &neighbour in &self.neighbours[number] {
                    if distances[neighbour] != distance + 1 {
                        continue;
                    }
                    let better = next
                        .get(&neighbour)
                        .is_none_or(|(other, _)| lowest > *other);
                    if better {
                        next.insert(neighbour, (lowest, number));
                    }
                }
            }
            layer = next.keys().copied().collect();
            layer.sort_unstable();
            best.extend(next);
        }
        let mut route = vec![to];
        while let Some(&last) = route.last()
            && last != from
        {
            route.push(best[&last].1);
        }
        route.reverse();
        Some(route)
    }

    /// The lowest security on a route, its ends included.
    pub fn lowest_security(&self, route: &[usize]) -> Option<i32> {
        route.iter().map(|&number| self.security[number]).min()
    }

    fn search(&self, starts: &[usize], limit: u16, through: impl Fn(usize) -> bool) -> Vec<u16> {
        let mut distances = vec![UNREACHABLE; self.ids.len()];
        let mut queue = VecDeque::with_capacity(starts.len());
        for &start in starts {
            if distances[start] != 0 {
                distances[start] = 0;
                queue.push_back(start);
            }
        }
        while let Some(number) = queue.pop_front() {
            let distance = distances[number];
            if distance >= limit || (distance > 0 && !through(number)) {
                continue;
            }
            for &next in &self.neighbours[number] {
                if distances[next] == UNREACHABLE {
                    distances[next] = distance + 1;
                    queue.push_back(next);
                }
            }
        }
        distances
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const ANY: SecurityFilter = SecurityFilter::at_least(-10);
    pub(crate) const HIGH: SecurityFilter = SecurityFilter::at_least(5);

    /// Static data from (id, security, region) and connections. Each system has one NPC station,
    /// numbered 60,000,000 plus its ID.
    pub(crate) fn world(systems: &[(i32, f64, i32)], gates: &[(i32, i32)]) -> StaticData {
        crowded_world(systems, gates, 1)
    }

    /// The same with several NPC stations in each system, each numbered 1000 above the one before.
    pub(crate) fn crowded_world(
        systems: &[(i32, f64, i32)],
        gates: &[(i32, i32)],
        stations: i64,
    ) -> StaticData {
        named_world(systems, gates, stations, &[])
    }

    /// The same with the systems in `names` called what they say instead of `S` and their ID.
    pub(crate) fn named_world(
        systems: &[(i32, f64, i32)],
        gates: &[(i32, i32)],
        stations: i64,
        names: &[(i32, &str)],
    ) -> StaticData {
        built_world(systems, gates, stations, names, &[], &[])
    }

    /// `world`, where the corporation that owns every station supplies the types `supply` and
    /// demands the types `demand`, which is what makes a long-lived order an NPC's (ADR 0029).
    pub(crate) fn traded_world(
        systems: &[(i32, f64, i32)],
        gates: &[(i32, i32)],
        supply: &[i32],
        demand: &[i32],
    ) -> StaticData {
        built_world(systems, gates, 1, &[], supply, demand)
    }

    /// `crowded_world` with the trades of `traded_world`.
    pub(crate) fn crowded_traded_world(
        systems: &[(i32, f64, i32)],
        gates: &[(i32, i32)],
        stations: i64,
        supply: &[i32],
        demand: &[i32],
    ) -> StaticData {
        built_world(systems, gates, stations, &[], supply, demand)
    }

    fn built_world(
        systems: &[(i32, f64, i32)],
        gates: &[(i32, i32)],
        stations: i64,
        names: &[(i32, &str)],
        supply: &[i32],
        demand: &[i32],
    ) -> StaticData {
        let name = |id: i32| match names.iter().find(|(named, _)| *named == id) {
            Some((_, name)) => name.to_string(),
            None => format!("S{id}"),
        };
        let station = |id: i32, number: i64| 60_000_000 + i64::from(id) + 1000 * number;
        let systems_json: Vec<_> = systems
            .iter()
            .map(|(id, security, region)| serde_json::json!([id, name(*id), security, region]))
            .collect();
        let regions: std::collections::BTreeSet<i32> = systems.iter().map(|s| s.2).collect();
        let regions: Vec<_> = regions
            .iter()
            .map(|id| serde_json::json!([id, format!("R{id}")]))
            .collect();
        let gates: Vec<(i32, i32)> = gates.iter().flat_map(|&(a, b)| [(a, b), (b, a)]).collect();
        let stations: Vec<_> = systems
            .iter()
            .flat_map(|s| (0..stations).map(move |number| (station(s.0, number), s.0, 1_000_000)))
            .collect();
        // Types 3, 4 and 5 are a T3 cruiser, a ship and a rig, which only a contract's assembled
        // items tell from the rest (ADR 0030).
        let kind = |id: i32| match id {
            3 => "strategic_cruiser",
            4 => "ship",
            5 => "rig",
            _ => "other",
        };
        let types: Vec<_> = (1..=9)
            .map(|id| {
                let name = format!("T{id}");
                serde_json::json!({"id": id, "name": name, "volume": 1.0, "kind": kind(id)})
            })
            .collect();
        StaticData::from_json(&serde_json::json!({
            "version": 2, "regions": regions, "systems": systems_json, "gates": gates,
            "stations": stations, "types": types, "trades": [[1_000_000, supply, demand]],
        }))
    }

    /// From 1 to 3 there is a long safe way, 1 - 2 - 5 - 3, and a short one through low security,
    /// 1 - 4 - 3. 6 has no gates.
    fn detour() -> Graph {
        Graph::new(&world(
            &[
                (1, 0.9, 1),
                (2, 0.8, 1),
                (3, 0.7, 1),
                (4, 0.3, 1),
                (5, 0.45, 1),
                (6, 0.9, 1),
            ],
            &[(1, 2), (2, 5), (5, 3), (1, 4), (4, 3)],
        ))
    }

    fn distance(graph: &Graph, from: i32, to: i32, through: SecurityFilter) -> u16 {
        let from = graph.number(from).unwrap();
        graph.distances(&[from], through, UNREACHABLE)[graph.number(to).unwrap()]
    }

    #[test]
    fn the_floor_decides_the_way() {
        let graph = detour();
        assert_eq!(distance(&graph, 1, 3, ANY), 2);
        assert_eq!(
            distance(&graph, 1, 3, HIGH),
            3,
            "0.45 is displayed as 0.5 and passes"
        );
        assert_eq!(distance(&graph, 1, 6, ANY), UNREACHABLE);
    }

    #[test]
    fn the_ends_are_exempt_from_the_floor() {
        let graph = detour();
        assert_eq!(distance(&graph, 1, 4, HIGH), 1, "into low security");
        assert_eq!(distance(&graph, 4, 3, HIGH), 1, "and out of it");
        assert_eq!(distance(&graph, 4, 5, HIGH), 2);
    }

    #[test]
    fn a_limit_stops_the_search() {
        let graph = detour();
        let from = graph.number(1).unwrap();
        let to = graph.number(3).unwrap();
        assert_eq!(graph.distances(&[from], HIGH, 2)[to], UNREACHABLE);
        assert_eq!(graph.distances(&[from], HIGH, 3)[to], 3);
    }

    #[test]
    fn several_starts_give_the_nearest() {
        let graph = detour();
        let starts = [graph.number(1).unwrap(), graph.number(5).unwrap()];
        assert_eq!(
            graph.distances(&starts, HIGH, 9)[graph.number(3).unwrap()],
            1
        );
    }

    #[test]
    fn zarzakh_is_an_end_but_never_on_the_way() {
        let graph = Graph::new(&world(
            &[(1, 0.9, 1), (ZARZAKH, -1.0, 1), (3, 0.9, 1)],
            &[(1, ZARZAKH), (ZARZAKH, 3)],
        ));
        assert_eq!(distance(&graph, 1, ZARZAKH, ANY), 1);
        assert_eq!(distance(&graph, 1, 3, ANY), UNREACHABLE);
        let one = graph.number(1).unwrap();
        assert_eq!(
            graph.gate_distances(one, 9)[graph.number(3).unwrap()],
            2,
            "range is not travel"
        );
    }

    #[test]
    fn a_route_has_the_fewest_jumps_and_then_the_best_security() {
        // Two ways of two jumps, by 2 at 0.5 and by 3 at 0.8, and a longer one that is all 1.0.
        let graph = Graph::new(&world(
            &[
                (1, 0.9, 1),
                (2, 0.5, 1),
                (3, 0.8, 1),
                (4, 0.9, 1),
                (5, 1.0, 1),
                (6, 1.0, 1),
            ],
            &[(1, 2), (2, 4), (1, 3), (3, 4), (1, 5), (5, 6), (6, 4)],
        ));
        let n = |id| graph.number(id).unwrap();
        let route = graph.route(n(1), n(4), HIGH).unwrap();
        let ids: Vec<i32> = route.iter().map(|&number| graph.id(number)).collect();
        assert_eq!(ids, [1, 3, 4]);
        assert_eq!(graph.lowest_security(&route), Some(8));
        assert_eq!(graph.route(n(1), n(1), HIGH), Some(vec![n(1)]));
    }

    #[test]
    fn a_route_is_as_long_as_the_distance_says() {
        let graph = detour();
        for (from, to, through) in [(1, 3, ANY), (1, 3, HIGH), (4, 5, HIGH), (2, 4, HIGH)] {
            let (a, b) = (graph.number(from).unwrap(), graph.number(to).unwrap());
            let route = graph.route(a, b, through).unwrap();
            assert_eq!(route.len() as u16 - 1, distance(&graph, from, to, through));
            assert!(
                route
                    .windows(2)
                    .all(|pair| graph.neighbours[pair[0]].contains(&pair[1]))
            );
            let between = &route[1..route.len() - 1];
            assert!(
                between
                    .iter()
                    .all(|&number| through.matches(graph.security(number)))
            );
        }
        let (one, six) = (graph.number(1).unwrap(), graph.number(6).unwrap());
        assert_eq!(graph.route(one, six, ANY), None);
    }
}
