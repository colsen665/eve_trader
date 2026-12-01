//! Finding profitable hauls in a snapshot of the market.

pub mod fill;
pub mod flags;
pub mod search;
pub mod steady;

use fill::Sold;
use flags::Flags;
use steady::BidFilter;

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub limits: Limits,
    /// The share of the sale that goes to sales tax.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Spot {
    pub system: i32,
    pub location: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Deal {
    pub from: Spot,
    pub to: Spot,
    pub jumps: u16,
    pub cost: f64,
    /// Before tax.
    pub sale: f64,
    pub profit: f64,
    pub volume: f64,
    /// The most profitable item first.
    pub lines: Vec<Line>,
    /// When ESI took the oldest of the books used, in unix seconds.
    pub as_of: Option<i64>,
    pub flags: Flags,
    /// Other places where the same buy orders are filled, with the jumps and the profit there.
    pub others: Vec<(Spot, u16, f64)>,
}

impl Deal {
    pub fn per_jump(&self) -> f64 {
        per_jump(self.profit, self.jumps)
    }

    pub fn roi(&self) -> f64 {
        self.profit / self.cost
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
