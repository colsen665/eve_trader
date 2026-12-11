//! What is different between a deal and the same haul after a re-check (ADR 0016).

use super::{AssetLine, Deal, Left, Line, Lot};
use crate::deals::fill::Sold;

/// The figures of one item that a person trading it acts on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figures {
    pub units: u64,
    pub highest_ask: f64,
    pub lowest_bid: f64,
    pub profit: f64,
}

impl Figures {
    fn of(line: &Line) -> Self {
        Self {
            units: line.units,
            highest_ask: line.highest_ask,
            lowest_bid: line.lowest_bid,
            profit: line.profit,
        }
    }
}

/// An item whose figures changed. Without figures before it is new in the cargo, and without
/// figures after it is no longer in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub type_id: i32,
    pub before: Option<Figures>,
    pub after: Option<Figures>,
}

/// The items that changed, those of `before` first. `after` is `None` for a haul that is gone.
pub fn changes(before: &Deal, after: Option<&Deal>) -> Vec<Change> {
    let after = after.map_or(&[][..], |deal| &deal.lines[..]);
    let found = differ(&before.lines, after, |line| line.type_id, Figures::of);
    let change = |(type_id, before, after)| Change {
        type_id,
        before,
        after,
    };
    found.into_iter().map(change).collect()
}

/// The entries of `before` and then those new in `after`, by `key`, with their figures on each
/// side where those differ.
fn differ<T, K: PartialEq + Copy, F: PartialEq>(
    before: &[T],
    after: &[T],
    key: impl Fn(&T) -> K,
    figures: impl Fn(&T) -> F,
) -> Vec<(K, Option<F>, Option<F>)> {
    let of = |entries: &[T], id: K| entries.iter().find(|it| key(it) == id).map(&figures);
    let new = after
        .iter()
        .filter(|entry| !before.iter().any(|old| key(old) == key(entry)));
    before
        .iter()
        .chain(new)
        .map(|entry| (key(entry), of(before, key(entry)), of(after, key(entry))))
        .filter(|(_, before, after)| before != after)
        .collect()
}

/// The figures of one type of a character's assets that a person carrying it acts on (ADR 0037).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssetFigures {
    pub units: u64,
    /// What the character holds of it at the source.
    pub held: u64,
    /// What a unit counts as costing.
    pub value: f64,
    pub lowest_bid: f64,
    pub profit: f64,
}

impl AssetFigures {
    fn of(line: &AssetLine) -> Self {
        Self {
            units: line.units,
            held: line.held,
            value: line.value,
            lowest_bid: line.lowest_bid,
            profit: line.profit,
        }
    }
}

/// A type of the assets whose figures changed. Without figures before it is new in the cargo, and
/// without figures after it is no longer in it: gone from the hangar, fewer than are carried, or no
/// longer worth carrying.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssetChange {
    pub type_id: i32,
    pub before: Option<AssetFigures>,
    pub after: Option<AssetFigures>,
}

/// The types of the assets that changed, those of `before` first. `after` is `None` for a haul
/// that is gone. A deal without assets has none, so assets that are no longer carried are all
/// reported.
pub fn asset_changes(before: &Deal, after: Option<&Deal>) -> Vec<AssetChange> {
    let lines = |deal: Option<&Deal>| -> Vec<AssetLine> {
        let assets = deal.and_then(|deal| deal.assets.as_ref());
        assets.map_or_else(Vec::new, |assets| assets.lines.clone())
    };
    let found = differ(
        &lines(Some(before)),
        &lines(after),
        |line| line.type_id,
        AssetFigures::of,
    );
    let change = |(type_id, before, after)| AssetChange {
        type_id,
        before,
        after,
    };
    found.into_iter().map(change).collect()
}

/// The figures of a contract that a person buying it acts on: its profit, and for each item, the
/// units carried and what they sell to (ADR 0030).
#[derive(Debug, Clone, PartialEq)]
pub struct LotFigures {
    pub profit: f64,
    /// By type, and a blueprint copy after the type's other units.
    pub items: Vec<LotItemFigures>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LotItemFigures {
    pub type_id: i32,
    pub blueprint_copy: bool,
    pub carried: u64,
    pub bids: Vec<Sold>,
}

impl LotFigures {
    fn of(lot: &Lot) -> Self {
        let mut items: Vec<LotItemFigures> = lot
            .items
            .iter()
            // A rig left as lost carries nothing and shares its type with the rig that is carried.
            .filter(|item| item.left != Some(Left::RigLost))
            .map(|item| LotItemFigures {
                type_id: item.type_id,
                blueprint_copy: item.blueprint_copy,
                carried: item.carried,
                bids: item.bids.clone(),
            })
            .collect();
        items.sort_by_key(|item| (item.type_id, item.blueprint_copy));
        Self {
            profit: lot.profit,
            items,
        }
    }
}

/// A contract whose figures changed. Without figures before it is new in the deal, and without
/// figures after it is no longer in it: gone from the listing, or no longer worth buying.
#[derive(Debug, Clone, PartialEq)]
pub struct LotChange {
    pub contract_id: i64,
    pub before: Option<LotFigures>,
    pub after: Option<LotFigures>,
}

/// The contracts that changed, those of `before` first. `after` is `None` for a haul that is gone.
pub fn lot_changes(before: &Deal, after: Option<&Deal>) -> Vec<LotChange> {
    let after = after.map_or(&[][..], |deal| &deal.lots[..]);
    let key = |lot: &Lot| lot.contract_id;
    let found = differ(&before.lots, after, key, LotFigures::of);
    let change = |(contract_id, before, after)| LotChange {
        contract_id,
        before,
        after,
    };
    found.into_iter().map(change).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deals::flags::Flags;
    use crate::deals::{Extra, LotItem, Spot};

    fn line(type_id: i32, units: u64, profit: f64) -> Line {
        Line {
            type_id,
            units,
            cost: 1.0,
            sale: 2.0,
            profit,
            volume: 1.0,
            highest_ask: 10.0,
            lowest_bid: 20.0,
            bids: Vec::new(),
            flags: Flags::default(),
        }
    }

    fn deal(lines: Vec<Line>) -> Deal {
        let spot = Spot {
            system: 1,
            location: 1,
        };
        Deal {
            from: spot,
            to: spot,
            jumps: 1,
            cost: 1.0,
            sale: 2.0,
            profit: 1.0,
            extra: Extra::default(),
            min_item_roi: 0.0,
            volume: 1.0,
            lines,
            lots: Vec::new(),
            assets: None,
            as_of: None,
            flags: Flags::default(),
            own_tax: None,
            others: Vec::new(),
        }
    }

    #[test]
    fn only_what_changed_is_listed() {
        let before = deal(vec![line(1, 5, 9.0), line(2, 5, 8.0), line(3, 5, 7.0)]);
        let after = deal(vec![line(4, 1, 99.0), line(1, 5, 9.0), line(3, 4, 7.0)]);
        let found = changes(&before, Some(&after));
        let shown: Vec<_> = found
            .iter()
            .map(|it| {
                let units = |figures: Option<Figures>| figures.map(|it| it.units);
                (it.type_id, units(it.before), units(it.after))
            })
            .collect();
        assert_eq!(
            shown,
            [
                (2, Some(5), None),
                (3, Some(5), Some(4)),
                (4, None, Some(1))
            ]
        );
    }

    #[test]
    fn every_figure_counts_as_a_change() {
        let base = line(1, 5, 9.0);
        let variants = [
            Line {
                units: 6,
                ..base.clone()
            },
            Line {
                highest_ask: 11.0,
                ..base.clone()
            },
            Line {
                lowest_bid: 19.0,
                ..base.clone()
            },
            Line {
                profit: 8.0,
                ..base.clone()
            },
        ];
        for changed in variants {
            let after = deal(vec![changed]);
            assert_eq!(changes(&deal(vec![base.clone()]), Some(&after)).len(), 1);
        }
        let same = deal(vec![base.clone()]);
        assert!(changes(&same, Some(&same)).is_empty());
    }

    fn lot(contract_id: i64, carried: u64, profit: f64) -> Lot {
        let item = |type_id: i32, carried: u64| LotItem {
            type_id,
            units: 10,
            carried,
            needed: 0,
            sale: 0.0,
            volume: Some(1.0),
            blueprint_copy: false,
            left: None,
            assembled: 0,
            bids: vec![Sold {
                order_id: 1,
                units: carried,
                price: 20.0,
            }],
            flags: Flags::default(),
        };
        Lot {
            contract_id,
            price: 100.0,
            title: None,
            issuer_id: None,
            expires: 0,
            items: vec![item(1, carried), item(2, 0)],
            sale: 0.0,
            profit,
            volume: 0.0,
            viable: 0.0,
            total_volume: 0.0,
            flags: Flags::default(),
        }
    }

    fn with_lots(lots: Vec<Lot>) -> Deal {
        Deal {
            lots,
            ..deal(Vec::new())
        }
    }

    #[test]
    fn a_contract_that_changed_came_or_went_is_listed() {
        let before = with_lots(vec![lot(7, 5, 50.0), lot(8, 5, 50.0), lot(9, 5, 50.0)]);
        let after = with_lots(vec![lot(10, 1, 9.0), lot(7, 5, 50.0), lot(9, 4, 50.0)]);
        let found = lot_changes(&before, Some(&after));
        let shown: Vec<_> = found
            .iter()
            .map(|it| (it.contract_id, it.before.is_some(), it.after.is_some()))
            .collect();
        assert_eq!(
            shown,
            [(8, true, false), (9, true, true), (10, false, true)]
        );
        let gone = lot_changes(&before, None);
        assert_eq!(gone.len(), 3);
        assert!(gone.iter().all(|change| change.after.is_none()));
        assert!(lot_changes(&before, Some(&before)).is_empty());
    }

    #[test]
    fn a_contracts_profit_units_and_bids_each_count_as_a_change() {
        let base = lot(7, 5, 50.0);
        let mut moved = base.clone();
        moved.items[0].bids[0].order_id = 2;
        let mut lower = base.clone();
        lower.items[0].bids[0].price = 19.0;
        let mut copy = base.clone();
        copy.items[1].blueprint_copy = true;
        for changed in [lot(7, 4, 50.0), lot(7, 5, 49.0), moved, lower, copy] {
            let after = with_lots(vec![changed.clone()]);
            let found = lot_changes(&with_lots(vec![base.clone()]), Some(&after));
            assert_eq!(found.len(), 1, "{changed:?}");
        }
        // The order the items are listed in is no change.
        let mut turned = base.clone();
        turned.items.reverse();
        let after = with_lots(vec![turned]);
        assert!(lot_changes(&with_lots(vec![base]), Some(&after)).is_empty());
    }

    #[test]
    fn a_rig_left_as_lost_shares_no_entry_with_the_rig_of_its_type_that_is_carried() {
        // Type 1 is carried, and 10 more units of it are taken as fitted and lost.
        let mut base = lot(7, 5, 50.0);
        let mut lost = base.items[0].clone();
        (lost.carried, lost.left, lost.bids) = (0, Some(Left::RigLost), Vec::new());
        base.items.push(lost);
        let figures = LotFigures::of(&base);
        let types: Vec<(i32, u64)> = figures
            .items
            .iter()
            .map(|it| (it.type_id, it.carried))
            .collect();
        assert_eq!(types, [(1, 5), (2, 0)]);
        // So it is the carried one that a change of units is read from.
        let mut fewer = base.clone();
        fewer.items[0].carried = 4;
        let found = lot_changes(&with_lots(vec![base]), Some(&with_lots(vec![fewer])));
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn everything_of_a_haul_that_is_gone_has_changed() {
        let found = changes(&deal(vec![line(1, 5, 9.0), line(2, 5, 8.0)]), None);
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|change| change.after.is_none()));
    }
}
