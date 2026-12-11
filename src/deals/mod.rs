//! Finding profitable hauls in a snapshot of the market.

pub mod change;
pub mod fill;
pub mod flags;
pub mod search;
pub mod steady;
pub mod tax;

use fill::Sold;
use flags::Flags;
use std::collections::BTreeSet;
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
    /// The least return of each unit carried, as a share: its sale after tax less its price, over
    /// its price. A contract is held to it as a whole (ADR 0035). 0 for none, since every unit the
    /// fill takes earns something.
    pub min_item_roi: f64,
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
    /// Whether the market's sell orders are a source (ADR 0037). Without it, goods are bought
    /// only from contracts; the buy orders are used as before, and so are the sell orders that
    /// the bid filters compare with.
    pub market: bool,
    /// Whether the characters' assets that the scan read are a source (ADR 0037): each
    /// character's are filled with the market goods and contracts on their own, beside the deal
    /// without assets.
    pub assets: bool,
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

/// A public item exchange bought whole in a deal (ADR 0030): its price is paid, and only its items
/// worth carrying go in the hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    pub contract_id: i64,
    pub price: f64,
    pub title: Option<String>,
    pub issuer_id: Option<i64>,
    /// In unix seconds.
    pub expires: i64,
    /// Every item it gives, one per type and kind of blueprint: those carried in order of their
    /// sale value per m³, highest first, then those left behind, those with a usable bid at the
    /// place by the same order, and last those valued at 0.
    pub items: Vec<LotItem>,
    /// Of the carried items, before tax.
    pub sale: f64,
    /// Of the carried items after tax, less the price.
    pub profit: f64,
    /// Of the carried items, in m³.
    pub volume: f64,
    /// What pays: the smallest volume, taking the carried units in order of sale value per m³,
    /// whose sale after tax pays the price, the minimum profit, and the least return of a unit
    /// (ADR 0035).
    pub viable: f64,
    /// Of every item, by the static data; ESI's figure for the contract where an item's volume is
    /// not known (ADR 0030).
    pub total_volume: f64,
    pub flags: Flags,
}

/// The units of one type that a contract gives, and what is done with them.
#[derive(Debug, Clone, PartialEq)]
pub struct LotItem {
    pub type_id: i32,
    /// In the contract.
    pub units: u64,
    /// In the hold. The rest stay at the source.
    pub carried: u64,
    /// Of the carried units, those needed for the viable volume.
    pub needed: u64,
    /// Of the carried units, before tax.
    pub sale: f64,
    /// Of one unit, packaged, in m³. `None` where the static data does not know the type.
    pub volume: Option<f64>,
    /// A blueprint copy, which no buy order takes (ADR 0030).
    pub blueprint_copy: bool,
    /// Why units stay at the source, as the search decided it: `None` where all are carried. Where
    /// some are carried and some are not, it says why the rest are not.
    pub left: Option<Left>,
    /// Of the units, those of a ship, which ESI cannot say is assembled: an assembled one takes
    /// more room than its packaged volume says and has to be repackaged at the source (ADR 0030).
    pub assembled: u64,
    /// What is sold into each buy order.
    pub bids: Vec<Sold>,
    pub flags: Flags,
}

/// A character's assets carried in a deal (ADR 0037): one character a deal.
#[derive(Debug, Clone, PartialEq)]
pub struct Assets {
    pub character: u64,
    /// As the login named it, printable.
    pub name: String,
    /// The most profitable first.
    pub lines: Vec<AssetLine>,
}

impl Assets {
    /// What the assets carried count as costing, at the source's best bid after tax: part of the
    /// deal's cost, and not paid.
    pub fn cost(&self) -> f64 {
        self.lines.iter().map(|line| line.cost).sum()
    }
}

/// The units of one type a character holds at the source and carries (ADR 0037).
#[derive(Debug, Clone, PartialEq)]
pub struct AssetLine {
    pub type_id: i32,
    /// What the character holds of it at the source, of which `units` are carried.
    pub held: u64,
    pub units: u64,
    /// What a unit counts as costing: the best usable bid at the source after the sales tax
    /// there, or 0 with none. It is not paid, and spends nothing of the budget.
    pub value: f64,
    /// Of the units carried, at `value`.
    pub cost: f64,
    /// Before tax.
    pub sale: f64,
    pub profit: f64,
    pub volume: f64,
    /// The least a unit sells for.
    pub lowest_bid: f64,
    /// What is sold into each buy order.
    pub bids: Vec<Sold>,
    pub flags: Flags,
}

/// Why units of a contract's item stay at the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Left {
    /// No usable buy order takes the item at the place, bid filters included.
    NoBuyOrder,
    /// Buy orders take it, but the hold was full.
    NoRoom,
    /// A blueprint copy, which no buy order takes.
    BlueprintCopy,
    /// A rig taken as fitted to a ship of the contract, which repackaging destroys (a guess).
    RigLost,
}

impl Left {
    pub fn text(self) -> &'static str {
        match self {
            Self::NoBuyOrder => "no buy order",
            Self::NoRoom => "no room",
            Self::BlueprintCopy => "blueprint copy",
            Self::RigLost => "rig, taken as fitted: lost when repackaged",
        }
    }
}

/// What is done with a contract's item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LotUse {
    /// Some of its carried units are needed for the viable volume.
    Needed,
    /// Carried, though none of it is needed for the viable volume.
    Carried,
    /// None of it is carried: it stays at the source.
    Left,
}

impl LotUse {
    /// In words, so that a colour is not all that says it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Needed => "needed",
            Self::Carried => "carried",
            Self::Left => "left behind",
        }
    }
}

impl LotItem {
    /// Of the carried units, in m3, where the volume of a unit is known.
    pub fn carried_volume(&self) -> Option<f64> {
        self.volume.map(|each| each * self.carried as f64)
    }

    /// What to do about a ship, for the item's entry: `None` for an item that is not one.
    pub fn assembled_text(&self) -> Option<&'static str> {
        (self.assembled > 0).then_some("may be assembled: repackage at the source")
    }

    /// The use in words: for an item none of which is carried, the reason it is left.
    pub fn usage_text(&self) -> &'static str {
        match (self.usage(), self.left) {
            (LotUse::Left, Some(why)) => why.text(),
            (usage, _) => usage.text(),
        }
    }

    pub fn usage(&self) -> LotUse {
        match (self.carried, self.needed) {
            (0, _) => LotUse::Left,
            (_, 0) => LotUse::Carried,
            _ => LotUse::Needed,
        }
    }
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
    /// Of the goods alone, contracts included, and the assets' at what they would sell for at the
    /// source (ADR 0037), which is not paid.
    pub cost: f64,
    /// Before tax.
    pub sale: f64,
    /// After the tax and the extra cost.
    pub profit: f64,
    /// What the extra cost was figured from.
    pub extra: Extra,
    /// The least return of each unit carried that the deal was filled under, as a share (ADR
    /// 0035): `--min-item-roi`, or a higher one where the deal was filled again to meet
    /// `--min-roi`. A re-check fills under it, so that it holds the cargo the list found.
    pub min_item_roi: f64,
    pub volume: f64,
    /// The most profitable item first.
    pub lines: Vec<Line>,
    /// The contracts bought whole, the most profitable first. Their prices are in the cost, the
    /// sale of their carried items in the sale, and those items' volume in the volume.
    pub lots: Vec<Lot>,
    /// The assets of one character that the deal carries, which its cost, sale, profit and volume
    /// count; `None` for a deal without assets (ADR 0037).
    pub assets: Option<Assets>,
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

    /// The types of the items carried: the market lines', those of each contract's items that
    /// are carried, and the assets'. A type in two of them is one item. A re-check fetches a
    /// listing for each.
    pub fn carried_types(&self) -> BTreeSet<i32> {
        let lines = self.lines.iter().map(|line| line.type_id);
        let sold = self.lots.iter().flat_map(|lot| &lot.items);
        let sold = sold
            .filter(|item| item.carried > 0)
            .map(|item| item.type_id);
        let held = self.assets.iter().flat_map(|assets| &assets.lines);
        let held = held.map(|line| line.type_id);
        lines.chain(sold).chain(held).collect()
    }

    /// The character whose assets the deal carries, `None` for a deal without assets.
    pub fn character(&self) -> Option<u64> {
        self.assets.as_ref().map(|assets| assets.character)
    }

    /// The letters of the flags, and `C` after them when the deal buys a contract, then `A` when
    /// it carries a character's assets. `C` and `A` mark and do not warn, so they are not in
    /// [`Flags`], which `--hide-flagged` and the warnings read (ADR 0030, ADR 0037).
    pub fn letters(&self) -> String {
        let contract = if self.lots.is_empty() { "" } else { "C" };
        let assets = if self.assets.is_none() { "" } else { "A" };
        format!("{}{contract}{assets}", self.flags.letters())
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

/// Whether `sale`, after tax, returns at least `least` on `cost`: (sale − cost) / cost, as a
/// share. A cost of 0, as a contract's units have in the fill, returns anything (ADR 0035).
pub fn returns(sale: f64, cost: f64, least: f64) -> bool {
    sale - cost >= cost * least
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

    #[test]
    fn a_deal_is_marked_with_c_for_a_contract_and_a_for_assets_after_the_flags() {
        let spot = Spot {
            system: 1,
            location: 1,
        };
        let mut deal = Deal {
            from: spot,
            to: spot,
            jumps: 1,
            cost: 1.0,
            sale: 2.0,
            profit: 1.0,
            extra: Extra::default(),
            min_item_roi: 0.0,
            volume: 1.0,
            lines: Vec::new(),
            lots: Vec::new(),
            assets: None,
            as_of: None,
            flags: Flags::default(),
            own_tax: None,
            others: Vec::new(),
        };
        let lot = Lot {
            contract_id: 7,
            price: 1.0,
            title: None,
            issuer_id: None,
            expires: 0,
            items: Vec::new(),
            sale: 0.0,
            profit: 0.0,
            volume: 0.0,
            viable: 0.0,
            total_volume: 0.0,
            flags: Flags::default(),
        };
        let assets = Assets {
            character: 1,
            name: "Pilot".to_string(),
            lines: Vec::new(),
        };
        deal.lots = vec![lot];
        assert_eq!(deal.letters(), "C");
        deal.assets = Some(assets);
        assert_eq!(
            deal.letters(),
            "CA",
            "assets come after the contract's mark"
        );
        deal.lots.clear();
        assert_eq!(deal.letters(), "A");
        deal.flags = Flags {
            price: true,
            single: true,
            new: true,
            structure: true,
        };
        assert_eq!(deal.letters(), "P1NSA");
        // Neither mark is a flag: `--hide-flagged` and the warnings read `flags` alone.
        deal.flags = Flags::default();
        assert!(!deal.flags.any());
        deal.assets = None;
        assert_eq!(deal.letters(), "");
    }
}
