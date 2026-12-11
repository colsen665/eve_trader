//! The filters form's fields kept under a name, to load again instead of typing them (ADR 0033).
//!
//! A [`Preset`] is a name and the text of each of the form's twenty [`FIELDS`] as it was typed,
//! an empty field included, so that loading one gives the same form. The bids form is not part of
//! it. The file is `presets.json`, read and written through a [`TextStore`] as `settings.json` is,
//! by name and in the order saved. The page does not read it: it offers no presets.

use crate::format::printable;
use crate::options::{Field, Said, Settings};
use crate::text_store::{TextStore, left_out, not_used, read_list};
use std::collections::BTreeMap;
use std::io;

const FILE: &str = "presets.json";

/// The fields of the filters form, in its order. A preset has these and no others.
pub const FIELDS: [Field; 20] = [
    Field::From,
    Field::To,
    Field::FromSecurity,
    Field::ToSecurity,
    Field::RouteSecurity,
    Field::Cargo,
    Field::Budget,
    Field::Collateral,
    Field::ExtraCost,
    Field::ExtraCostPerJump,
    Field::MaxJumps,
    Field::MinProfit,
    Field::MinRoi,
    Field::MinItemRoi,
    Field::Accounting,
    Field::Structures,
    Field::Market,
    Field::Contracts,
    Field::Assets,
    Field::ContractScanCount,
];

/// What a field held when a preset was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// The text as typed, which may be empty.
    Text(String),
    /// A flag, on or off.
    Flag(bool),
}

/// A name and the filters form's fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    values: BTreeMap<Field, Value>,
}

impl Preset {
    /// A preset of `name`, trimmed, with `values`. A value of a field that is not one of the
    /// form's [`FIELDS`] is left out: this is where a preset is held to the filters form.
    pub fn new(name: &str, values: impl IntoIterator<Item = (Field, Value)>) -> Self {
        Self {
            name: name.trim().to_string(),
            values: values
                .into_iter()
                .filter(|(field, _)| FIELDS.contains(field))
                .collect(),
        }
    }

    /// What `field` held, or `None` where the preset lacks it, as one made before the form had the
    /// field does.
    pub fn value(&self, field: Field) -> Option<&Value> {
        self.values.get(&field)
    }

    /// The name for the screen: control characters replaced, as the names of places are.
    pub fn shown(&self) -> String {
        printable(&self.name)
    }

    /// `base` with the preset's fields over it, as the form makes settings of what is typed: an
    /// empty field, or a flag that is off, is at its default. A field the preset lacks keeps what
    /// `base` has.
    #[must_use]
    pub fn over(&self, base: &Settings) -> Settings {
        let mut settings = base.clone();
        for (&field, value) in &self.values {
            match value {
                Value::Flag(on) => settings.set_flag(field, *on),
                Value::Text(text) => settings.set_typed(field, Some(text)),
            }
        }
        settings
    }
}

/// How [`Presets::put`] kept a preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Put {
    Added,
    /// It took the place of the one of its name, which stays where it was in the order.
    Replaced,
}

/// The presets in the order they were saved, each under a name of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Presets(Vec<Preset>);

impl Presets {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Preset> {
        self.0.iter()
    }

    pub fn get(&self, index: usize) -> Option<&Preset> {
        self.0.get(index)
    }

    /// The preset named `name`, exactly.
    pub fn named(&self, name: &str) -> Option<&Preset> {
        self.0.iter().find(|preset| preset.name == name)
    }

    /// Keeps `preset` at the end, unless one of its name is kept. Returns whether it was kept.
    pub fn add(&mut self, preset: Preset) -> bool {
        let taken = self.named(&preset.name).is_some();
        if !taken {
            self.0.push(preset);
        }
        !taken
    }

    /// Keeps `preset` at the end, or in the place of the one of its name.
    pub fn put(&mut self, preset: Preset) -> Put {
        match self.0.iter_mut().find(|kept| kept.name == preset.name) {
            Some(kept) => {
                *kept = preset;
                Put::Replaced
            }
            None => {
                self.0.push(preset);
                Put::Added
            }
        }
    }

    /// Takes out the preset at `index`.
    pub fn remove(&mut self, index: usize) -> Option<Preset> {
        (index < self.0.len()).then(|| self.0.remove(index))
    }
}

/// The presets kept in a store, and what could not be used of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    pub presets: Presets,
    pub note: Option<String>,
}

/// The preset `name` of `kept`, for `--preset`. A name that no preset has is an error that names
/// those there are, and says why where the file could not be used.
pub fn pick(kept: &Kept, name: &str) -> Result<Preset, String> {
    if let Some(preset) = kept.presets.named(name.trim()) {
        return Ok(preset.clone());
    }
    let name = printable(name);
    let unknown = match kept.presets.is_empty() {
        true => format!("there is no preset '{name}': none is saved"),
        false => {
            let names: Vec<String> = kept.presets.iter().map(Preset::shown).collect();
            let names = names.join(", ");
            format!("there is no preset '{name}'. The presets are: {names}")
        }
    };
    Err(match &kept.note {
        Some(note) => format!("{unknown}. {note}"),
        None => unknown,
    })
}

/// The settings of a start: those `given` on the command line, over the fields of the `preset`
/// where there is one, over `base`, which is what the view saved or, for a report, the defaults.
#[must_use]
pub fn starting(given: Settings, preset: Option<&Preset>, base: &Settings) -> Settings {
    let under = match preset {
        Some(preset) => preset.over(base),
        None => base.clone(),
    };
    given.over(under)
}

/// The presets kept in the file under `config`, as [`load_from`] reads them.
#[cfg(not(target_arch = "wasm32"))]
pub fn load(config: &std::path::Path) -> Kept {
    load_from(&crate::text_store::FileStore::new(config))
}

/// The presets kept in `store`, in order. A text that cannot be read gives none, with a note. An
/// entry that has no name, or repeats one, is left out; a value of the wrong type is left out of
/// its preset, which then lacks the field. Each is counted or named in the note. A key that is not
/// one of the form's fields is ignored. Where nothing is kept the result is [`Kept::default`], with
/// no note.
pub fn load_from(store: &dyn TextStore) -> Kept {
    let entries = match read_list(store, FILE, "presets") {
        Ok(entries) => entries,
        Err(reason) => {
            return Kept {
                presets: Presets::default(),
                note: Some(not_used("presets", &reason)),
            };
        }
    };
    let (mut presets, mut unusable, mut repeated) = (Presets::default(), 0, 0);
    let mut wrong = Vec::new();
    for entry in entries {
        let Some(preset) = read_preset(&entry, &mut wrong) else {
            unusable += 1;
            continue;
        };
        repeated += usize::from(!presets.add(preset));
    }
    let counts = [
        (unusable, "could not be read"),
        (repeated, "repeated a name"),
    ];
    let note = left_out("presets", &counts, wrong);
    Kept { presets, note }
}

/// The preset an entry of the file holds, or `None` where it is not an object with a name.
/// `wrong` gets a line for each value of the wrong type.
fn read_preset(entry: &serde_json::Value, wrong: &mut Vec<String>) -> Option<Preset> {
    let entry = entry.as_object()?;
    let name = entry
        .get("name")?
        .as_str()
        .filter(|name| !name.trim().is_empty())?;
    let shown = printable(name);
    let fields = match entry.get("fields") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::Object(fields)) => Some(fields),
        Some(_) => {
            wrong.push(format!("'{shown}' has fields that are not an object"));
            None
        }
    };
    let mut values = Vec::new();
    for field in FIELDS {
        let value = match field.said(fields.and_then(|fields| fields.get(field.key()))) {
            Said::Nothing => continue,
            Said::Text(text) => Value::Text(text.to_string()),
            Said::Flag(on) => Value::Flag(on),
            Said::Wrong => {
                wrong.push(format!("'{shown}' has {} of the wrong type", field.key()));
                continue;
            }
        };
        values.push((field, value));
    }
    Some(Preset::new(name, values))
}

/// Keeps `presets` in `store`, or says why it could not. A write that fails leaves what was kept.
pub fn save_to(store: &dyn TextStore, presets: &Presets) -> io::Result<()> {
    let entries: Vec<serde_json::Value> = presets
        .iter()
        .map(|preset| {
            let fields: serde_json::Map<String, serde_json::Value> = preset
                .values
                .iter()
                .map(|(&field, value)| {
                    let value = match value {
                        Value::Text(text) => text.as_str().into(),
                        Value::Flag(on) => (*on).into(),
                    };
                    (field.key().to_string(), value)
                })
                .collect();
            serde_json::json!({ "name": preset.name, "fields": fields })
        })
        .collect();
    let text = serde_json::to_string_pretty(&serde_json::json!({ "presets": entries }))?;
    store.set(FILE, &text)
}

#[cfg(test)]
mod tests;
