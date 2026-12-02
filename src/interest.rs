//! Items of interest (ADR 0015): the items that paid best alone in the hold, for each size of hold,
//! kept between runs so that `i` and `--interest` can fetch them without whole regions.

use crate::esi::markets::Side;
use crate::format::format_number;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

pub const FILE: &str = "interest.json";

/// The version of the file that this program writes.
const VERSION: u32 = 1;

/// A score halves in this many seconds.
pub const HALF_LIFE: i64 = 7 * 24 * 3600;

/// How many items of a class are kept, and fetched.
pub const TOP: usize = 100;

/// How many of an item's best pairs its score is the mean of.
pub const PAIRS: usize = 3;

/// The class of a hold: the whole part of the log to base 2 of its m³.
pub fn class(cargo: f64) -> i32 {
    cargo.log2().floor() as i32
}

/// The holds of a class, as text: "32,768 to 65,535 m3".
pub fn class_text(class: i32) -> String {
    let low = 2f64.powi(class);
    let high = 2f64.powi(class + 1);
    let number = |value: f64| match value >= 1.0 {
        true => format_number(value, 0),
        false => format!("{value}"),
    };
    let top = match high > 1.0 {
        true => number(high - 1.0),
        false => format!("under {}", number(high)),
    };
    format!("{} to {top} m3", number(low))
}

/// A haul of one item alone, between two regions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Paid {
    /// The region where it is bought.
    pub from: i32,
    /// The region where it is sold.
    pub to: i32,
    /// The systems of the source and of the place it is delivered to.
    pub from_system: i32,
    pub to_system: i32,
    /// Whether either end is a player structure.
    pub structure: bool,
    /// The profit per jump it was found to earn.
    pub per_jump: f64,
    /// When ESI took the orders it was found in, in unix seconds.
    pub at: i64,
}

impl Paid {
    /// What is left of its profit per jump at `now`, halving every [`HALF_LIFE`].
    pub fn worth(&self, now: i64) -> f64 {
        let age = (now - self.at).max(0) as f64;
        self.per_jump * 0.5f64.powf(age / HALF_LIFE as f64)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub type_id: i32,
    /// Its best pairs, at most [`PAIRS`], best first.
    pub pairs: Vec<Paid>,
}

impl Item {
    /// The mean of what is left of its best pairs. A pair it lacks counts as nothing, so an item
    /// that paid at one place scores below one that paid as well at three.
    pub fn score(&self, now: i64) -> f64 {
        let mut worth: Vec<f64> = self.pairs.iter().map(|paid| paid.worth(now)).collect();
        worth.sort_by(|a, b| b.total_cmp(a));
        worth.iter().take(PAIRS).sum::<f64>() / PAIRS as f64
    }
}

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    /// By class.
    classes: BTreeMap<i32, Vec<Item>>,
}

/// The items of interest of every class.
#[derive(Debug, Default)]
pub struct Interest {
    path: Option<PathBuf>,
    classes: BTreeMap<i32, Vec<Item>>,
    /// Why the file was not used, when it was not.
    pub note: Option<String>,
    /// Whether the file may be written. One of a newer version is left as it is.
    writable: bool,
}

impl Interest {
    /// The items kept under `data`. A file that is missing gives none, and one that cannot be read
    /// or is of another version gives none and a note.
    pub fn load(data: &Path) -> Self {
        let path = data.join(FILE);
        let mut interest = Self {
            path: Some(path.clone()),
            writable: true,
            ..Self::default()
        };
        let ignored = |reason: String| format!("The items of interest are not used: {reason}");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return interest,
            Err(error) => {
                interest.note = Some(ignored(format!("{FILE} cannot be read, {error}")));
                interest.writable = false;
                return interest;
            }
        };
        let version = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|value| value.get("version")?.as_u64());
        match version {
            Some(version) if version > u64::from(VERSION) => {
                let reason =
                    format!("{FILE} is of a newer version of the program, and is left as it is");
                interest.note = Some(ignored(reason));
                interest.writable = false;
                return interest;
            }
            Some(version) if version < u64::from(VERSION) => {
                let reason = format!("{FILE} is of an older version. The next scan replaces it");
                interest.note = Some(ignored(reason));
                return interest;
            }
            _ => {}
        }
        match serde_json::from_str::<Stored>(&text) {
            Ok(stored) => interest.classes = valid(stored.classes),
            Err(error) => {
                let reason = format!("{FILE} is damaged, {error}. The next scan replaces it");
                interest.note = Some(ignored(reason));
            }
        }
        interest
    }

    /// Keeps the items under the directory they were loaded from. Returns whether it wrote: a file
    /// of a newer version, or one that could not be read, is left as it is. It is written to a
    /// temporary file and renamed, so a stopped run never leaves half of one.
    pub fn save(&self) -> io::Result<bool> {
        let Some(path) = self.path.as_ref().filter(|_| self.writable) else {
            return Ok(false);
        };
        let stored = Stored {
            version: VERSION,
            classes: self.classes.clone(),
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temp, serde_json::to_string_pretty(&stored)?)?;
        std::fs::rename(&temp, path)
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&temp);
            })
            .map(|()| true)
    }

    /// Takes in what a scan found, for one class. A pair the scan covered is replaced by what it
    /// found, and one it did not cover keeps what is left of its score. An item with no pair left is
    /// dropped, and so is every item past the best [`TOP`].
    pub fn rescore(
        &mut self,
        class: i32,
        found: BTreeMap<i32, Vec<Paid>>,
        mut covered: impl FnMut(&Paid) -> bool,
        now: i64,
    ) {
        let mut pairs: BTreeMap<i32, Vec<Paid>> = BTreeMap::new();
        for item in self.classes.remove(&class).unwrap_or_default() {
            let kept = item.pairs.into_iter().filter(|paid| !covered(paid));
            pairs.entry(item.type_id).or_default().extend(kept);
        }
        for (type_id, paid) in found {
            pairs.entry(type_id).or_default().extend(paid);
        }
        let items = pairs
            .into_iter()
            .map(|(type_id, pairs)| Item { type_id, pairs })
            .collect();
        let items = best(items, now);
        if !items.is_empty() {
            self.classes.insert(class, items);
        }
    }

    /// The items of a class, best first.
    pub fn top(&self, class: i32, now: i64) -> Vec<Item> {
        let items = self.classes.get(&class).cloned().unwrap_or_default();
        best(items, now)
    }

    /// The types of the items of a class.
    pub fn types(&self, class: i32) -> BTreeSet<i32> {
        let items = self.classes.get(&class).map_or(&[][..], Vec::as_slice);
        items.iter().map(|item| item.type_id).collect()
    }
}

/// Each item's best pairs, and the best items, in order. Equal ones are in order of their regions
/// and type, so the list is the same every time.
fn best(mut items: Vec<Item>, now: i64) -> Vec<Item> {
    for item in &mut items {
        item.pairs.sort_by(|a, b| {
            b.worth(now)
                .total_cmp(&a.worth(now))
                .then((a.from, a.to).cmp(&(b.from, b.to)))
        });
        item.pairs.truncate(PAIRS);
    }
    items.retain(|item| !item.pairs.is_empty());
    items.sort_by(|a, b| {
        b.score(now)
            .total_cmp(&a.score(now))
            .then(a.type_id.cmp(&b.type_id))
    });
    items.truncate(TOP);
    items
}

/// What a read file holds that can be used: pairs with a profit and a time.
fn valid(classes: BTreeMap<i32, Vec<Item>>) -> BTreeMap<i32, Vec<Item>> {
    classes
        .into_iter()
        .map(|(class, items)| {
            let items: Vec<Item> = items
                .into_iter()
                .map(|mut item| {
                    item.pairs
                        .retain(|paid| paid.per_jump.is_finite() && paid.per_jump > 0.0);
                    item
                })
                .filter(|item| !item.pairs.is_empty())
                .collect();
            (class, items)
        })
        .filter(|(_, items)| !items.is_empty())
        .collect()
}

/// What `i` and `--interest` fetch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refresh {
    /// The orders of one type on one side of a region.
    pub listings: Vec<(i32, Side, i32)>,
    /// Whole books, with their pages, where those are fewer than the listings they replace.
    pub books: Vec<(i32, Side, u32)>,
    /// The items with something to fetch.
    pub items: usize,
    /// The items whose regions are all outside the books that may be fetched.
    pub elsewhere: usize,
    /// The books each item with something to fetch is fetched in, by type, whether whole or by
    /// its listing.
    pub of_item: BTreeMap<i32, BTreeSet<(i32, Side)>>,
}

impl Refresh {
    /// What it asks ESI for: a request per listing and per page of a book. A listing of one type is
    /// taken to fit on one page.
    pub fn requests(&self) -> usize {
        let pages = self.books.iter().map(|(_, _, pages)| *pages as usize);
        self.listings.len() + pages.sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.listings.is_empty() && self.books.is_empty()
    }
}

/// What fetches `items` in the books that may be fetched: each one's listings where it was bought
/// and sold, and where it was sold when a bid filter compares with the sell orders there. A book
/// whose pages are known and fewer than its listings is fetched whole instead, since each costs
/// the same. A tie goes to the listings, which are smaller.
pub fn plan(
    items: &[Item],
    with_asks: bool,
    books: &BTreeSet<(i32, Side)>,
    pages: impl Fn(i32, Side) -> Option<u32>,
) -> Refresh {
    let mut wanted: BTreeMap<(i32, Side), BTreeSet<i32>> = BTreeMap::new();
    let mut refresh = Refresh::default();
    for item in items {
        let mut sides = Vec::new();
        for paid in &item.pairs {
            sides.extend([(paid.from, Side::Sell), (paid.to, Side::Buy)]);
            if with_asks {
                sides.push((paid.to, Side::Sell));
            }
        }
        sides.retain(|book| books.contains(book));
        match sides.is_empty() {
            true => refresh.elsewhere += 1,
            false => refresh.items += 1,
        }
        for &book in &sides {
            wanted.entry(book).or_default().insert(item.type_id);
        }
        if !sides.is_empty() {
            let of_item = refresh.of_item.entry(item.type_id).or_default();
            of_item.extend(sides);
        }
    }
    for ((region, side), types) in wanted {
        match pages(region, side) {
            Some(pages) if (pages as usize) < types.len() => {
                refresh.books.push((region, side, pages));
            }
            _ => {
                let listings = types.into_iter().map(|type_id| (region, side, type_id));
                refresh.listings.extend(listings);
            }
        }
    }
    refresh
}

#[cfg(test)]
mod tests;
