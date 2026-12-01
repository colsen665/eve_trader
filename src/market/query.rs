//! What to look for: the two ends, their security, and the way between them.

use crate::esi::markets::Side;
use crate::graph::{Graph, UNREACHABLE};
use crate::static_data::{SecurityFilter, StaticData, displayed_security};
use std::collections::BTreeSet;

/// One end of a haul.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Any,
    Region(i32),
    System(i32),
}

impl Place {
    /// Reads `any`, a region, or a system by name, ignoring case. `region:` and `system:` say
    /// which is meant.
    pub fn parse(text: &str, statics: &StaticData) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() || text.eq_ignore_ascii_case("any") {
            return Ok(Self::Any);
        }
        let region = |name: &str| statics.region_by_name(name.trim()).map(Self::Region);
        let system = |name: &str| statics.system_by_name(name.trim()).map(Self::System);
        if let Some(name) = strip_prefix(text, "region:") {
            return region(name).ok_or_else(|| format!("there is no region '{}'", name.trim()));
        }
        if let Some(name) = strip_prefix(text, "system:") {
            return system(name).ok_or_else(|| format!("there is no system '{}'", name.trim()));
        }
        match (region(text), system(text)) {
            (Some(_), Some(_)) => Err(format!(
                "'{text}' is a region and a system. Write region:{text} or system:{text}"
            )),
            (Some(place), None) | (None, Some(place)) => Ok(place),
            (None, None) => Err(format!("there is no region or system '{text}'")),
        }
    }

    fn contains(self, graph: &Graph, number: usize) -> bool {
        match self {
            Self::Any => true,
            Self::Region(region) => graph.region(number) == region,
            Self::System(system) => graph.id(number) == system,
        }
    }
}

fn strip_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let (head, tail) = text.split_at_checked(prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then_some(tail)
}

/// Reads a security filter for one end: a level, a range, or `any`.
pub fn parse_security(text: &str) -> Result<SecurityFilter, String> {
    if text.trim().eq_ignore_ascii_case("any") {
        return Ok(SecurityFilter::at_least(-10));
    }
    SecurityFilter::parse(text)
}

/// Reads the lowest security a route may pass through: a level, with or without `..` after it, or
/// `any`. A lone level is a floor here, where for an end it is that level exactly.
pub fn parse_floor(text: &str) -> Result<SecurityFilter, String> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("any") {
        return Ok(SecurityFilter::at_least(-10));
    }
    let level = text.strip_suffix("..").unwrap_or(text).trim();
    match level.parse::<f64>() {
        Ok(level) if (-1.0..=1.0).contains(&level) => {
            Ok(SecurityFilter::at_least(displayed_security(level)))
        }
        _ => Err(format!(
            "'{text}' is not a level between -1.0 and 1.0, such as 0.5"
        )),
    }
}

/// Everything that decides which orders are looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Query {
    pub from: Place,
    pub to: Place,
    pub from_security: SecurityFilter,
    pub to_security: SecurityFilter,
    pub route_security: SecurityFilter,
    pub max_jumps: Option<u16>,
    /// Whether player structures are traded in.
    pub structures: bool,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            from: Place::Any,
            to: Place::Any,
            from_security: SecurityFilter::at_least(5),
            to_security: SecurityFilter::at_least(5),
            route_security: SecurityFilter::at_least(5),
            max_jumps: None,
            structures: false,
        }
    }
}

/// The systems a query allows at each end, by number, in ascending order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ends {
    pub sources: Vec<usize>,
    pub destinations: Vec<usize>,
}

impl Ends {
    /// The systems that pass their own end's filters and have a system of the other end within
    /// the maximum jumps, on a route that meets the floor.
    pub fn find(query: &Query, graph: &Graph, statics: &StaticData) -> Self {
        let passing = |place: Place, security: SecurityFilter| -> Vec<usize> {
            (0..graph.len())
                .filter(|&number| {
                    place.contains(graph, number)
                        && security.matches(graph.security(number))
                        && (query.structures
                            || statics
                                .system(graph.id(number))
                                .is_some_and(|system| !system.stations.is_empty()))
                })
                .collect()
        };
        let sources = passing(query.from, query.from_security);
        let destinations = passing(query.to, query.to_security);
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        let near = |ends: Vec<usize>, others: &[usize]| -> Vec<usize> {
            let distances = graph.distances(others, query.route_security, limit);
            ends.into_iter()
                .filter(|&number| distances[number] != UNREACHABLE)
                .collect()
        };
        Self {
            sources: near(sources.clone(), &destinations),
            destinations: near(destinations, &sources),
        }
    }

    /// The region books to download: sell orders where goods can be bought, and buy orders where
    /// they can be delivered. An order's range stays in its region, so no other region's count.
    ///
    /// `with_asks` adds the sell orders where goods are delivered, which some bid filters compare
    /// with.
    pub fn books(&self, graph: &Graph, with_asks: bool) -> Vec<(i32, Side)> {
        let regions = |numbers: &[usize]| -> BTreeSet<i32> {
            numbers.iter().map(|&number| graph.region(number)).collect()
        };
        let mut selling = regions(&self.sources);
        if with_asks {
            selling.extend(regions(&self.destinations));
        }
        let sells = selling.into_iter().map(|region| (region, Side::Sell));
        let buys = regions(&self.destinations)
            .into_iter()
            .map(|region| (region, Side::Buy));
        sells.chain(buys).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::world;

    /// Three regions in a line: 1 - 2 | 3 - 4 | 5, with 4 in low security.
    fn statics() -> StaticData {
        world(
            &[
                (1, 0.9, 10),
                (2, 0.6, 10),
                (3, 0.5, 20),
                (4, 0.4, 20),
                (5, 0.8, 30),
            ],
            &[(1, 2), (2, 3), (3, 4), (4, 5)],
        )
    }

    fn ends(query: Query) -> (Vec<i32>, Vec<i32>) {
        let statics = statics();
        let graph = Graph::new(&statics);
        let ends = Ends::find(&query, &graph, &statics);
        let ids = |numbers: Vec<usize>| numbers.into_iter().map(|n| graph.id(n)).collect();
        (ids(ends.sources), ids(ends.destinations))
    }

    #[test]
    fn a_place_is_any_a_region_or_a_system() {
        let statics = statics();
        let parse = |text| Place::parse(text, &statics);
        assert_eq!(parse("any"), Ok(Place::Any));
        assert_eq!(parse(" "), Ok(Place::Any));
        assert_eq!(parse("r20"), Ok(Place::Region(20)));
        assert_eq!(parse("s3"), Ok(Place::System(3)));
        assert_eq!(parse("Region: R20"), Ok(Place::Region(20)));
        assert!(parse("system:R20").is_err());
        assert!(parse("nowhere").unwrap_err().contains("nowhere"));
        assert!(
            parse("é").is_err(),
            "a cut inside a character is not attempted"
        );
    }

    #[test]
    fn a_name_that_is_both_has_to_be_settled() {
        let statics = StaticData::from_json(&serde_json::json!({
            "version": 2, "regions": [[1, "Same"]], "systems": [[2, "Same", 0.5, 1]],
            "gates": [], "stations": [], "types": [],
        }));
        assert!(
            Place::parse("same", &statics)
                .unwrap_err()
                .contains("region:same")
        );
        assert_eq!(Place::parse("system:same", &statics), Ok(Place::System(2)));
    }

    #[test]
    fn security_is_filtered_at_each_end() {
        let (sources, destinations) = ends(Query {
            from_security: parse_security("0.6..0.9").unwrap(),
            to_security: parse_security("any").unwrap(),
            route_security: parse_floor("any").unwrap(),
            ..Query::default()
        });
        assert_eq!(sources, [1, 2, 5]);
        assert_eq!(destinations, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_place_the_route_cannot_reach_is_left_out() {
        // 5 is high security, behind 4 which is not.
        let query = Query {
            from: Place::System(1),
            ..Query::default()
        };
        assert_eq!(ends(query).1, [1, 2, 3]);
        let through_low = Query {
            route_security: parse_floor("0.4").unwrap(),
            ..query
        };
        assert_eq!(ends(through_low).1, [1, 2, 3, 5]);
    }

    #[test]
    fn maximum_jumps_limits_both_ends() {
        let query = Query {
            to: Place::System(3),
            max_jumps: Some(1),
            ..Query::default()
        };
        assert_eq!(ends(query), (vec![2, 3], vec![3]));
        let none = Query {
            to: Place::System(5),
            max_jumps: Some(1),
            from: Place::System(1),
            ..query
        };
        assert_eq!(ends(none), (vec![], vec![]));
    }

    #[test]
    fn a_system_without_a_station_counts_only_with_structures() {
        let statics = StaticData::from_json(&serde_json::json!({
            "version": 2, "regions": [[1, "R"]], "systems": [[2, "Bare", 0.9, 1]],
            "gates": [], "stations": [], "types": [],
        }));
        let graph = Graph::new(&statics);
        let find = |structures| {
            let query = Query {
                structures,
                ..Query::default()
            };
            Ends::find(&query, &graph, &statics).sources.len()
        };
        assert_eq!((find(false), find(true)), (0, 1));
    }

    #[test]
    fn only_regions_with_an_allowed_system_are_downloaded() {
        let statics = statics();
        let graph = Graph::new(&statics);
        let query = Query {
            to: Place::Region(20),
            max_jumps: Some(1),
            ..Query::default()
        };
        let books = Ends::find(&query, &graph, &statics).books(&graph, false);
        assert_eq!(books, [(10, Side::Sell), (20, Side::Sell), (20, Side::Buy)]);
    }

    #[test]
    fn sell_orders_at_the_destination_are_downloaded_only_when_needed() {
        let statics = statics();
        let graph = Graph::new(&statics);
        let query = Query {
            from: Place::Region(10),
            to: Place::System(3),
            ..Query::default()
        };
        let ends = Ends::find(&query, &graph, &statics);
        assert_eq!(
            ends.books(&graph, false),
            [(10, Side::Sell), (20, Side::Buy)]
        );
        let with = [(10, Side::Sell), (20, Side::Sell), (20, Side::Buy)];
        assert_eq!(ends.books(&graph, true), with);
    }

    #[test]
    fn a_lone_level_is_a_floor_for_the_route() {
        assert_eq!(parse_floor("0.5"), Ok(SecurityFilter::at_least(5)));
        assert_eq!(parse_floor("0.5.."), Ok(SecurityFilter::at_least(5)));
        assert_eq!(parse_floor("-0.3"), Ok(SecurityFilter::at_least(-3)));
        for bad in ["", "x", "2", "0.1..0.5", ".."] {
            assert!(parse_floor(bad).is_err(), "{bad}");
        }
    }
}
