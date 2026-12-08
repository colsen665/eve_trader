//! Finding profitable hauls in a snapshot of the market.

pub mod change;
pub mod fill;
pub mod flags;
pub mod search;
pub mod steady;
pub mod tax;

use fill::Sold;
use flags::Flags;
use steady::BidFilter;
use tax::OwnTax;

/// The base sales tax, and how much of it each level of Accounting removes. From sources dated
/// 2025, not checked in the current game (ADR 0004).
const BASE_TAX: f64 = 0.075;
const ACCOUNTING_PER_LEVEL: f64 = 0.11;

pub fn sales_tax(accounting: u8) -> f64 {
    BASE_TAX * (1.0 - ACCOUNTING_PER_LEVEL * f64::from(accounting.min(5)))
}

/// What decides a deal's place in the list. Higher is better in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    ProfitPerJump,
    Profit,
    Roi,
    ProfitPerM3,
}

impl SortKey {
    pub const ALL: [Self; 4] = [
        Self::ProfitPerJump,
        Self::Profit,
        Self::Roi,
        Self::ProfitPerM3,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ProfitPerJump => "jump",
            Self::Profit => "profit",
            Self::Roi => "roi",
            Self::ProfitPerM3 => "m3",
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let found = Self::ALL
            .into_iter()
            .find(|key| text.trim().eq_ignore_ascii_case(key.name()));
        found.ok_or_else(|| format!("'{text}' is not a sort. Use jump, profit, roi, or m3"))
    }
}

/// The limits of one haul.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// In m³.
    pub cargo: f64,
    /// The most the goods may cost. Infinite without a limit.
    pub budget: f64,
    /// The most they may sell for, before tax. Infinite without a limit.
    pub collateral: f64,
}

/// What a haul costs besides its goods and the sales tax (ADR 0034). It is paid apart from the
/// budget, and counts in the profit and the return.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Extra {
    /// For each haul.
    pub fixed: f64,
    /// For each of the haul's jumps.
    pub per_jump: f64,
}

impl Extra {
    /// What the jumps cost: none for a haul within one system.
    pub fn for_jumps(&self, jumps: u16) -> f64 {
        self.per_jump * f64::from(jumps)
    }

    /// The whole extra of a haul of `jumps`.
    pub fn of(&self, jumps: u16) -> f64 {
        self.fixed + self.for_jumps(jumps)
    }

    /// Whether there is none: both amounts 0.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub limits: Limits,
    /// Taken from each haul's profit.
    pub extra: Extra,
    /// The share of the sale that goes to sales tax, where a station has none of its own.
    pub tax: f64,
    pub min_profit: f64,
    /// As a share, 0.05 for 5%.
    pub min_roi: f64,
    pub sort: SortKey,
    /// How many deals to find.
    pub depth: usize,
    /// Leaves flagged items out of every cargo.
    pub hide_flagged: bool,
    /// Which bids a cargo may count on.
    pub bids: BidFilter,
    /// Lets NPC buy orders take part (ADR 0029). Without it they are neither sold to nor counted
    /// by the bid filters. NPC sell orders are always used.
    pub include_npc: bool,
}

impl Params {
    /// Whether a buy order may be sold to and counted by the bid filters: an NPC's only with
    /// `include_npc` (ADR 0029).
    pub fn sells_to(&self, order: &crate::esi::markets::MarketOrder) -> bool {
        self.include_npc || !order.npc
    }
}

/// One item of a cargo.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub type_id: i32,
    pub units: u64,
    pub cost: f64,
    /// Before tax.
    pub sale: f64,
    pub profit: f64,
    pub volume: f64,
    /// The most paid for a unit, which is the price to buy up to.
    pub highest_ask: f64,
    /// The least a unit sells for, which is the price to sell down to.
    pub lowest_bid: f64,
    /// What is sold into each buy order.
    pub bids: Vec<Sold>,
    pub flags: Flags,
}

/// A place in a system.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Spot {
    pub system: i32,
    pub location: i64,
}

impl Spot {
    /// Whether the place is a player structure.
    pub fn in_structure(&self) -> bool {
        self.location >= crate::esi::markets::FIRST_STRUCTURE_ID
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Deal {
    pub from: Spot,
    pub to: Spot,
    pub jumps: u16,
    /// Of the goods alone.
    pub cost: f64,
    /// Before tax.
    pub sale: f64,
    /// After the tax and the extra cost.
    pub profit: f64,
    /// What the extra cost was figured from.
    pub extra: Extra,
    pub volume: f64,
    /// The most profitable item first.
    pub lines: Vec<Line>,
    /// When ESI took the oldest of the books used, in unix seconds.
    pub as_of: Option<i64>,
    pub flags: Flags,
    /// The sales tax where it is delivered, when it is not the usual one.
    pub own_tax: Option<OwnTax>,
    /// Other places where the same buy orders are filled.
    pub others: Vec<Other>,
}

/// Another place to deliver a deal to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Other {
    pub to: Spot,
    pub jumps: u16,
    /// Of the cargo for this place, at the tax there, less the extra cost of its own jumps.
    pub profit: f64,
    /// As in [`Deal`].
    pub own_tax: Option<OwnTax>,
}

impl Deal {
    pub fn per_jump(&self) -> f64 {
        per_jump(self.profit, self.jumps)
    }

    /// The goods and the extra cost.
    pub fn total_cost(&self) -> f64 {
        self.cost + self.extra.of(self.jumps)
    }

    /// The parts of the cost where there is an extra cost: the goods, the fixed extra, and the
    /// extra of the haul's jumps. `None` without one, when the cost is the goods'.
    pub fn cost_parts(&self) -> Option<[f64; 3]> {
        let extra = &self.extra;
        (!extra.is_none()).then(|| [self.cost, extra.fixed, extra.for_jumps(self.jumps)])
    }

    pub fn roi(&self) -> f64 {
        self.profit / self.total_cost()
    }

    pub fn meets_minimums(&self, params: &Params) -> bool {
        self.profit >= params.min_profit && self.roi() >= params.min_roi
    }

    /// Infinite for a cargo of items that take no room.
    pub fn per_m3(&self) -> f64 {
        self.profit / self.volume
    }

    pub fn key(&self, sort: SortKey) -> f64 {
        match sort {
            SortKey::ProfitPerJump => self.per_jump(),
            SortKey::Profit => self.profit,
            SortKey::Roi => self.roi(),
            SortKey::ProfitPerM3 => self.per_m3(),
        }
    }
}

/// A haul within one system counts as one jump.
pub fn per_jump(profit: f64, jumps: u16) -> f64 {
    profit / f64::from(jumps.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sales_tax_falls_with_accounting() {
        assert_eq!(sales_tax(0), 0.075);
        assert!((sales_tax(4) - 0.042).abs() < 1e-12);
        assert!((sales_tax(5) - 0.03375).abs() < 1e-12);
        assert_eq!(sales_tax(9), sales_tax(5));
    }

    #[test]
    fn no_jumps_count_as_one() {
        assert_eq!(per_jump(10.0, 0), 10.0);
        assert_eq!(per_jump(10.0, 5), 2.0);
    }

    #[test]
    fn every_sort_is_read_by_its_name() {
        for key in SortKey::ALL {
            assert_eq!(SortKey::parse(&key.name().to_uppercase()), Ok(key));
        }
        assert!(SortKey::parse("best").is_err());
    }
}
