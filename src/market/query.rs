//! What to look for: the two ends, their security, and the way between them.

use crate::esi::markets::Side;
use crate::graph::{Graph, UNREACHABLE};
use crate::market::contracts::ITEMS_PER_SCAN;
use crate::static_data::{SecurityFilter, StaticData, displayed_security};
use std::collections::BTreeSet;

/// A place one end of a haul may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Any,
    Region(i32),
    System(i32),
}

impl Place {
    /// Reads `any`, a region, or a system by name, ignoring case. `region:` and `system:` say
    /// which is meant. A blank text is no place; [`Places::parse`] decides what a blank means.
    pub fn parse(text: &str, statics: &StaticData) -> Result<Self, String> {
        let text = text.trim();
        if text.eq_ignore_ascii_case("any") {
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
        by_name(text, statics)?.ok_or_else(|| format!("there is no region or system '{text}'"))
    }

    /// The text that [`Place::parse`] reads back as this place: `any`, or the name, with
    /// `region:` or `system:` before a name that is both. `None` for a region or system that
    /// `statics` lacks.
    pub fn text(self, statics: &StaticData) -> Option<String> {
        let (name, prefix) = match self {
            Self::Any => return Some("any".to_string()),
            Self::Region(id) => (statics.region_name(id)?, "region:"),
            Self::System(id) => (statics.system(id)?.name.as_str(), "system:"),
        };
        Some(match by_name(name, statics) {
            Err(_) => format!("{prefix}{name}"),
            Ok(_) => name.to_string(),
        })
    }

    fn contains(self, graph: &Graph, number: usize) -> bool {
        match self {
            Self::Any => true,
            Self::Region(region) => graph.region(number) == region,
            Self::System(system) => graph.id(number) == system,
        }
    }
}

/// The places one end of a haul may be: a system passes when any of them holds it. Kept sorted and
/// without repeats, and as `any` alone when one of them is `any`, so that two lists of the same
/// places in another order are equal. A list is held in a `Vec`, so a `Query` is cloned, not
/// copied, and a list has no fixed length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places(Vec<Place>);

impl Places {
    /// Reads places separated by commas, each as [`Place::parse`] reads one. A blank text is
    /// `any`; an empty place between commas is a mistake. Names every place that is wrong.
    pub fn parse(text: &str, statics: &StaticData) -> Result<Self, String> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        let items: Vec<&str> = text.split(',').collect();
        if items.iter().any(|item| item.trim().is_empty()) {
            return Err(format!(
                "'{}' has an empty place: a comma goes between two places",
                text.trim()
            ));
        }
        let (mut places, mut wrong) = (Vec::new(), Vec::new());
        for item in items {
            match Place::parse(item, statics) {
                Ok(place) => places.push(place),
                Err(mistake) => wrong.push(mistake),
            }
        }
        match wrong.is_empty() {
            true => Ok(places.into_iter().collect()),
            false => Err(wrong.join("; ")),
        }
    }

    /// The places, sorted.
    #[cfg(test)]
    pub fn places(&self) -> &[Place] {
        &self.0
    }

    fn contains(&self, graph: &Graph, number: usize) -> bool {
        self.0.iter().any(|place| place.contains(graph, number))
    }
}

impl Default for Places {
    fn default() -> Self {
        Self(vec![Place::Any])
    }
}

impl From<Place> for Places {
    fn from(place: Place) -> Self {
        Self(vec![place])
    }
}

/// None at all is `any`, as a blank text is.
impl FromIterator<Place> for Places {
    fn from_iter<I: IntoIterator<Item = Place>>(places: I) -> Self {
        let mut places: Vec<Place> = places.into_iter().collect();
        if places.is_empty() || places.contains(&Place::Any) {
            return Self::default();
        }
        places.sort_unstable();
        places.dedup();
        Self(places)
    }
}

/// The region or the system with this name, written without `region:` or `system:`, or `None` if
/// there is neither. A name that is both is a mistake, since it needs one of them before it.
fn by_name(name: &str, statics: &StaticData) -> Result<Option<Place>, String> {
    let region = statics.region_by_name(name).map(Place::Region);
    let system = statics.system_by_name(name).map(Place::System);
    match (region, system) {
        (Some(_), Some(_)) => Err(format!(
            "'{name}' is a region and a system. Write region:{name} or system:{name}"
        )),
        (place, None) | (None, place) => Ok(place),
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub from: Places,
    pub to: Places,
    pub from_security: SecurityFilter,
    pub to_security: SecurityFilter,
    pub route_security: SecurityFilter,
    pub max_jumps: Option<u16>,
    /// Whether player structures are traded in.
    pub structures: bool,
    /// Whether public item exchanges at the sources are bought from, with their items fetched
    /// (ADR 0030). Off by default.
    pub contracts: bool,
    /// How many contracts a scan asks the items of, at most, with `contracts` (ADR 0030).
    pub contract_scan_count: usize,
    /// Whether a scan reads the assets of the characters logged in (ADR 0037). Off by default. The
    /// search uses them where `Params::assets` says so.
    pub assets: bool,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            from: Places::default(),
            to: Places::default(),
            from_security: SecurityFilter::at_least(5),
            to_security: SecurityFilter::at_least(5),
            route_security: SecurityFilter::at_least(5),
            max_jumps: None,
            structures: false,
            contracts: false,
            contract_scan_count: ITEMS_PER_SCAN,
            assets: false,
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
        let passing = |places: &Places, security: SecurityFilter| -> Vec<usize> {
            (0..graph.len())
                .filter(|&number| {
                    places.contains(graph, number)
                        && security.matches(graph.security(number))
                        && (query.structures
                            || statics
                                .system(graph.id(number))
                                .is_some_and(|system| !system.stations.is_empty()))
                })
                .collect()
        };
        let sources = passing(&query.from, query.from_security);
        let destinations = passing(&query.to, query.to_security);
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

    /// The regions whose public contracts a scan lists: those of the sources, where a contract is
    /// bought (ADR 0030).
    pub fn contract_regions(&self, graph: &Graph) -> Vec<i32> {
        let regions = self.sources.iter().map(|&number| graph.region(number));
        regions.collect::<BTreeSet<i32>>().into_iter().collect()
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
        for blank in ["", " "] {
            assert!(parse(blank).is_err(), "{blank:?} is left to Places::parse");
        }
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
        let list = Places::parse("same, S9", &statics).unwrap_err();
        assert!(list.contains("region:same"), "{list}");
        assert!(list.contains("'S9'"), "{list}");
    }

    #[test]
    fn a_place_is_written_as_it_is_read() {
        let statics = StaticData::from_json(&serde_json::json!({
            "version": 2, "regions": [[1, "Same"], [3, "Region"]],
            "systems": [[2, "Same", 0.5, 1], [4, "System", 0.5, 3]],
            "gates": [], "stations": [], "types": [],
        }));
        let written = |place: Place| place.text(&statics);
        assert_eq!(written(Place::System(2)).as_deref(), Some("system:Same"));
        assert_eq!(written(Place::Region(1)).as_deref(), Some("region:Same"));
        assert_eq!(written(Place::System(4)).as_deref(), Some("System"));
        assert_eq!(written(Place::Region(3)).as_deref(), Some("Region"));
        assert_eq!(written(Place::Any).as_deref(), Some("any"));
        assert_eq!(written(Place::System(9)), None);
        for place in [Place::System(2), Place::Region(1), Place::System(4)] {
            let text = written(place).unwrap();
            assert_eq!(Place::parse(&text, &statics), Ok(place), "{text}");
        }
        let both = format!(
            "{}, {}",
            written(Place::System(4)).unwrap(),
            written(Place::System(2)).unwrap()
        );
        let read = Places::parse(&both, &statics).unwrap();
        assert_eq!(read.places(), [Place::System(2), Place::System(4)]);
    }

    #[test]
    fn a_list_of_places_is_read() {
        let statics = statics();
        let parse = |text| Places::parse(text, &statics);
        let list = |places: &[Place]| Ok(places.iter().copied().collect::<Places>());
        // One place, as before.
        assert_eq!(parse("s3"), Ok(Places::from(Place::System(3))));
        assert_eq!(parse("r20"), Ok(Places::from(Place::Region(20))));
        for any in ["", "  ", "any", "ANY"] {
            assert_eq!(parse(any), Ok(Places::default()), "{any:?}");
        }
        assert_eq!(Places::default().places(), [Place::Any]);
        // Names, with spaces around them, and settled by region: and system:.
        let two = list(&[Place::System(1), Place::Region(20)]);
        assert_eq!(parse("s1,r20"), two);
        assert_eq!(parse("  S1 ,   R20  "), two);
        assert_eq!(parse("system:s1, Region: r20"), two);
        // In any order, and once each.
        assert_eq!(parse("r20, s1, S1"), two);
        assert_eq!(two.unwrap().places(), [Place::Region(20), Place::System(1)]);
        // `any` in a list means any.
        assert_eq!(parse("s1, any"), Ok(Places::default()));
        assert_eq!(parse("any, r20, s3"), Ok(Places::default()));
        assert_eq!(list(&[]), Ok(Places::default()), "none at all is any");
    }

    #[test]
    fn an_empty_place_in_a_list_is_a_mistake() {
        let statics = statics();
        for text in ["s1,,s3", "s1,", ",s1", "s1, ,s3", ",", " , "] {
            let mistake = Places::parse(text, &statics).unwrap_err();
            assert!(mistake.contains("an empty place"), "{text:?}: {mistake}");
            assert!(mistake.contains(text.trim()), "{text:?}: {mistake}");
        }
        assert_eq!(
            Places::parse(" , ", &statics).unwrap_err(),
            "',' has an empty place: a comma goes between two places"
        );
    }

    #[test]
    fn a_mistake_in_a_list_names_the_place() {
        let statics = statics();
        let mistake = Places::parse("s1, nowhere, r20, region:s3, elsewhere", &statics);
        assert_eq!(
            mistake,
            Err(
                "there is no region or system 'nowhere'; there is no region 's3'; \
                 there is no region or system 'elsewhere'"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_list_at_each_end_allows_every_system_of_its_places() {
        let statics = statics();
        let graph = Graph::new(&statics);
        let any = parse_security("any").unwrap();
        let query = Query {
            from: [Place::Region(10), Place::System(3)].into_iter().collect(),
            to: [Place::System(4), Place::Region(30)].into_iter().collect(),
            from_security: any,
            to_security: any,
            route_security: parse_floor("any").unwrap(),
            ..Query::default()
        };
        let found = Ends::find(&query, &graph, &statics);
        let ids =
            |numbers: &[usize]| -> Vec<i32> { numbers.iter().map(|&n| graph.id(n)).collect() };
        assert_eq!(ids(&found.sources), [1, 2, 3]);
        assert_eq!(ids(&found.destinations), [4, 5]);
        // Each place alone allows a part, and the list allows them all.
        let alone = |from: Place, to: Place| {
            let query = Query {
                from: from.into(),
                to: to.into(),
                ..query.clone()
            };
            let found = Ends::find(&query, &graph, &statics);
            (ids(&found.sources), ids(&found.destinations))
        };
        assert_eq!(
            alone(Place::Region(10), Place::System(4)),
            (vec![1, 2], vec![4])
        );
        assert_eq!(
            alone(Place::System(3), Place::Region(30)),
            (vec![3], vec![5])
        );
        let books = [
            (10, Side::Sell),
            (20, Side::Sell),
            (20, Side::Buy),
            (30, Side::Buy),
        ];
        assert_eq!(found.books(&graph, false), books);
        let with_asks = [
            (10, Side::Sell),
            (20, Side::Sell),
            (30, Side::Sell),
            (20, Side::Buy),
            (30, Side::Buy),
        ];
        assert_eq!(found.books(&graph, true), with_asks);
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
            from: Place::System(1).into(),
            ..Query::default()
        };
        assert_eq!(ends(query.clone()).1, [1, 2, 3]);
        let through_low = Query {
            route_security: parse_floor("0.4").unwrap(),
            ..query
        };
        assert_eq!(ends(through_low).1, [1, 2, 3, 5]);
    }

    #[test]
    fn maximum_jumps_limits_both_ends() {
        let query = Query {
            to: Place::System(3).into(),
            max_jumps: Some(1),
            ..Query::default()
        };
        assert_eq!(ends(query.clone()), (vec![2, 3], vec![3]));
        let none = Query {
            to: Place::System(5).into(),
            max_jumps: Some(1),
            from: Place::System(1).into(),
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
            to: Place::Region(20).into(),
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
            from: Place::Region(10).into(),
            to: Place::System(3).into(),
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
