//! A character's assets resolved to the station or structure they can be hauled from (ADR 0037):
//! each record's location chain is followed up to the station or structure, the items of the item
//! hangar and of the containers in it are kept, summed by character, place, and type, and the rest
//! are left out, each with a [`Reason`].
//!
//! What ESI's records look like is recalled and **unverified** until P19-3 measures it
//! (`src/esi/assets.rs`). In particular, which `location_flag` the contents of a container carry
//! is not known, so an item counts as in a container in the item hangar by what it sits in, never
//! by its own flag: its location is an item of the character's that is assembled, is not a ship by
//! the static data, and is itself in the item hangar at a station or structure. Which flag the
//! item hangar has, `Hangar`, and that an item at a structure has the structure's ID as its
//! location with the type `item`, are recalled as well.

use crate::esi::assets::{Asset, LocationType};
use crate::esi::markets::FIRST_STRUCTURE_ID;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The flag of a station's or structure's item hangar, as recalled.
pub const HANGAR: &str = "Hangar";

/// The most items a location chain is followed through above an item: an item in a container in
/// a ship's cargo is three. A chain longer than this is left out and not followed further.
pub const MOST_DEPTH: usize = 8;

/// The flags of a ship's fitting slots, by their start, as recalled; an item in a ship with one
/// of them is fitted.
const SLOTS: [&str; 6] = [
    "HiSlot",
    "MedSlot",
    "LoSlot",
    "RigSlot",
    "SubSystemSlot",
    "ServiceSlot",
];

/// Why an item is left out. An item gets the first that applies, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Reason {
    /// Its item ID came on an earlier record too, as on pages from different snapshots.
    Duplicate,
    BlueprintCopy,
    /// A quantity, type, or location not above 0: the item's own, or the location of the top of
    /// its chain.
    OddValue,
    /// Its location chain comes back to an item already in it.
    Loop,
    /// Its location chain is longer than [`MOST_DEPTH`].
    TooDeep,
    /// The top of its chain is in an item that none of the records read holds, with an ID below
    /// the structures': a page that failed, or ESI's records not as recalled.
    LocationNotRead,
    /// In space: the top of its chain has the location type `solar_system`.
    InSpace,
    /// The top of its chain has the location type `other`.
    OtherLocation,
    /// The top of its chain has a location type not known here.
    UnknownLocationType,
    ShipHangar,
    Deliveries,
    AssetSafety,
    /// A flag that starts with `Corp`, such as a corporation hangar's `CorpSAG1`.
    CorporationHangar,
    /// The top of its chain has another flag, or one not known here.
    OtherFlag,
    /// In a ship, with a fitting slot's flag.
    Fitted,
    /// In a ship, or in an item in one: its cargo, a bay, or a container there.
    InShip,
    /// In an item that is not in the item hangar itself, such as a container in a container.
    Nested,
    /// In an item that is not assembled, which no container is.
    InStack,
    /// An assembled item that holds others and is not a ship: a container itself.
    Container,
    /// An assembled item (`is_singleton`) that holds nothing, or a ship: its volume is not the
    /// packaged one.
    Assembled,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Duplicate => "listed twice",
            Self::BlueprintCopy => "a blueprint copy",
            Self::OddValue => "a quantity, type or location not above 0",
            Self::Loop => "a location chain that loops",
            Self::TooDeep => "a location chain too long",
            Self::LocationNotRead => "in an item not read",
            Self::InSpace => "in space",
            Self::OtherLocation => "at a location of the type other",
            Self::UnknownLocationType => "at a location of an unknown type",
            Self::ShipHangar => "in the ship hangar",
            Self::Deliveries => "in deliveries",
            Self::AssetSafety => "in asset safety",
            Self::CorporationHangar => "in a corporation hangar",
            Self::OtherFlag => "under another flag",
            Self::Fitted => "fitted to a ship",
            Self::InShip => "in a ship",
            Self::Nested => "in an item not in the item hangar",
            Self::InStack => "in an item not assembled",
            Self::Container => "a container",
            Self::Assembled => "assembled",
        }
    }
}

/// Where a character holds units of a type: a station's or structure's ID, by
/// [`FIRST_STRUCTURE_ID`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Holding {
    pub character: u64,
    pub location: i64,
    pub type_id: i32,
}

impl Holding {
    pub fn at_structure(&self) -> bool {
        self.location >= FIRST_STRUCTURE_ID
    }
}

/// How many records were left out for a reason, and their units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Count {
    pub records: u64,
    pub units: i64,
}

/// What [`resolve`] kept and left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolved {
    /// The units kept, summed by character, place, and type.
    pub kept: BTreeMap<Holding, i64>,
    /// The records kept, before they were summed.
    pub kept_records: u64,
    pub left_out: BTreeMap<Reason, Count>,
}

impl Resolved {
    /// Adds what `other` kept and left out, as of another character.
    pub fn absorb(&mut self, other: Resolved) {
        for (holding, units) in other.kept {
            let sum = self.kept.entry(holding).or_default();
            *sum = sum.saturating_add(units);
        }
        self.kept_records += other.kept_records;
        for (reason, count) in other.left_out {
            let sum = self.left_out.entry(reason).or_default();
            sum.records += count.records;
            sum.units = sum.units.saturating_add(count.units);
        }
    }
}

/// Resolves the assets of `character`, every record of its pages, with `is_ship` saying which
/// types are ships (from the static data; a type it does not know is taken as no ship).
pub fn resolve(character: u64, assets: &[Asset], is_ship: impl Fn(i32) -> bool) -> Resolved {
    let mut resolved = Resolved::default();
    for (asset, place) in assets.iter().zip(places(assets, is_ship)) {
        match place {
            Ok(location) => {
                let holding = Holding {
                    character,
                    location,
                    type_id: asset.type_id,
                };
                let sum = resolved.kept.entry(holding).or_default();
                *sum = sum.saturating_add(asset.quantity);
                resolved.kept_records += 1;
            }
            Err(reason) => {
                let count = resolved.left_out.entry(reason).or_default();
                count.records += 1;
                count.units = count.units.saturating_add(asset.quantity);
            }
        }
    }
    resolved
}

/// For each record of one character's `assets`, in their order, the station or structure it is
/// kept at, or why it is left out; `is_ship` as for [`resolve`].
pub fn places(assets: &[Asset], is_ship: impl Fn(i32) -> bool) -> Vec<Result<i64, Reason>> {
    let records = Records::new(assets);
    (0..assets.len())
        .map(|at| records.place(at, &is_ship))
        .collect()
}

/// The records of one character, indexed by item.
struct Records<'a> {
    assets: &'a [Asset],
    /// The first record of each item ID.
    by_item: HashMap<i64, usize>,
    /// The locations that are items of the records: those that hold something.
    holding: HashSet<i64>,
}

impl<'a> Records<'a> {
    fn new(assets: &'a [Asset]) -> Self {
        let mut by_item = HashMap::with_capacity(assets.len());
        for (at, asset) in assets.iter().enumerate() {
            by_item.entry(asset.item_id).or_insert(at);
        }
        let holding = assets
            .iter()
            .map(|asset| asset.location_id)
            .filter(|location| by_item.contains_key(location))
            .collect();
        Self {
            assets,
            by_item,
            holding,
        }
    }

    /// The items above the record `at`, from its own location up, or why the chain is not
    /// followed: it loops, or is longer than [`MOST_DEPTH`].
    fn chain(&self, at: usize) -> Result<Vec<&'a Asset>, Reason> {
        let mut seen = HashSet::from([self.assets[at].item_id]);
        let mut chain = Vec::new();
        let mut current = &self.assets[at];
        while let Some(&parent) = self.by_item.get(&current.location_id) {
            let parent = &self.assets[parent];
            if !seen.insert(parent.item_id) {
                return Err(Reason::Loop);
            }
            if chain.len() == MOST_DEPTH {
                return Err(Reason::TooDeep);
            }
            chain.push(parent);
            current = parent;
        }
        Ok(chain)
    }

    /// The station or structure the record `at` is kept at, or why it is left out.
    fn place(&self, at: usize, is_ship: &impl Fn(i32) -> bool) -> Result<i64, Reason> {
        let asset = &self.assets[at];
        if self.by_item.get(&asset.item_id) != Some(&at) {
            return Err(Reason::Duplicate);
        }
        if asset.is_blueprint_copy {
            return Err(Reason::BlueprintCopy);
        }
        if asset.quantity <= 0 || asset.type_id <= 0 || asset.location_id <= 0 {
            return Err(Reason::OddValue);
        }
        let chain = self.chain(at)?;
        let top = chain.last().copied().unwrap_or(asset);
        let location = top_location(top)?;
        top_flag(&top.location_flag)?;
        if let Some(ship) = chain.iter().position(|item| is_ship(item.type_id)) {
            let slot = SLOTS
                .iter()
                .any(|slot| asset.location_flag.starts_with(slot));
            return Err(match ship == 0 && slot {
                true => Reason::Fitted,
                false => Reason::InShip,
            });
        }
        if asset.is_singleton {
            return Err(
                match self.holding.contains(&asset.item_id) && !is_ship(asset.type_id) {
                    true => Reason::Container,
                    false => Reason::Assembled,
                },
            );
        }
        match chain[..] {
            [] => Ok(location),
            [container] if container.is_singleton => Ok(location),
            [_] => Err(Reason::InStack),
            _ => Err(Reason::Nested),
        }
    }
}

/// The station or structure at the top of a chain, from the location of its top item, which is no
/// item of the records.
fn top_location(top: &Asset) -> Result<i64, Reason> {
    if top.location_id <= 0 {
        return Err(Reason::OddValue);
    }
    match top.location_type {
        LocationType::Station => Ok(top.location_id),
        // An item ESI's records do not hold: a structure, as recalled, where its ID is in the
        // structures' range. Item IDs are recalled to be in that range too, so an item of a page
        // that failed would be taken for a structure; the search takes an asset at a structure
        // only where the scan has an order there (ADR 0037), which no item has.
        LocationType::Item if top.location_id >= FIRST_STRUCTURE_ID => Ok(top.location_id),
        LocationType::Item => Err(Reason::LocationNotRead),
        LocationType::SolarSystem => Err(Reason::InSpace),
        LocationType::Other => Err(Reason::OtherLocation),
        LocationType::Unknown => Err(Reason::UnknownLocationType),
    }
}

/// Whether the top of a chain is in the item hangar, or why not.
fn top_flag(flag: &str) -> Result<(), Reason> {
    match flag {
        HANGAR => Ok(()),
        "ShipHangar" => Err(Reason::ShipHangar),
        "Deliveries" => Err(Reason::Deliveries),
        "AssetSafety" => Err(Reason::AssetSafety),
        corporation if corporation.starts_with("Corp") => Err(Reason::CorporationHangar),
        _ => Err(Reason::OtherFlag),
    }
}

#[cfg(test)]
mod tests;
