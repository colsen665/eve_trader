use super::*;
use crate::graph::tests::world;
use crate::options::Options;
use crate::text_store::MemoryTextStore;

/// A preset with every field of the form: texts as given, and the flag.
fn full(name: &str, structures: bool) -> Preset {
    let values = FIELDS.iter().map(|&field| match field.is_flag() {
        true => (field, Value::Flag(structures)),
        false => (field, Value::Text(format!("<{}>", field.key()))),
    });
    Preset::new(name, values)
}

fn text(preset: &Preset, field: Field) -> Option<&str> {
    match preset.value(field) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}

#[test]
fn a_preset_has_the_forms_twenty_fields_and_no_others() {
    assert_eq!(FIELDS.len(), 20);
    // The count of contracts is the last, after the assets' flag (ADR 0037), which follows the
    // contracts flag (ADR 0030), which follows the market's flag (ADR 0037), which follows the
    // structures'.
    assert_eq!(FIELDS[19], Field::ContractScanCount);
    assert_eq!(FIELDS[18], Field::Assets);
    assert_eq!(FIELDS[17], Field::Contracts);
    assert_eq!(FIELDS[16], Field::Market);
    assert_eq!(FIELDS[15], Field::Structures);
    // The extra costs follow the collateral (ADR 0034).
    let at = |field| FIELDS.iter().position(|it| *it == field);
    let collateral = at(Field::Collateral).unwrap();
    assert_eq!(at(Field::ExtraCost), Some(collateral + 1));
    assert_eq!(at(Field::ExtraCostPerJump), Some(collateral + 2));
    // The least return of each unit follows the minimum return of a deal (ADR 0035).
    assert_eq!(at(Field::MinItemRoi), Some(at(Field::MinRoi).unwrap() + 1));
    let bids = [Field::SkipBids, Field::MinBids, Field::Depth, Field::Sort];
    let mut values: Vec<(Field, Value)> = bids
        .into_iter()
        .map(|field| (field, Value::Text("1".into())))
        .collect();
    values.push((Field::HideFlagged, Value::Flag(true)));
    values.push((Field::IncludeNpcOrders, Value::Flag(true)));
    values.push((Field::Structures, Value::Flag(true)));
    values.push((Field::From, Value::Text(" Jita ".into())));
    let preset = Preset::new("a", values);
    for field in Field::ALL {
        let kept = preset.value(field);
        match field {
            Field::From => assert_eq!(kept, Some(&Value::Text(" Jita ".into()))),
            Field::Structures => assert_eq!(kept, Some(&Value::Flag(true))),
            _ => assert_eq!(kept, None, "{field:?}"),
        }
    }
}

#[test]
fn presets_read_back_by_name_in_the_order_saved() {
    let store = MemoryTextStore::default();
    assert_eq!(load_from(&store), Kept::default(), "nothing kept, no note");
    let mut presets = Presets::default();
    let mut empty = Preset::new("Empty", [(Field::Budget, Value::Text(String::new()))]);
    empty.values.insert(Field::Structures, Value::Flag(false));
    for preset in [full("Zeta", true), empty, full("Alpha", false)] {
        assert_eq!(presets.put(preset), Put::Added);
    }
    save_to(&store, &presets).unwrap();
    let file = store.get("presets.json").unwrap().unwrap();
    assert!(file.contains("\"structures\": false"), "{file}");
    assert!(file.contains("\"budget\": \"\""), "{file}");
    let read = load_from(&store);
    assert_eq!((&read.presets, &read.note), (&presets, &None));
    let names: Vec<&str> = read.presets.iter().map(|preset| &*preset.name).collect();
    assert_eq!(names, ["Zeta", "Empty", "Alpha"], "in the order saved");
    // The empty field is kept as empty, and the fields it lacks stay lacking.
    let empty = read.presets.named("Empty").unwrap();
    assert_eq!(text(empty, Field::Budget), Some(""));
    assert_eq!(empty.value(Field::Cargo), None);
    assert_eq!(empty.value(Field::Structures), Some(&Value::Flag(false)));
}

#[test]
fn the_contract_scan_count_round_trips_in_a_preset_and_an_older_preset_without_it_keeps_the_forms()
{
    let store = MemoryTextStore::default();
    let mut presets = Presets::default();
    let mut values: Vec<(Field, Value)> = vec![(Field::Cargo, Value::Text("60k".into()))];
    values.push((Field::ContractScanCount, Value::Text("1234".into())));
    presets.put(Preset::new("new", values));
    presets.put(Preset::new(
        "blank",
        [(Field::ContractScanCount, Value::Text(String::new()))],
    ));
    save_to(&store, &presets).unwrap();
    let file = store.get("presets.json").unwrap().unwrap();
    assert!(file.contains("\"contract-scan-count\": \"1234\""), "{file}");
    let read = load_from(&store);
    assert_eq!((&read.presets, &read.note), (&presets, &None));
    let new = read.presets.named("new").unwrap();
    assert_eq!(text(new, Field::ContractScanCount), Some("1234"));
    // An older file has no such key: the preset lacks the field, with no note.
    store
        .set(
            "presets.json",
            r#"{"presets": [{"name": "old", "fields": {"cargo": "60k", "contracts": true}}]}"#,
        )
        .unwrap();
    let read = load_from(&store);
    assert_eq!(read.note, None);
    let old = read.presets.named("old").unwrap();
    assert_eq!(old.value(Field::ContractScanCount), None);
    // Over saved settings that have a count, the older preset leaves it; one that has it, even
    // empty, replaces it (an empty field is the default).
    let mut saved = Settings::default();
    saved.set(Field::ContractScanCount, Some("77"));
    assert_eq!(old.over(&saved).get(Field::ContractScanCount), Some("77"));
    assert_eq!(new.over(&saved).get(Field::ContractScanCount), Some("1234"));
    let blank = presets.named("blank").unwrap();
    assert_eq!(blank.over(&saved).get(Field::ContractScanCount), None);
}

#[test]
fn the_least_return_of_a_unit_round_trips_in_a_preset_and_an_older_preset_without_it_keeps_the_forms()
 {
    let store = MemoryTextStore::default();
    let mut presets = Presets::default();
    let values = [
        (Field::Cargo, Value::Text("60k".into())),
        (Field::MinItemRoi, Value::Text("0.3".into())),
    ];
    presets.put(Preset::new("new", values));
    save_to(&store, &presets).unwrap();
    let file = store.get("presets.json").unwrap().unwrap();
    assert!(file.contains("\"min-item-roi\": \"0.3\""), "{file}");
    let read = load_from(&store);
    assert_eq!((&read.presets, &read.note), (&presets, &None));
    let new = read.presets.named("new").unwrap();
    assert_eq!(text(new, Field::MinItemRoi), Some("0.3"));
    // Read as the option is: 0.3% as a share.
    let statics = world(&[(1, 0.9, 1)], &[]);
    let options = Options::parse(&new.over(&Settings::default()), &statics, true).unwrap();
    assert_eq!(options.params.min_item_roi, 0.003);
    // A file from before the field has no such key: the preset lacks it, with no note, and the
    // saved settings under it keep theirs.
    store
        .set(
            "presets.json",
            r#"{"presets": [{"name": "old", "fields": {"cargo": "60k", "min-roi": "5"}}]}"#,
        )
        .unwrap();
    let read = load_from(&store);
    assert_eq!(read.note, None);
    let old = read.presets.named("old").unwrap();
    assert_eq!(old.value(Field::MinItemRoi), None);
    let mut saved = Settings::default();
    saved.set(Field::MinItemRoi, Some("2"));
    assert_eq!(old.over(&saved).get(Field::MinItemRoi), Some("2"));
    assert_eq!(new.over(&saved).get(Field::MinItemRoi), Some("0.3"));
}

#[test]
fn a_preset_saved_again_keeps_its_place_and_a_deleted_one_goes() {
    let mut presets = Presets::default();
    for name in ["a", "b", "c"] {
        presets.put(full(name, false));
    }
    let newer = Preset::new("b", [(Field::Cargo, Value::Text("1k".into()))]);
    assert_eq!(presets.put(newer.clone()), Put::Replaced);
    let names = |presets: &Presets| -> Vec<String> {
        presets.iter().map(|preset| preset.name.clone()).collect()
    };
    assert_eq!(names(&presets), ["a", "b", "c"]);
    assert_eq!(presets.get(1), Some(&newer), "the new fields");
    assert_eq!(presets.remove(0).unwrap().name, "a");
    assert_eq!(names(&presets), ["b", "c"]);
    assert_eq!(presets.remove(2), None, "one past the last");
    assert_eq!(presets.remove(5), None);
    assert_eq!(names(&presets), ["b", "c"]);
}

#[test]
fn a_damaged_file_is_not_used_and_is_said() {
    let store = MemoryTextStore::default();
    for text in ["", "{", "[]", "4", "{\"presets\": ", "{\"presets\": 3}"] {
        store.set("presets.json", text).unwrap();
        let kept = load_from(&store);
        assert_eq!(kept.presets, Presets::default(), "{text}");
        let note = kept.note.unwrap_or_default();
        assert!(
            note.starts_with("The saved presets are not used"),
            "{text}: {note}"
        );
    }
}

#[test]
fn what_cannot_be_used_of_a_file_is_left_out_and_said() {
    let store = MemoryTextStore::default();
    let file = r#"{"presets": [
        {"name": "Good", "fields": {"from": "S1", "cargo": 5, "structures": "yes",
                                    "budget": null, "depth": "9", "sort": 7}},
        {"fields": {"from": "S1"}},
        {"name": "  "},
        {"name": 4},
        "text",
        {"name": "Good", "fields": {"to": "S2"}},
        {"name": "Plain"},
        {"name": "Odd", "fields": [1]}
    ]}"#;
    store.set("presets.json", file).unwrap();
    let kept = load_from(&store);
    let names: Vec<&str> = kept.presets.iter().map(|preset| &*preset.name).collect();
    assert_eq!(names, ["Good", "Plain", "Odd"]);
    let good = kept.presets.named("Good").unwrap();
    assert_eq!(text(good, Field::From), Some("S1"));
    assert_eq!(good.value(Field::To), None, "the repeat is not used");
    for field in [Field::Cargo, Field::Structures, Field::Budget] {
        assert_eq!(good.value(field), None, "{field:?}");
    }
    for field in [Field::Depth, Field::Sort] {
        assert_eq!(good.value(field), None, "not a field of the form");
    }
    let note = kept.note.unwrap();
    for part in [
        "4 could not be read",
        "1 repeated a name",
        "'Good' has cargo of the wrong type",
        "'Good' has structures of the wrong type",
        "'Odd' has fields that are not an object",
    ] {
        assert!(note.contains(part), "{part} in {note}");
    }
    // A null, and a value of a field that is not the form's, are not noted.
    for part in ["budget", "depth", "sort"] {
        assert!(!note.contains(part), "{part} in {note}");
    }
}

#[test]
fn a_preset_saved_before_the_extra_costs_keeps_the_forms_values_for_them() {
    let store = MemoryTextStore::default();
    let file = r#"{"presets": [{"name": "old", "fields": {"cargo": "60k", "budget": ""}}]}"#;
    store.set("presets.json", file).unwrap();
    let kept = load_from(&store);
    assert_eq!(kept.note, None);
    let old = kept.presets.named("old").unwrap();
    assert_eq!(old.value(Field::ExtraCost), None);
    assert_eq!(old.value(Field::ExtraCostPerJump), None);
    let mut saved = Settings::default();
    saved.set(Field::ExtraCost, Some("2M"));
    saved.set(Field::ExtraCostPerJump, Some("150k"));
    saved.set(Field::Budget, Some("2B"));
    let settings = old.over(&saved);
    assert_eq!(settings.get(Field::ExtraCost), Some("2M"));
    assert_eq!(settings.get(Field::ExtraCostPerJump), Some("150k"));
    assert_eq!(
        settings.get(Field::Budget),
        None,
        "what it has goes over them"
    );
    // A preset with them keeps them, an empty one as the default.
    let new = Preset::new(
        "new",
        [
            (Field::ExtraCost, Value::Text("3M".into())),
            (Field::ExtraCostPerJump, Value::Text(String::new())),
        ],
    );
    let mut presets = Presets::default();
    assert_eq!(presets.put(new), Put::Added);
    save_to(&store, &presets).unwrap();
    let file = store.get("presets.json").unwrap().unwrap();
    assert!(file.contains("\"extra-cost\": \"3M\""), "{file}");
    assert!(file.contains("\"extra-cost-per-jump\": \"\""), "{file}");
    let read = load_from(&store);
    let settings = read.presets.named("new").unwrap().over(&saved);
    assert_eq!(settings.get(Field::ExtraCost), Some("3M"));
    assert_eq!(settings.get(Field::ExtraCostPerJump), None);
}

#[test]
fn a_file_of_another_version_is_read_for_what_it_has() {
    let store = MemoryTextStore::default();
    let file =
        r#"{"version": 9, "presets": [{"name": "n", "colour": 1, "fields": {"from": "S1"}}]}"#;
    store.set("presets.json", file).unwrap();
    let kept = load_from(&store);
    assert_eq!(kept.note, None);
    assert_eq!(
        text(kept.presets.named("n").unwrap(), Field::From),
        Some("S1")
    );
}

#[test]
fn a_store_that_refuses_the_write_is_an_error_and_keeps_what_it_had() {
    let mut presets = Presets::default();
    presets.put(Preset::new("a", [(Field::Cargo, Value::Text("1".into()))]));
    let store = MemoryTextStore::with_quota(160);
    save_to(&store, &presets).unwrap();
    presets.put(full("b", true));
    assert!(save_to(&store, &presets).is_err());
    let kept = load_from(&store);
    assert_eq!(kept.presets.len(), 1);
}

#[test]
fn names_are_shown_without_control_characters() {
    let preset = Preset::new("a\u{1b}[31mb\nc", []);
    assert_eq!(preset.shown(), "a\u{fffd}[31mb\u{fffd}c");
    let mut kept = Kept::default();
    kept.presets.put(preset);
    let said = pick(&kept, "x\ty").unwrap_err();
    assert!(said.contains("'x\u{fffd}y'") && said.contains("a\u{fffd}[31mb\u{fffd}c"));
    assert!(!said.contains('\u{1b}') && !said.contains('\n') && !said.contains('\t'));
}

#[test]
fn a_preset_over_settings_replaces_its_fields_and_keeps_the_rest() {
    let mut base = Settings::default();
    for (field, text) in [
        (Field::From, "S1"),
        (Field::Budget, "2B"),
        (Field::MaxJumps, "9"),
        (Field::Cargo, "60k"),
        (Field::Depth, "30"),
    ] {
        base.set(field, Some(text));
    }
    base.set_flag(Field::Structures, true);
    base.set_flag(Field::HideFlagged, true);
    let preset = Preset::new(
        "p",
        [
            (Field::From, Value::Text(" R1 ".into())),
            // Empty fields and a flag that is off are at their defaults.
            (Field::Budget, Value::Text("  ".into())),
            (Field::Structures, Value::Flag(false)),
            (Field::To, Value::Text("S1".into())),
        ],
    );
    let over = preset.over(&base);
    assert_eq!(over.get(Field::From), Some("R1"));
    assert_eq!(over.get(Field::To), Some("S1"));
    assert_eq!(over.get(Field::Budget), None, "empty clears the saved one");
    assert!(!over.has(Field::Structures), "off clears the saved one");
    assert_eq!(over.get(Field::MaxJumps), Some("9"), "a field it lacks");
    assert_eq!(over.get(Field::Cargo), Some("60k"));
    assert_eq!(over.get(Field::Depth), Some("30"), "not the form's");
    assert!(over.has(Field::HideFlagged));
}

#[test]
fn the_command_line_goes_over_the_preset_and_that_over_what_was_saved() {
    let mut saved = Settings::default();
    saved.set(Field::From, Some("S1"));
    saved.set(Field::Budget, Some("2B"));
    saved.set(Field::Depth, Some("30"));
    let preset = Preset::new(
        "p",
        [
            (Field::From, Value::Text("R1".into())),
            (Field::To, Value::Text("S1".into())),
            (Field::Cargo, Value::Text("60k".into())),
            (Field::Budget, Value::Text(String::new())),
        ],
    );
    let mut given = Settings::default();
    given.set(Field::Cargo, Some("1k"));
    let settings = starting(given.clone(), Some(&preset), &saved);
    assert_eq!(settings.get(Field::Cargo), Some("1k"), "the option wins");
    assert_eq!(
        settings.get(Field::From),
        Some("R1"),
        "the preset over saved"
    );
    assert_eq!(settings.get(Field::To), Some("S1"));
    assert_eq!(settings.get(Field::Budget), None, "empty over saved");
    assert_eq!(
        settings.get(Field::Depth),
        Some("30"),
        "saved, where it is not the form's"
    );
    let without = starting(given, None, &saved);
    assert_eq!(without.get(Field::From), Some("S1"));
    assert_eq!(without.get(Field::Cargo), Some("1k"));
    // Read as a report reads it, from the defaults, the preset's fields are the options.
    let statics = world(&[(1, 0.9, 1)], &[]);
    let report = starting(Settings::default(), Some(&preset), &Settings::default());
    let options = Options::parse(&report, &statics, true).unwrap();
    assert_eq!(options.params.limits.cargo, 60_000.0);
    assert!(options.params.limits.budget.is_infinite());
    let mut other = Settings::default();
    other.set(Field::Cargo, Some("1k"));
    let options = Options::parse(
        &starting(other, Some(&preset), &Settings::default()),
        &statics,
        true,
    );
    assert_eq!(options.unwrap().params.limits.cargo, 1_000.0);
}

#[test]
fn an_unknown_name_is_an_error_that_names_the_presets() {
    let mut kept = Kept::default();
    let said = pick(&kept, "Nope").unwrap_err();
    assert!(
        said.contains("'Nope'") && said.contains("none is saved"),
        "{said}"
    );
    kept.presets.put(full("Alpha", false));
    kept.presets.put(full("Beta", false));
    let said = pick(&kept, "Nope").unwrap_err();
    assert!(
        said.contains("'Nope'") && said.contains("Alpha, Beta"),
        "{said}"
    );
    assert_eq!(pick(&kept, "Beta").unwrap().name, "Beta");
    assert_eq!(
        pick(&kept, " Beta ").unwrap().name,
        "Beta",
        "trimmed, as saved"
    );
    assert!(pick(&kept, "beta").is_err(), "exactly");
    // A file that could not be used is the reason none is found.
    let store = MemoryTextStore::default();
    store.set("presets.json", "{").unwrap();
    let said = pick(&load_from(&store), "Alpha").unwrap_err();
    assert!(
        said.contains("not used") && said.contains("damaged"),
        "{said}"
    );
}

// Native only: files.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn presets_in_the_configuration_directory_read_back() {
    use crate::esi::cache::scratch_dir;
    let dir = scratch_dir("presets_files");
    assert_eq!(load(&dir), Kept::default());
    let mut presets = Presets::default();
    presets.put(full("One", true));
    presets.put(full("Two", false));
    save_to(&crate::text_store::FileStore::new(&dir), &presets).unwrap();
    assert!(dir.join("presets.json").is_file());
    assert_eq!(load(&dir).presets, presets);
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        1,
        "no temporary file"
    );
    std::fs::write(dir.join("presets.json"), "{").unwrap();
    assert!(load(&dir).note.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn names_are_trimmed_where_they_are_made_and_read_so_they_can_be_picked() {
    assert_eq!(Preset::new("  Run  ", []).name, "Run");
    let store = MemoryTextStore::default();
    let file = r#"{"presets": [{"name": "  Padded "}, {"name": "Padded"}, {"name": "Other"}]}"#;
    store.set("presets.json", file).unwrap();
    let kept = load_from(&store);
    let names: Vec<&str> = kept.presets.iter().map(|preset| &*preset.name).collect();
    assert_eq!(
        names,
        ["Padded", "Other"],
        "the same name once trimmed is a repeat"
    );
    assert!(kept.note.as_deref().unwrap().contains("1 repeated a name"));
    for asked in ["Padded", "  Padded ", "Padded\t"] {
        assert_eq!(pick(&kept, asked).unwrap().name, "Padded", "{asked:?}");
    }
    // Saved again, the file has the trimmed name.
    save_to(&store, &kept.presets).unwrap();
    assert!(
        !store
            .get("presets.json")
            .unwrap()
            .unwrap()
            .contains("  Padded")
    );
}

#[test]
fn a_preset_is_added_only_where_its_name_is_free() {
    let mut presets = Presets::default();
    assert!(presets.add(Preset::new("a", [(Field::Cargo, Value::Text("1".into()))])));
    assert!(!presets.add(Preset::new("a", [(Field::Cargo, Value::Text("2".into()))])));
    assert_eq!(presets.len(), 1);
    assert_eq!(text(presets.get(0).unwrap(), Field::Cargo), Some("1"));
}

#[test]
fn the_market_is_kept_in_a_preset_and_a_preset_without_it_leaves_it_as_it_was() {
    let store = MemoryTextStore::default();
    let mut presets = Presets::default();
    presets.put(Preset::new("Off", [(Field::Market, Value::Flag(false))]));
    presets.put(Preset::new("On", [(Field::Market, Value::Flag(true))]));
    presets.put(Preset::new(
        "Old",
        [(Field::Budget, Value::Text("1B".into()))],
    ));
    save_to(&store, &presets).unwrap();
    let file = store.get("presets.json").unwrap().unwrap();
    assert!(file.contains("\"market\": false"), "{file}");
    assert!(file.contains("\"market\": true"), "{file}");
    assert!(!file.contains("no-market"), "{file}");
    let read = load_from(&store);
    assert_eq!((&read.presets, &read.note), (&presets, &None));
    let off = read.presets.named("Off").unwrap();
    assert_eq!(off.value(Field::Market), Some(&Value::Flag(false)));
    let none = Settings::default();
    assert!(!off.over(&none).flag(Field::Market), "market off");
    let mut base = Settings::default();
    base.set_flag(Field::Market, false);
    let on = read.presets.named("On").unwrap();
    assert!(
        on.over(&base).flag(Field::Market),
        "market on over a base that had it off"
    );
    // A preset made before the field existed lacks it and keeps what the base has (ADR 0033).
    let old = read.presets.named("Old").unwrap();
    assert_eq!(old.value(Field::Market), None);
    assert!(
        old.over(&none).flag(Field::Market),
        "on, as the defaults have it"
    );
    assert!(
        !old.over(&base).flag(Field::Market),
        "off, as the base had it"
    );
    // A value of the wrong type is left out of its preset, which then keeps the base's.
    store
        .set(
            "presets.json",
            r#"{"presets": [{"name": "W", "fields": {"market": "no"}}]}"#,
        )
        .unwrap();
    let read = load_from(&store);
    assert_eq!(read.presets.named("W").unwrap().value(Field::Market), None);
    assert!(read.note.unwrap().contains("market"));
}

#[test]
fn assets_are_kept_in_a_preset_and_a_preset_without_them_leaves_them_as_they_were() {
    let store = MemoryTextStore::default();
    let mut presets = Presets::default();
    presets.put(Preset::new("On", [(Field::Assets, Value::Flag(true))]));
    presets.put(Preset::new("Off", [(Field::Assets, Value::Flag(false))]));
    presets.put(Preset::new(
        "Old",
        [(Field::Budget, Value::Text("1B".into()))],
    ));
    save_to(&store, &presets).unwrap();
    let file = store.get("presets.json").unwrap().unwrap();
    assert!(file.contains("\"assets\": true"), "{file}");
    assert!(file.contains("\"assets\": false"), "{file}");
    let read = load_from(&store);
    assert_eq!((&read.presets, &read.note), (&presets, &None));
    let none = Settings::default();
    let mut on_base = Settings::default();
    on_base.set_flag(Field::Assets, true);
    let on = read.presets.named("On").unwrap();
    assert!(on.over(&none).flag(Field::Assets));
    let off = read.presets.named("Off").unwrap();
    assert!(!off.over(&on_base).flag(Field::Assets));
    // A preset made before the field existed lacks it and keeps what the base has (ADR 0033).
    let old = read.presets.named("Old").unwrap();
    assert_eq!(old.value(Field::Assets), None);
    assert!(
        !old.over(&none).flag(Field::Assets),
        "off, as the defaults have it"
    );
    assert!(
        old.over(&on_base).flag(Field::Assets),
        "on, as the base had it"
    );
    // A value of the wrong type is left out of its preset.
    store
        .set(
            "presets.json",
            r#"{"presets": [{"name": "W", "fields": {"assets": "yes"}}]}"#,
        )
        .unwrap();
    let read = load_from(&store);
    assert_eq!(read.presets.named("W").unwrap().value(Field::Assets), None);
    assert!(read.note.unwrap().contains("assets"));
}
