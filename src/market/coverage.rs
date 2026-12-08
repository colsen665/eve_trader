//! Whether a scan could have found a pair of places, which decides whether what it did not find
//! says anything about them (ADR 0015, ADR 0031). The items of interest and the favorites use the
//! same rule.

use crate::deals::Spot;
use crate::esi::markets::Side;
use crate::graph::{Graph, UNREACHABLE};
use crate::market::query::{Ends, Query};
use crate::market::snapshot::RegionBook;
use std::collections::{BTreeSet, HashMap};

/// The books that were fetched in full: no page of them failed.
pub fn fetched_in_full(books: &[RegionBook]) -> BTreeSet<(i32, Side)> {
    let in_full = books.iter().filter(|book| book.failed.is_empty());
    in_full.map(|book| (book.region, book.side)).collect()
}

/// Whether a pair's two books are among those fetched in full: the sell orders of the region where
/// goods are bought and the buy orders of the region where they are sold. The sell orders where
/// goods land are not asked for, whatever the bid filters compare with.
pub fn has_books(books: &BTreeSet<(i32, Side)>, from: i32, to: i32) -> bool {
    books.contains(&(from, Side::Sell)) && books.contains(&(to, Side::Buy))
}

/// What a scan covers. A pair is covered when the scan's settings could have found it: its places,
/// securities, and structures allow both ends, and its route security and jumps allow the way
/// between them; and the scan fetched the pair's two books in full. What the hold, the limits, the
/// tax, and the filters make of the pair does not matter.
pub struct Coverage<'a> {
    graph: &'a Graph,
    query: Query,
    ends: Ends,
    books: BTreeSet<(i32, Side)>,
    /// The distances from each source system asked about, by number.
    distances: HashMap<usize, Vec<u16>>,
}

impl<'a> Coverage<'a> {
    /// `books` are those fetched in full, as [`fetched_in_full`] gives them.
    pub fn new(graph: &'a Graph, query: Query, ends: Ends, books: BTreeSet<(i32, Side)>) -> Self {
        Self {
            graph,
            query,
            ends,
            books,
            distances: HashMap::new(),
        }
    }

    /// Whether the pair from one place to another is covered.
    pub fn covers(&mut self, from: Spot, to: Spot) -> bool {
        let structure = from.in_structure() || to.in_structure();
        self.covers_systems(from.system, to.system, structure)
    }

    /// The same for the systems of the two places, and whether either is a player structure.
    pub fn covers_systems(&mut self, from: i32, to: i32, structure: bool) -> bool {
        let (Some(source), Some(destination)) = (self.graph.number(from), self.graph.number(to))
        else {
            return false;
        };
        let (graph, books) = (self.graph, &self.books);
        self.ends.sources.binary_search(&source).is_ok()
            && self.ends.destinations.binary_search(&destination).is_ok()
            && has_books(books, graph.region(source), graph.region(destination))
            && self.allows_systems(from, to, structure)
    }

    /// Whether the scan's structures, route security, and jumps allow the way from one place to
    /// another, whatever was fetched and wherever its places are.
    pub fn allows(&mut self, from: Spot, to: Spot) -> bool {
        let structure = from.in_structure() || to.in_structure();
        self.allows_systems(from.system, to.system, structure)
    }

    fn allows_systems(&mut self, from: i32, to: i32, structure: bool) -> bool {
        let (Some(from), Some(to)) = (self.graph.number(from), self.graph.number(to)) else {
            return false;
        };
        let (graph, query) = (self.graph, &self.query);
        if structure && !query.structures {
            return false;
        }
        let limit = query.max_jumps.unwrap_or(UNREACHABLE - 1);
        let found = self
            .distances
            .entry(from)
            .or_insert_with(|| graph.distances(&[from], query.route_security, limit));
        found[to] != UNREACHABLE
    }
}
