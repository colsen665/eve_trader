use super::*;

const STATION: i64 = 60_003_760;
const STRUCTURE: i64 = 1_035_466_617_946;
const TRITANIUM: i32 = 34;
const PYERITE: i32 = 35;
const RIFTER: i32 = 587;
const CONTAINER: i32 = 3_467;
const MODULE: i32 = 3_001;
const CHARACTER: u64 = 2_112_000_001;

fn is_ship(type_id: i32) -> bool {
    type_id == RIFTER
}

/// A record: its item, type and quantity, its location and its type, its flag, and whether it is
/// assembled.
fn asset(
    item_id: i64,
    type_id: i32,
    quantity: i64,
    location: (i64, LocationType),
    flag: &str,
    is_singleton: bool,
) -> Asset {
    Asset {
        item_id,
        type_id,
        quantity,
        location_id: location.0,
        location_type: location.1,
        location_flag: flag.to_string(),
        is_singleton,
        is_blueprint_copy: false,
    }
}

fn at_station(item_id: i64, type_id: i32, quantity: i64, flag: &str) -> Asset {
    asset(
        item_id,
        type_id,
        quantity,
        (STATION, LocationType::Station),
        flag,
        false,
    )
}

/// In the item `holder`.
fn inside(item_id: i64, type_id: i32, quantity: i64, holder: i64, flag: &str) -> Asset {
    asset(
        item_id,
        type_id,
        quantity,
        (holder, LocationType::Item),
        flag,
        false,
    )
}

fn assembled(mut asset: Asset) -> Asset {
    asset.is_singleton = true;
    asset
}

/// What each record is, by its item ID.
fn places_by_item(assets: &[Asset]) -> Vec<(i64, Result<i64, Reason>)> {
    assets
        .iter()
        .map(|asset| asset.item_id)
        .zip(places(assets, is_ship))
        .collect()
}

#[test]
fn the_item_hangar_and_a_container_there_are_kept_and_summed_by_type() {
    let box_id = 1_000_000_000_100;
    let assets = [
        at_station(1, TRITANIUM, 100, "Hangar"),
        at_station(2, TRITANIUM, 50, "Hangar"),
        assembled(at_station(box_id, CONTAINER, 1, "Hangar")),
        // The flags of a container's contents are not known; these are guesses, and neither
        // decides.
        inside(4, PYERITE, 20, box_id, "Unlocked"),
        inside(5, TRITANIUM, 5, box_id, "SomethingElse"),
    ];
    let resolved = resolve(CHARACTER, &assets, is_ship);
    let holding = |type_id| Holding {
        character: CHARACTER,
        location: STATION,
        type_id,
    };
    assert_eq!(
        resolved.kept,
        BTreeMap::from([(holding(TRITANIUM), 155), (holding(PYERITE), 20)])
    );
    assert_eq!(resolved.kept_records, 4);
    assert_eq!(
        resolved.left_out,
        BTreeMap::from([(
            Reason::Container,
            Count {
                records: 1,
                units: 1
            }
        )])
    );
    assert!(!holding(TRITANIUM).at_structure());
}

#[test]
fn an_item_at_a_structure_is_kept_with_the_structures_id() {
    let box_id = 1_000_000_000_200;
    let assets = [
        asset(
            1,
            TRITANIUM,
            9,
            (STRUCTURE, LocationType::Item),
            "Hangar",
            false,
        ),
        assembled(asset(
            box_id,
            CONTAINER,
            1,
            (STRUCTURE, LocationType::Item),
            "Hangar",
            true,
        )),
        inside(3, TRITANIUM, 1, box_id, "Unlocked"),
    ];
    let resolved = resolve(CHARACTER, &assets, is_ship);
    let holding = Holding {
        character: CHARACTER,
        location: STRUCTURE,
        type_id: TRITANIUM,
    };
    assert_eq!(resolved.kept, BTreeMap::from([(holding, 10)]));
    assert!(holding.at_structure());
}

#[test]
fn each_item_left_out_has_its_reason() {
    let ship = 1_000_000_000_300;
    let cargo_box = 1_000_000_000_301;
    let stack = 1_000_000_000_302;
    let mut copy = assembled(at_station(15, 691, 1, "Hangar"));
    copy.is_blueprint_copy = true;
    let assets = [
        assembled(at_station(ship, RIFTER, 1, "Hangar")),
        assembled(inside(7, MODULE, 1, ship, "HiSlot0")),
        inside(8, TRITANIUM, 7, ship, "Cargo"),
        assembled(inside(cargo_box, CONTAINER, 1, ship, "Cargo")),
        inside(10, TRITANIUM, 3, cargo_box, "Unlocked"),
        at_station(11, TRITANIUM, 1, "ShipHangar"),
        at_station(12, TRITANIUM, 1, "Deliveries"),
        at_station(13, TRITANIUM, 1, "AssetSafety"),
        at_station(14, TRITANIUM, 1, "CorpSAG1"),
        copy,
        assembled(at_station(16, 33_475, 1, "Hangar")),
        at_station(21, TRITANIUM, 1, "SomethingNew"),
        asset(
            22,
            TRITANIUM,
            1,
            (STATION, LocationType::Unknown),
            "Hangar",
            false,
        ),
        asset(
            23,
            TRITANIUM,
            1,
            (30_000_142, LocationType::SolarSystem),
            "Hangar",
            false,
        ),
        asset(
            24,
            TRITANIUM,
            1,
            (STATION, LocationType::Other),
            "Hangar",
            false,
        ),
        inside(25, TRITANIUM, 1, 5_000_000, "Hangar"),
        at_station(1, TRITANIUM, 4, "Hangar"),
        at_station(1, TRITANIUM, 4, "Hangar"),
        at_station(27, TRITANIUM, 0, "Hangar"),
        at_station(stack, TRITANIUM, 2, "Hangar"),
        inside(28, PYERITE, 1, stack, "Unlocked"),
        assembled(inside(29, RIFTER, 1, ship, "ShipHangar")),
    ];
    let expected = [
        (ship, Err(Reason::Assembled)),
        (7, Err(Reason::Fitted)),
        (8, Err(Reason::InShip)),
        (cargo_box, Err(Reason::InShip)),
        (10, Err(Reason::InShip)),
        (11, Err(Reason::ShipHangar)),
        (12, Err(Reason::Deliveries)),
        (13, Err(Reason::AssetSafety)),
        (14, Err(Reason::CorporationHangar)),
        (15, Err(Reason::BlueprintCopy)),
        (16, Err(Reason::Assembled)),
        (21, Err(Reason::OtherFlag)),
        (22, Err(Reason::UnknownLocationType)),
        (23, Err(Reason::InSpace)),
        (24, Err(Reason::OtherLocation)),
        (25, Err(Reason::LocationNotRead)),
        (1, Ok(STATION)),
        (1, Err(Reason::Duplicate)),
        (27, Err(Reason::OddValue)),
        (stack, Ok(STATION)),
        (28, Err(Reason::InStack)),
        (29, Err(Reason::InShip)),
    ];
    assert_eq!(places_by_item(&assets), expected);
    let resolved = resolve(CHARACTER, &assets, is_ship);
    assert_eq!(
        resolved.left_out[&Reason::InShip],
        Count {
            records: 4,
            units: 12
        }
    );
    assert_eq!(resolved.kept_records, 2);
}

#[test]
fn a_ship_the_static_data_does_not_know_is_taken_for_a_container() {
    // Inferred and unverified until P19-3: only the type tells a ship from a container.
    let ship = 1_000_000_000_400;
    let assets = [
        assembled(at_station(ship, RIFTER, 1, "Hangar")),
        inside(2, TRITANIUM, 7, ship, "Cargo"),
    ];
    assert_eq!(
        places(&assets, |_| false),
        [Err(Reason::Container), Ok(STATION)]
    );
}

#[test]
fn a_chain_that_loops_or_is_too_long_is_left_out_and_not_followed() {
    let looped = [
        inside(2_000, TRITANIUM, 1, 2_001, "Unlocked"),
        inside(2_001, TRITANIUM, 1, 2_000, "Unlocked"),
        inside(2_002, TRITANIUM, 1, 2_000, "Unlocked"),
        inside(2_003, TRITANIUM, 1, 2_003, "Unlocked"),
    ];
    assert!(
        places(&looped, is_ship)
            .iter()
            .all(|place| *place == Err(Reason::Loop))
    );
    // Item 3000 at the station, each next one in the one before; the last is MOST_DEPTH + 1 deep.
    let depth = MOST_DEPTH as i64 + 1;
    let mut chain = vec![assembled(at_station(3_000, CONTAINER, 1, "Hangar"))];
    for item in 3_001..=3_000 + depth {
        chain.push(assembled(inside(item, CONTAINER, 1, item - 1, "Unlocked")));
    }
    chain.last_mut().unwrap().is_singleton = false;
    let places = places(&chain, is_ship);
    assert_eq!(places[0], Err(Reason::Container));
    assert_eq!(places[1], Err(Reason::Container));
    assert!(
        places[2..chain.len() - 1]
            .iter()
            .all(|place| *place == Err(Reason::Container))
    );
    assert_eq!(*places.last().unwrap(), Err(Reason::TooDeep));
    // One less deep: followed to the top, and too deep to keep.
    chain.pop();
    chain.last_mut().unwrap().is_singleton = false;
    assert_eq!(
        *super::places(&chain, is_ship).last().unwrap(),
        Err(Reason::Nested)
    );
}

#[test]
fn odd_values_do_not_panic_and_sums_do_not_overflow() {
    let assets = [
        at_station(1, TRITANIUM, i64::MAX, "Hangar"),
        at_station(2, TRITANIUM, i64::MAX, "Hangar"),
        at_station(3, TRITANIUM, i64::MIN, "Hangar"),
        at_station(4, -5, 1, "Hangar"),
        asset(
            5,
            TRITANIUM,
            1,
            (-1, LocationType::Station),
            "Hangar",
            false,
        ),
        inside(6, TRITANIUM, 1, i64::MAX, "Hangar"),
        inside(7, TRITANIUM, 1, i64::MIN, "Hangar"),
        // A container whose own location is not above 0, and what it holds.
        assembled(asset(
            8,
            CONTAINER,
            1,
            (0, LocationType::Station),
            "Hangar",
            true,
        )),
        inside(9, TRITANIUM, 1, 8, "Unlocked"),
        at_station(10, TRITANIUM, 1, "Hangar"),
        inside(11, PYERITE, 1, 10, "Unlocked"),
    ];
    let resolved = resolve(CHARACTER, &assets, is_ship);
    let holding = Holding {
        character: CHARACTER,
        location: STATION,
        type_id: TRITANIUM,
    };
    // An item not read at an ID in the structures' range is taken for a structure, as any there.
    let far = Holding {
        location: i64::MAX,
        ..holding
    };
    assert_eq!(
        resolved.kept,
        BTreeMap::from([(holding, i64::MAX), (far, 1)])
    );
    assert_eq!(places(&assets, is_ship)[8], Err(Reason::OddValue));
    assert_eq!(resolved.left_out[&Reason::OddValue].records, 6);
    assert_eq!(resolved.left_out[&Reason::InStack].records, 1);
    let mut other = resolve(CHARACTER + 1, &assets, is_ship);
    other.absorb(resolved.clone());
    other.absorb(resolved.clone());
    assert_eq!(other.kept.len(), 4);
    assert_eq!(other.kept[&holding], i64::MAX, "summed without overflow");
    assert_eq!(other.kept_records, 3 * resolved.kept_records);
    assert_eq!(other.left_out[&Reason::OddValue].records, 18);
}

#[test]
fn every_reason_has_its_own_text() {
    let reasons = [
        Reason::Duplicate,
        Reason::BlueprintCopy,
        Reason::OddValue,
        Reason::Loop,
        Reason::TooDeep,
        Reason::LocationNotRead,
        Reason::InSpace,
        Reason::OtherLocation,
        Reason::UnknownLocationType,
        Reason::ShipHangar,
        Reason::Deliveries,
        Reason::AssetSafety,
        Reason::CorporationHangar,
        Reason::OtherFlag,
        Reason::Fitted,
        Reason::InShip,
        Reason::Nested,
        Reason::InStack,
        Reason::Container,
        Reason::Assembled,
    ];
    let texts: HashSet<&str> = reasons.iter().map(|reason| reason.as_str()).collect();
    assert_eq!(texts.len(), reasons.len());
}
