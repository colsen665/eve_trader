//! The hauls the user keeps an eye on, kept between runs (ADR 0031).
//!
//! A favorite is a pair of stations, source and destination, with the figures of the deal between
//! them when it was last seen. After a search that could have found the pair, [`Favorites::check`]
//! takes the figures of its deal or marks the favorite gone. The file is `favorites.json`, read
//! and written through a [`TextStore`] as `settings.json` is, so the page keeps it too.

use crate::deals::{Deal, Spot, per_jump};
use crate::format::printable;
use crate::names;
use crate::text_store::{TextStore, read_object};
use serde::{Deserialize, Serialize};
use std::io;
use std::ops::Deref;

const FILE: &str = "favorites.json";

/// What a deal earned when it was last seen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Figures {
    pub profit: f64,
    pub jumps: u16,
    pub volume: f64,
    /// When the figures held, in unix seconds. It is the `as_of` of the deal, which is when ESI
    /// took the oldest of the books the deal was made from, and the time of the search where the
    /// deal has none.
    pub seen: i64,
}

impl Figures {
    /// The figures of `deal`. `now` is the time for a deal that has no `as_of`.
    pub fn of(deal: &Deal, now: i64) -> Self {
        Self {
            profit: deal.profit,
            jumps: deal.jumps,
            volume: deal.volume,
            seen: deal.as_of.unwrap_or(now),
        }
    }

    /// A haul within one system counts as one jump, as in the list.
    pub fn per_jump(&self) -> f64 {
        per_jump(self.profit, self.jumps)
    }
}

/// A pair of stations to keep an eye on. Keys of the file that are not fields are ignored, so a
/// newer version may add some; they are not kept when this version writes the file again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    /// Where goods are bought. The system is kept with the station because the static data does not
    /// know the system of a player structure.
    pub from: Spot,
    /// Where they are sold.
    pub to: Spot,
    /// The names as last known: what the view had when the pair was marked, which is the place
    /// holder of `StationNames::label` where the name was not known, and `rename` replaces it once
    /// it is. Empty only in a hand-written file, which `from_text` shows as the place holder.
    #[serde(default)]
    pub from_name: String,
    #[serde(default)]
    pub to_name: String,
    /// From the last search that covered the pair and found a deal between them, or from the deal
    /// that was marked.
    pub figures: Figures,
    /// Whether the last search that covered the pair found no deal between them. The figures are
    /// then the last ones seen.
    #[serde(default)]
    pub gone: bool,
}

impl Favorite {
    /// The pair of `deal`, with its figures. `now` is the time to give them where the deal has no
    /// `as_of`. The names are those the caller shows, such as `StationNames::label`.
    pub fn from_deal(deal: &Deal, from_name: String, to_name: String, now: i64) -> Self {
        Self {
            from: deal.from,
            to: deal.to,
            from_name,
            to_name,
            figures: Figures::of(deal, now),
            gone: false,
        }
    }

    /// Takes what a search found: the deal's figures, or none, which makes the favorite gone and
    /// keeps the figures it had. Returns whether anything changed.
    fn set_state(&mut self, found: Option<Figures>) -> bool {
        let before = (self.figures, self.gone);
        match found {
            Some(figures) => (self.figures, self.gone) = (figures, false),
            None => self.gone = true,
        }
        (self.figures, self.gone) != before
    }

    /// The name of the source for the screen: control characters replaced, and where no name is
    /// known the system and ID, as the list shows a place whose name is not known.
    pub fn from_text(&self) -> String {
        shown(&self.from_name, self.from)
    }

    /// The same for the destination.
    pub fn to_text(&self) -> String {
        shown(&self.to_name, self.to)
    }

    /// Both names, for a line of text.
    pub fn pair_text(&self) -> String {
        format!("{} to {}", self.from_text(), self.to_text())
    }

    /// Whether this is the pair of these two stations.
    pub fn is_pair(&self, from: i64, to: i64) -> bool {
        (self.from.location, self.to.location) == (from, to)
    }
}

/// A place's name as shown. The file's names are anyone's, so control characters in one are
/// replaced before it reaches a terminal or the page.
fn shown(name: &str, place: Spot) -> String {
    match name.is_empty() {
        true => names::placeholder(place.location, &format!("system {}", place.system)),
        false => printable(name),
    }
}

/// What [`Favorites::toggle`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marked {
    Added,
    Removed,
}

/// The favorites in the order the user keeps them. It reads as a slice: `len`, `get`, `iter`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Favorites(Vec<Favorite>);

impl Deref for Favorites {
    type Target = [Favorite];

    fn deref(&self) -> &[Favorite] {
        &self.0
    }
}

impl Favorites {
    /// The favorite at `index`, to change in a test, where the list gives no way to.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn edit(&mut self, index: usize) -> &mut Favorite {
        &mut self.0[index]
    }

    /// Where the pair of these two stations is in the list.
    pub fn position(&self, from: i64, to: i64) -> Option<usize> {
        self.iter().position(|it| it.is_pair(from, to))
    }

    /// Whether the pair of these two stations is a favorite. A deal is marked when this holds for
    /// its `from` and `to` locations; a pair that is only one of its `others` is not asked about.
    pub fn contains(&self, from: i64, to: i64) -> bool {
        self.position(from, to).is_some()
    }

    /// Adds `favorite` at the end, unless its pair is there. Returns whether it was added; the one
    /// that was there stays as it was.
    pub fn mark(&mut self, favorite: Favorite) -> bool {
        let new = !self.contains(favorite.from.location, favorite.to.location);
        if new {
            self.0.push(favorite);
        }
        new
    }

    /// Adds `favorite` at the end, or takes its pair out when it is there.
    pub fn toggle(&mut self, favorite: Favorite) -> Marked {
        match self.position(favorite.from.location, favorite.to.location) {
            Some(index) => {
                self.0.remove(index);
                Marked::Removed
            }
            None => {
                self.0.push(favorite);
                Marked::Added
            }
        }
    }

    /// Takes the favorite at `index` out, or `None` when there is none.
    pub fn remove(&mut self, index: usize) -> Option<Favorite> {
        (index < self.len()).then(|| self.0.remove(index))
    }

    /// Moves the favorite at `index` one place towards the start, and returns its new index. `None`
    /// when it is first or there is none, with the list as it was.
    pub fn move_up(&mut self, index: usize) -> Option<usize> {
        self.swap(index, index.checked_sub(1)?)
    }

    /// Moves the favorite at `index` one place towards the end, and returns its new index. `None`
    /// when it is last or there is none, with the list as it was.
    pub fn move_down(&mut self, index: usize) -> Option<usize> {
        self.swap(index, index + 1)
    }

    /// Swaps two places of the list and returns the second, or `None` when either is not in it.
    fn swap(&mut self, index: usize, other: usize) -> Option<usize> {
        (index < self.len() && other < self.len()).then(|| {
            self.0.swap(index, other);
            other
        })
    }

    /// Takes what a search found of the pairs it covered, by pair. A pair that is not a favorite
    /// any more, as one removed since the search started, is skipped, and one marked since is
    /// found as it is now. Returns whether any favorite changed, so whether to save.
    pub fn apply(&mut self, findings: &[Finding]) -> bool {
        let mut changed = false;
        for finding in findings {
            if let Some(index) = self.position(finding.from, finding.to) {
                changed |= self.0[index].set_state(finding.figures);
            }
        }
        changed
    }

    /// Replaces the names of the stations that `name` knows. Where it gives `None` the name stays
    /// as it was, so a name that was known is not replaced by a place holder. Returns whether any
    /// name changed.
    pub fn rename(&mut self, name: impl Fn(Spot) -> Option<String>) -> bool {
        let mut changed = false;
        for favorite in &mut self.0 {
            for (spot, old) in [
                (favorite.from, &mut favorite.from_name),
                (favorite.to, &mut favorite.to_name),
            ] {
                if let Some(new) = name(spot).filter(|new| new != old) {
                    *old = new;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Checks each favorite that `covers` says the search covered, against its `deals`: one with a
    /// deal between its stations takes that deal's figures and is not gone. Where the list has none,
    /// `deal_between` is asked for the deal the search would find there but not list, such as one
    /// ranked below the last row (ADR 0012); the favorite is gone only when that gives `None` too,
    /// and then keeps its figures. A favorite that is not covered is left as it was. `now` stands
    /// for the `as_of` of a deal that has none. Returns whether anything changed, so whether to
    /// save.
    ///
    /// `covers` takes the source and the destination, and is the engine's rule for what a search
    /// covers (`Engine::coverage_of`); `deal_between` is the deal that search finds for the pair
    /// under the same query and parameters. A deal that a filter (the minimums, the bid filters)
    /// leaves out is gone here too. The view does not call this: its search runs elsewhere, and
    /// brings [`findings`] back to [`apply`](Self::apply).
    pub fn check(
        &mut self,
        deals: &[Deal],
        now: i64,
        mut covers: impl FnMut(Spot, Spot) -> bool,
        deal_between: impl Fn(Spot, Spot) -> Option<Deal>,
    ) -> bool {
        let mut changed = false;
        for favorite in &mut self.0 {
            let (from, to) = (favorite.from, favorite.to);
            if covers(from, to) {
                let found = finding(deals.iter(), from, to, now, || deal_between(from, to));
                changed |= favorite.set_state(found);
            }
        }
        changed
    }
}

/// What a search found of a pair of stations that it covered: the figures of the deal between
/// them, or `None` when there is none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    pub from: i64,
    pub to: i64,
    pub figures: Option<Figures>,
}

/// What a search with these `deals` found of each of `pairs`, by the `answers` it gave for them, in
/// the order of the pairs (`Engine::search_with`): `None` for a pair it did not cover, which is left
/// out, else the deal it finds there whether or not it lists it (`Some(None)` for none). Like
/// [`Favorites::check`] without a list to change.
pub fn findings<'a>(
    pairs: &[(Spot, Spot)],
    deals: impl Iterator<Item = &'a Deal> + Clone,
    now: i64,
    answers: &[Option<Option<Deal>>],
) -> Vec<Finding> {
    let covered = pairs.iter().zip(answers);
    covered
        .filter_map(|(&(from, to), answer)| {
            let between = answer.as_ref()?;
            Some(Finding {
                from: from.location,
                to: to.location,
                figures: finding(deals.clone(), from, to, now, || between.clone()),
            })
        })
        .collect()
}

/// The figures of the deal between two stations in the list `deals`, or else in `between`, which
/// is only asked for then. `None` when neither has one.
fn finding<'a>(
    deals: impl Iterator<Item = &'a Deal> + Clone,
    from: Spot,
    to: Spot,
    now: i64,
    between: impl FnOnce() -> Option<Deal>,
) -> Option<Figures> {
    find(deals, from.location, to.location, now).or_else(|| Some(Figures::of(&between()?, now)))
}

/// The figures of the deal from one station to another. A deal that is a row of the list comes
/// first. Failing that, a row that delivers the same buy orders to the destination as one of its
/// `others` does (ADR 0019): the figures are those of that delivery, with the row's volume, since
/// an `Other` does not have one of its own (an inference: it is the cargo of the same orders).
fn find<'a>(
    deals: impl Iterator<Item = &'a Deal> + Clone,
    from: i64,
    to: i64,
    now: i64,
) -> Option<Figures> {
    let from_here = || deals.clone().filter(|deal| deal.from.location == from);
    if let Some(deal) = from_here().find(|deal| deal.to.location == to) {
        return Some(Figures::of(deal, now));
    }
    from_here().find_map(|deal| {
        let other = deal.others.iter().find(|other| other.to.location == to)?;
        Some(Figures {
            profit: other.profit,
            jumps: other.jumps,
            ..Figures::of(deal, now)
        })
    })
}

/// The favorites kept in a store, and what could not be used of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub favorites: Favorites,
    pub note: Option<String>,
}

/// The favorites kept in `store`, in order. A text that cannot be read gives none, with a note. An
/// entry that cannot be used, or repeats a pair, is left out, and the note says how many. Where
/// nothing is kept the result is [`Kept::default`], with no note.
pub fn load_from(store: &dyn TextStore) -> Kept {
    let ignored = |reason: String| Kept {
        favorites: Favorites::default(),
        note: Some(format!("The saved favorites are not used: {reason}")),
    };
    let mut values = match read_object(store, FILE) {
        Ok(Some(values)) => values,
        Ok(None) => return Kept::default(),
        Err(reason) => return ignored(reason),
    };
    let entries = match values.remove("favorites") {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(serde_json::Value::Array(entries)) => entries,
        Some(_) => return ignored(format!("{FILE} is damaged, favorites is not a list")),
    };
    let (mut favorites, mut unusable, mut repeated) = (Favorites::default(), 0, 0);
    for value in entries {
        match serde_json::from_value::<Favorite>(value) {
            Ok(favorite) => repeated += usize::from(!favorites.mark(favorite)),
            Err(_) => unusable += 1,
        }
    }
    let mut dropped = Vec::new();
    if unusable > 0 {
        dropped.push(format!("{unusable} could not be read"));
    }
    if repeated > 0 {
        dropped.push(format!("{repeated} repeated a pair"));
    }
    let note =
        (!dropped.is_empty()).then(|| format!("Saved favorites left out: {}", dropped.join(", ")));
    Kept { favorites, note }
}

/// Keeps `favorites` in `store`, or says why it could not. A write that fails leaves what was
/// kept.
pub fn save_to(store: &dyn TextStore, favorites: &Favorites) -> io::Result<()> {
    let text = serde_json::to_string_pretty(&serde_json::json!({ "favorites": &favorites.0 }))?;
    store.set(FILE, &text)
}

#[cfg(test)]
mod tests;
