//! What is different between a deal and the same haul after a re-check (ADR 0016).

use super::{Deal, Line};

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
    let lines = |deal: Option<&Deal>| deal.map_or(Vec::new(), |deal| deal.lines.clone());
    let after = lines(after);
    let figures = |lines: &[Line], type_id| {
        let line = lines.iter().find(|line| line.type_id == type_id);
        line.map(Figures::of)
    };
    let new = after.iter().filter(|line| {
        let known = |old: &Line| old.type_id == line.type_id;
        !before.lines.iter().any(known)
    });
    before
        .lines
        .iter()
        .chain(new)
        .map(|line| Change {
            type_id: line.type_id,
            before: figures(&before.lines, line.type_id),
            after: figures(&after, line.type_id),
        })
        .filter(|change| change.before != change.after)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deals::flags::Flags;
    use crate::deals::{Extra, Spot};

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
            volume: 1.0,
            lines,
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

    #[test]
    fn everything_of_a_haul_that_is_gone_has_changed() {
        let found = changes(&deal(vec![line(1, 5, 9.0), line(2, 5, 8.0)]), None);
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|change| change.after.is_none()));
    }
}
