//! The two forms: the filters, which decide what is fetched and carried, and the display form with
//! the bid filters and whether NPC buy orders take part, which are applied to what is in memory.
//! They hold text, and `Options` says what it means.

use super::menu::Menu;
use crate::options::{Field, Mistake, Settings};
use crate::presets::{FIELDS, Preset, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormKind {
    Filters,
    Display,
}

/// Whether the view reads the characters' assets, and so offers the *Assets* checkbox: not the
/// WASM build, which has no login (ADR 0037).
pub const OFFERS_ASSETS: bool = cfg!(not(target_arch = "wasm32"));

/// The filters form's fields where the view offers no assets: [`FIELDS`] without *Assets*.
const WITHOUT_ASSETS: [Field; FIELDS.len() - 1] = {
    let mut fields = [Field::From; FIELDS.len() - 1];
    let (mut from, mut to) = (0, 0);
    while from < FIELDS.len() {
        if !matches!(FIELDS[from], Field::Assets) {
            fields[to] = FIELDS[from];
            to += 1;
        }
        from += 1;
    }
    fields
};

/// The fields of the filters form in this view.
const FILTERS: &[Field] = match OFFERS_ASSETS {
    true => &FIELDS,
    false => &WITHOUT_ASSETS,
};

impl FormKind {
    /// What the group titles of the space menu's dialogs call the form.
    fn name(self) -> &'static str {
        match self {
            Self::Filters => "Filters",
            Self::Display => "Bids dialog",
        }
    }

    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::Filters => FILTERS,
            Self::Display => &[
                Field::SkipBids,
                Field::MinBids,
                Field::MinVolume,
                Field::MaxSpread,
                Field::MinImbalance,
                Field::IncludeNpcOrders,
                Field::Depth,
            ],
        }
    }
}

/// What a dialog from the space menu shows of its kind's fields (ADR 0036).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// One field, titled with its label.
    Field,
    /// The fields of a group of the tree, titled with its name.
    Group(&'static str),
}

/// A form being filled in, and what was wrong when it was last applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub kind: FormKind,
    pub focus: Field,
    /// The fields shown: all of the kind's, or those of a dialog from the space menu. Never empty.
    fields: Vec<Field>,
    /// Set in a dialog that has some of the kind's fields only.
    part: Option<Part>,
    typed: Settings,
    mistakes: Vec<Mistake>,
    /// The fields the loaded preset lacks, kept as they were (ADR 0033).
    unsaved: Vec<Field>,
    /// Something that belongs to no field: a note, or why nothing can be found.
    pub note: Option<String>,
    /// The menu a one-field dialog was opened from, which Tab goes back to (ADR 0036).
    back: Option<Menu>,
}

impl Form {
    pub fn new(kind: FormKind, settings: &Settings) -> Self {
        Self::of(kind, settings, kind.fields().to_vec(), None)
    }

    /// A dialog with the one field `field` of the kind's. It is applied as the whole form is, and
    /// changes that field alone.
    pub fn field(kind: FormKind, settings: &Settings, field: Field) -> Self {
        Self::of(kind, settings, vec![field], Some(Part::Field))
    }

    /// A dialog with the fields `fields` of the kind's, under the name of their group, with the
    /// focus on the first.
    pub fn group(
        kind: FormKind,
        settings: &Settings,
        name: &'static str,
        fields: Vec<Field>,
    ) -> Self {
        Self::of(kind, settings, fields, Some(Part::Group(name)))
    }

    fn of(kind: FormKind, settings: &Settings, fields: Vec<Field>, part: Option<Part>) -> Self {
        debug_assert!(!fields.is_empty(), "a form with no field");
        let mut typed = Settings::default();
        for &field in kind.fields() {
            typed.set(field, settings.get(field));
        }
        Self {
            kind,
            focus: fields[0],
            fields,
            part,
            typed,
            mistakes: Vec::new(),
            unsaved: Vec::new(),
            note: None,
            back: None,
        }
    }

    /// The fields shown, in order.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Whether this is a dialog with some of the kind's fields, not the whole form.
    pub fn is_part(&self) -> bool {
        self.part.is_some()
    }

    /// Whether Tab goes back to the menu the dialog was opened from.
    pub fn can_go_back(&self) -> bool {
        self.back.is_some()
    }

    /// Sets the menu the dialog was opened from.
    pub fn set_back(&mut self, from: Menu) {
        self.back = Some(from);
    }

    /// The menu the dialog was opened from, which Tab goes back to; `None` once taken.
    pub fn take_back(&mut self) -> Option<Menu> {
        self.back.take()
    }

    /// The title of a dialog with some of the fields, `None` for the whole form.
    pub fn title(&self) -> Option<String> {
        Some(match self.part? {
            Part::Field => label(self.fields[0]).to_string(),
            Part::Group(name) => format!("{}: {name}", self.kind.name()),
        })
    }

    /// `base` with what is typed here. A blank field is at its default.
    pub fn settings(&self, base: &Settings) -> Settings {
        let mut settings = base.clone();
        for &field in &self.fields {
            settings.set_typed(field, self.typed.get(field));
        }
        settings
    }

    /// The fields as they are typed, empty ones included, kept under `name`. For the filters form;
    /// the other form's fields are not a preset's (ADR 0033).
    pub fn preset(&self, name: &str) -> Preset {
        let values = self.fields.iter().map(|&field| {
            let value = match field.is_flag() {
                true => Value::Flag(self.is_on(field)),
                false => Value::Text(self.text(field).to_string()),
            };
            (field, value)
        });
        Preset::new(name, values)
    }

    /// Types in the fields of `preset`, as they were when it was made. A field it lacks keeps what
    /// it holds, and so does every field of the other form; the fields of a preset it lacks are
    /// marked, and the marks of an earlier load go. What was wrong with the fields is forgotten:
    /// the values are checked when the form is applied.
    pub fn load(&mut self, preset: &Preset) {
        self.unsaved.clear();
        for &field in self.kind.fields() {
            if preset.value(field).is_none() && FIELDS.contains(&field) {
                self.unsaved.push(field);
            }
            match preset.value(field) {
                Some(Value::Text(text)) => self.typed.set(field, Some(text)),
                Some(Value::Flag(on)) => self.typed.set_flag(field, *on),
                None => {}
            }
        }
        self.mistakes.clear();
        self.note = None;
    }

    /// Whether `field` is one the loaded preset lacks, and not typed in since.
    pub fn is_unsaved(&self, field: Field) -> bool {
        self.unsaved.contains(&field)
    }

    /// The marked fields, in the form's order.
    pub fn unsaved(&self) -> &[Field] {
        &self.unsaved
    }

    /// Takes every mark off: the form was applied or a preset was saved.
    pub fn forget_unsaved(&mut self) {
        self.unsaved.clear();
    }

    pub fn text(&self, field: Field) -> &str {
        self.typed.get(field).unwrap_or("")
    }

    /// Whether a flag's checkbox is checked.
    pub fn is_on(&self, field: Field) -> bool {
        self.typed.flag(field)
    }

    pub fn next(&mut self) {
        self.step(1);
    }

    pub fn previous(&mut self) {
        self.step(self.fields.len() - 1);
    }

    fn step(&mut self, by: usize) {
        let at = self.fields.iter().position(|field| *field == self.focus);
        self.focus = self.fields[(at.unwrap_or(0) + by) % self.fields.len()];
    }

    pub fn type_char(&mut self, letter: char) {
        if self.focus.is_flag() {
            if letter == ' ' {
                self.typed.set_flag(self.focus, !self.is_on(self.focus));
                self.edited();
            }
            return;
        }
        let text = format!("{}{letter}", self.text(self.focus));
        self.put(&text);
    }

    pub fn backspace(&mut self) {
        if !self.focus.is_flag() {
            let mut text = self.text(self.focus).to_string();
            text.pop();
            self.put(&text);
        }
    }

    pub fn clear(&mut self) {
        if !self.focus.is_flag() {
            self.put("");
        }
    }

    fn put(&mut self, text: &str) {
        self.typed.set(self.focus, Some(text));
        self.edited();
    }

    fn edited(&mut self) {
        let focus = self.focus;
        self.unsaved.retain(|field| *field != focus);
        self.mistakes.retain(|mistake| mistake.field != focus);
        self.note = None;
    }

    /// Shows what is wrong. The first field with a mistake gets the focus.
    pub fn set_mistakes(&mut self, mistakes: Vec<Mistake>) {
        let (here, elsewhere): (Vec<Mistake>, Vec<Mistake>) = mistakes
            .into_iter()
            .partition(|mistake| self.fields.contains(&mistake.field));
        let first = self
            .fields
            .iter()
            .find(|field| here.iter().any(|mistake| mistake.field == **field));
        self.focus = first.copied().unwrap_or(self.focus);
        self.mistakes = here;
        let elsewhere: Vec<String> = elsewhere.iter().map(Mistake::with_option).collect();
        self.note = (!elsewhere.is_empty()).then(|| elsewhere.join(". "));
    }

    pub fn mistake(&self, field: Field) -> Option<String> {
        self.mistakes
            .iter()
            .find(|mistake| mistake.field == field)
            .map(Mistake::message)
    }
}

pub fn label(field: Field) -> &'static str {
    match field {
        Field::From => "From",
        Field::To => "To",
        Field::FromSecurity => "From security",
        Field::ToSecurity => "To security",
        Field::RouteSecurity => "Route security",
        Field::Cargo => "Cargo m3",
        Field::Budget => "Budget",
        Field::Collateral => "Collateral",
        Field::ExtraCost => "Extra cost",
        Field::ExtraCostPerJump => "Extra per jump",
        Field::MaxJumps => "Max jumps",
        Field::MinProfit => "Min profit",
        Field::MinRoi => "Min ROI %",
        Field::MinItemRoi => "Min item ROI %",
        Field::Accounting => "Accounting",
        Field::Structures => "Structures",
        Field::Market => "Market",
        Field::Contracts => "Contracts",
        Field::Assets => "Assets",
        Field::ContractScanCount => "Contract count",
        Field::SkipBids => "Skip bids",
        Field::MinBids => "Min bids",
        Field::MinVolume => "Min volume",
        Field::MaxSpread => "Max spread %",
        Field::MinImbalance => "Min imbalance %",
        Field::IncludeNpcOrders => "NPC buy orders",
        Field::Depth => "Depth",
        Field::HideFlagged => "Hide flagged",
        Field::Sort => "Sort",
    }
}

/// What a field takes, and what leaving it blank means. Short enough to be beside it on the
/// narrowest screen.
pub fn hint(field: Field) -> &'static str {
    match field {
        Field::From | Field::To => "any, region, system, X, Y. Blank: any",
        Field::FromSecurity | Field::ToSecurity => "0.5, 0.5..0.7, or any. Blank: 0.5..",
        Field::RouteSecurity => "lowest on the way, or any. Blank: 0.5",
        Field::Cargo => "the hold's size, such as 60k. Needed",
        Field::Budget => "most to pay, as 2B. Blank: no limit",
        Field::Collateral => "most it may sell for. Blank: no limit",
        Field::ExtraCost => "ISK of each haul, as 2M. Blank: 0",
        Field::ExtraCostPerJump => "ISK times the haul's jumps. Blank: 0",
        Field::MaxJumps => "a whole number. Blank: no limit",
        Field::MinProfit => "of a deal, 0 for none. Blank: 1M",
        Field::MinRoi => "in percent of the cost. Blank: none",
        Field::MinItemRoi => "of each unit carried. Blank: none",
        Field::Accounting => "the skill, 0 to 5. Blank: 0",
        Field::Structures => "space toggles. Docking is not checked",
        Field::Market => "space toggles. Buy from sell orders",
        Field::Contracts => "space toggles. More requests per scan",
        Field::Assets => "space toggles. Characters' hangars",
        Field::ContractScanCount => "asked per scan, to 50000. Blank: 500",
        Field::SkipBids => "price as if the N best were gone",
        Field::MinBids => "least bids within 10% of the best",
        Field::MinVolume => "least units on those bids",
        Field::MaxSpread => "most the best ask is above the bid *",
        Field::MinImbalance => "bid less offered, -100 to 100 *",
        Field::IncludeNpcOrders => "space toggles. No: left out",
        Field::Depth => "deals to list, to 1000. Blank: 10",
        Field::HideFlagged | Field::Sort => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::world;
    use crate::options::Options;

    fn type_into(form: &mut Form, field: Field, text: &str) {
        form.focus = field;
        form.clear();
        text.chars().for_each(|letter| form.type_char(letter));
    }

    #[test]
    fn the_forms_share_out_every_field_but_sort_and_flags() {
        for field in Field::ALL {
            let holders = [FormKind::Filters, FormKind::Display]
                .into_iter()
                .filter(|kind| kind.fields().contains(&field))
                .count();
            let expected = usize::from(!matches!(field, Field::Sort | Field::HideFlagged));
            assert_eq!(holders, expected, "{field:?}");
            assert!(label(field).len() < 16);
        }
    }

    #[test]
    fn what_is_typed_becomes_settings_and_the_rest_is_kept() {
        let mut base = Settings::default();
        base.set(Field::From, Some("S1"));
        base.set(Field::Budget, Some("2B"));
        base.set(Field::SkipBids, Some("1"));
        let mut form = Form::new(FormKind::Filters, &base);
        assert_eq!(form.text(Field::From), "S1", "prefilled");
        type_into(&mut form, Field::Cargo, " 60k ");
        type_into(&mut form, Field::Budget, "  ");
        form.focus = Field::Structures;
        form.type_char(' ');
        let settings = form.settings(&base);
        assert_eq!(settings.get(Field::From), Some("S1"));
        assert_eq!(settings.get(Field::Cargo), Some("60k"));
        assert_eq!(settings.get(Field::Budget), None, "blank is the default");
        assert_eq!(settings.get(Field::SkipBids), Some("1"), "not on this form");
        assert!(settings.has(Field::Structures));
        form.type_char('x');
        assert!(form.is_on(Field::Structures), "only space toggles");
        form.type_char(' ');
        assert!(!form.settings(&base).has(Field::Structures));
    }

    #[test]
    fn the_contracts_flag_is_on_the_filters_form_and_space_toggles_it() {
        assert!(FormKind::Filters.fields().contains(&Field::Contracts));
        // Its hint is beside it on the narrowest screen: 80 columns less the label, value, and gaps.
        let hint = hint(Field::Contracts);
        assert!(!hint.is_empty() && hint.len() < 80 - 2 - 16 - 22, "{hint}");
        assert!(!FormKind::Display.fields().contains(&Field::Contracts));
        let base = Settings::default();
        let mut form = Form::new(FormKind::Filters, &base);
        assert!(!form.is_on(Field::Contracts), "off by default");
        form.focus = Field::Contracts;
        form.type_char('x');
        assert!(!form.settings(&base).has(Field::Contracts));
        form.type_char(' ');
        let on = form.settings(&base);
        assert!(on.has(Field::Contracts));
        assert!(!on.has(Field::Structures), "no other flag moves");
        // Opened on settings that have it, the form shows it on, and space turns it off.
        let mut form = Form::new(FormKind::Filters, &on);
        assert!(form.is_on(Field::Contracts));
        form.focus = Field::Contracts;
        form.type_char(' ');
        assert!(!form.settings(&on).has(Field::Contracts));
    }

    #[test]
    fn market_is_on_the_filters_form_just_before_contracts_and_is_on_by_default() {
        let fields = FormKind::Filters.fields();
        let at = |field| fields.iter().position(|it| *it == field).unwrap();
        assert_eq!(at(Field::Market) + 1, at(Field::Contracts));
        assert_eq!(at(Field::Market), at(Field::Structures) + 1);
        assert_eq!(label(Field::Market), "Market");
        let hint = hint(Field::Market);
        assert!(!hint.is_empty() && hint.len() < 80 - 2 - 16 - 22, "{hint}");
        assert!(!FormKind::Display.fields().contains(&Field::Market));
        let base = Settings::default();
        let mut form = Form::new(FormKind::Filters, &base);
        assert!(
            form.is_on(Field::Market),
            "the checkbox is checked by default"
        );
        form.focus = Field::Market;
        form.type_char('x');
        assert!(form.is_on(Field::Market), "only space toggles");
        form.type_char(' ');
        assert!(!form.is_on(Field::Market));
        let off = form.settings(&base);
        assert!(!off.flag(Field::Market), "set to off");
        assert!(
            off.flag(Field::Structures) == base.flag(Field::Structures)
                && off.flag(Field::Contracts) == base.flag(Field::Contracts),
            "no other flag moves"
        );
        // Opened on settings that have it off, the form shows it off, and space turns it on.
        let mut form = Form::new(FormKind::Filters, &off);
        assert!(!form.is_on(Field::Market));
        assert_eq!(
            form.preset("p").value(Field::Market),
            Some(&Value::Flag(false))
        );
        form.focus = Field::Market;
        form.type_char(' ');
        assert!(form.is_on(Field::Market));
        assert!(form.settings(&off).flag(Field::Market));
        assert!(
            !form.settings(&off).has(Field::Market),
            "back to the default"
        );
        assert_eq!(
            form.preset("p").value(Field::Market),
            Some(&Value::Flag(true))
        );
        // Toggled twice, it is where it was.
        form.type_char(' ');
        form.type_char(' ');
        assert!(form.is_on(Field::Market));
    }

    #[test]
    fn assets_are_on_the_filters_form_just_after_contracts_and_are_off_by_default() {
        let fields = FormKind::Filters.fields();
        let at = |field| fields.iter().position(|it| *it == field).unwrap();
        assert_eq!(at(Field::Contracts) + 1, at(Field::Assets));
        assert_eq!(at(Field::Assets) + 1, at(Field::ContractScanCount));
        assert_eq!(label(Field::Assets), "Assets");
        assert_eq!(hint(Field::Assets), "space toggles. Characters' hangars");
        assert!(!FormKind::Display.fields().contains(&Field::Assets));
        let base = Settings::default();
        let mut form = Form::new(FormKind::Filters, &base);
        assert!(!form.is_on(Field::Assets), "off by default");
        form.focus = Field::Assets;
        form.type_char('x');
        assert!(!form.is_on(Field::Assets), "only space toggles");
        form.type_char(' ');
        let on = form.settings(&base);
        assert!(on.has(Field::Assets) && on.flag(Field::Assets));
        assert!(!on.has(Field::Contracts), "no other flag moves");
        assert_eq!(
            form.preset("p").value(Field::Assets),
            Some(&Value::Flag(true))
        );
        // Opened on settings that have it on, the form shows it on, and space turns it off.
        let mut form = Form::new(FormKind::Filters, &on);
        assert!(form.is_on(Field::Assets));
        form.focus = Field::Assets;
        form.type_char(' ');
        assert!(!form.settings(&on).has(Field::Assets));
    }

    #[test]
    fn a_view_without_a_login_has_the_filters_without_assets_and_no_other_change() {
        // The page builds `FILTERS` from `WITHOUT_ASSETS`, which a test here holds to FIELDS.
        let without: Vec<Field> = FIELDS
            .iter()
            .copied()
            .filter(|field| *field != Field::Assets)
            .collect();
        assert_eq!(WITHOUT_ASSETS.to_vec(), without);
        assert_eq!(WITHOUT_ASSETS.len(), FIELDS.len() - 1);
    }

    #[test]
    fn a_preset_without_a_source_flag_marks_it_and_leaves_the_form_as_it_was() {
        let old = Preset::new("old", [(Field::Budget, Value::Text("1B".into()))]);
        let base = Settings::default();
        // The market is on by default, the assets are off.
        for field in [Field::Market, Field::Assets] {
            let was = Form::new(FormKind::Filters, &base).is_on(field);
            let mut fresh = Form::new(FormKind::Filters, &base);
            fresh.load(&old);
            assert!(fresh.is_unsaved(field), "{field:?}");
            assert_eq!(fresh.is_on(field), was, "{field:?} as the form had it");
            // Where the form had it the other way, the preset does not change it (ADR 0033).
            let mut form = Form::new(FormKind::Filters, &base);
            form.focus = field;
            form.type_char(' ');
            form.load(&old);
            assert!(form.is_unsaved(field), "{field:?}");
            assert_eq!(form.is_on(field), !was, "{field:?} as the form had it");
            // Typing in it takes the mark.
            form.type_char(' ');
            assert!(!form.is_unsaved(field), "{field:?}");
            // A preset that has it sets it, either way, and it is not marked.
            for on in [true, false] {
                let preset = Preset::new("p", [(field, Value::Flag(on))]);
                form.load(&preset);
                assert_eq!(form.is_on(field), on, "{field:?}");
                assert!(!form.is_unsaved(field), "{field:?}");
            }
        }
    }

    #[test]
    fn the_contract_scan_count_is_the_last_field_of_the_filters_form_and_in_a_preset() {
        assert_eq!(
            FormKind::Filters.fields().last(),
            Some(&Field::ContractScanCount)
        );
        assert!(
            !FormKind::Display
                .fields()
                .contains(&Field::ContractScanCount)
        );
        let hint = hint(Field::ContractScanCount);
        assert!(!hint.is_empty() && hint.len() < 80 - 2 - 16 - 22, "{hint}");
        assert_eq!(label(Field::ContractScanCount), "Contract count");
        let mut form = Form::new(FormKind::Filters, &Settings::default());
        assert_eq!(form.text(Field::ContractScanCount), "", "blank is 500");
        type_into(&mut form, Field::ContractScanCount, "1234");
        let settings = form.settings(&Settings::default());
        assert_eq!(settings.get(Field::ContractScanCount), Some("1234"));
        // Opened on settings that have it, the form shows it.
        let reopened = Form::new(FormKind::Filters, &settings);
        assert_eq!(reopened.text(Field::ContractScanCount), "1234");
        // A preset keeps it as typed, and loading it puts it back; an older one leaves it.
        let preset = form.preset("p");
        assert_eq!(
            preset.value(Field::ContractScanCount),
            Some(&Value::Text("1234".into()))
        );
        let mut other = Form::new(FormKind::Filters, &Settings::default());
        other.load(&preset);
        assert_eq!(other.text(Field::ContractScanCount), "1234");
        let older = Preset::new("old", [(Field::Cargo, Value::Text("1k".into()))]);
        other.load(&older);
        assert_eq!(other.text(Field::ContractScanCount), "1234", "kept");
        assert_eq!(other.text(Field::Cargo), "1k");
        // A refused value shows at its field, as the flag's would.
        type_into(&mut other, Field::ContractScanCount, "0");
        let said = Options::parse(
            &other.settings(&Settings::default()),
            &world(&[(1, 0.9, 1)], &[]),
            false,
        )
        .unwrap_err();
        other.set_mistakes(said);
        assert_eq!(other.focus, Field::ContractScanCount);
        let mistake = other.mistake(Field::ContractScanCount).unwrap();
        assert_eq!(mistake, "takes a whole number from 1 to 50,000, not '0'");
    }

    #[test]
    fn the_least_return_of_a_unit_follows_min_roi_on_the_filters_form_and_is_in_a_preset() {
        let fields = FormKind::Filters.fields();
        let at = |field| fields.iter().position(|it| *it == field).unwrap();
        assert_eq!(at(Field::MinItemRoi), at(Field::MinRoi) + 1);
        assert!(!FormKind::Display.fields().contains(&Field::MinItemRoi));
        assert_eq!(label(Field::MinItemRoi), "Min item ROI %");
        let hint = hint(Field::MinItemRoi);
        assert!(!hint.is_empty() && hint.len() < 80 - 2 - 16 - 22, "{hint}");
        let mut form = Form::new(FormKind::Filters, &Settings::default());
        assert_eq!(form.text(Field::MinItemRoi), "", "blank is none");
        type_into(&mut form, Field::MinItemRoi, "0.3");
        let settings = form.settings(&Settings::default());
        assert_eq!(settings.get(Field::MinItemRoi), Some("0.3"));
        assert_eq!(
            Form::new(FormKind::Filters, &settings).text(Field::MinItemRoi),
            "0.3"
        );
        let preset = form.preset("p");
        assert_eq!(
            preset.value(Field::MinItemRoi),
            Some(&Value::Text("0.3".into()))
        );
        let mut other = Form::new(FormKind::Filters, &Settings::default());
        other.load(&preset);
        assert_eq!(other.text(Field::MinItemRoi), "0.3");
        // A preset from before the field leaves what the form holds.
        let older = Preset::new("old", [(Field::Cargo, Value::Text("1k".into()))]);
        other.load(&older);
        assert_eq!(other.text(Field::MinItemRoi), "0.3", "kept");
        // A refused value shows at its field, worded as for --min-roi.
        type_into(&mut other, Field::MinItemRoi, "0");
        let statics = world(&[(1, 0.9, 1)], &[]);
        let said = Options::parse(&other.settings(&Settings::default()), &statics, false);
        other.set_mistakes(said.unwrap_err());
        assert_eq!(other.focus, Field::MinItemRoi);
        let mistake = other.mistake(Field::MinItemRoi).unwrap();
        assert_eq!(
            mistake,
            "'0' is not a percentage above zero, such as 5 or 2.5"
        );
        for (field, typed) in [
            (Field::MinRoi, "1X"),
            (Field::MinRoi, "5k"),
            (Field::MinItemRoi, "5k"),
        ] {
            type_into(&mut other, field, typed);
            let said = Options::parse(&other.settings(&Settings::default()), &statics, false);
            other.set_mistakes(said.unwrap_err());
            assert_eq!(
                other.mistake(field).unwrap(),
                format!("'{typed}' is not a percentage above zero, such as 5 or 2.5")
            );
        }
    }

    #[test]
    fn the_npc_flag_is_on_the_display_form_and_space_toggles_it() {
        assert!(
            FormKind::Display
                .fields()
                .contains(&Field::IncludeNpcOrders)
        );
        assert!(
            !FormKind::Filters
                .fields()
                .contains(&Field::IncludeNpcOrders)
        );
        let base = Settings::default();
        let mut form = Form::new(FormKind::Display, &base);
        form.focus = Field::IncludeNpcOrders;
        form.type_char('x');
        assert!(!form.settings(&base).has(Field::IncludeNpcOrders));
        form.type_char(' ');
        let on = form.settings(&base);
        assert!(on.has(Field::IncludeNpcOrders));
        assert!(!on.has(Field::Structures), "no other flag moves");
        // A form opened on settings that have it shows it on, and space turns it off.
        let mut form = Form::new(FormKind::Display, &on);
        assert!(form.is_on(Field::IncludeNpcOrders));
        form.focus = Field::IncludeNpcOrders;
        form.type_char(' ');
        assert!(!form.settings(&on).has(Field::IncludeNpcOrders));
    }

    #[test]
    fn a_preset_keeps_the_filters_as_typed_and_not_the_bids() {
        let mut base = Settings::default();
        base.set(Field::SkipBids, Some("2"));
        base.set(Field::Depth, Some("30"));
        base.set_flag(Field::IncludeNpcOrders, true);
        let mut form = Form::new(FormKind::Filters, &base);
        type_into(&mut form, Field::From, " Jita ");
        type_into(&mut form, Field::Cargo, "60k");
        type_into(&mut form, Field::Budget, "x");
        form.clear();
        form.focus = Field::Structures;
        form.type_char(' ');
        let preset = form.preset("p");
        assert_eq!(preset.name, "p");
        let kept: Vec<Field> = Field::ALL
            .into_iter()
            .filter(|field| preset.value(*field).is_some())
            .collect();
        assert_eq!(kept.len(), 20);
        assert!(
            kept.iter()
                .all(|field| FormKind::Filters.fields().contains(field))
        );
        assert_eq!(
            preset.value(Field::From),
            Some(&Value::Text(" Jita ".into()))
        );
        assert_eq!(preset.value(Field::Cargo), Some(&Value::Text("60k".into())));
        // Typed and then emptied, and never typed in, are both empty.
        assert_eq!(
            preset.value(Field::Budget),
            Some(&Value::Text(String::new()))
        );
        assert_eq!(preset.value(Field::To), Some(&Value::Text(String::new())));
        assert_eq!(preset.value(Field::Structures), Some(&Value::Flag(true)));
        for field in [Field::SkipBids, Field::Depth, Field::IncludeNpcOrders] {
            assert_eq!(preset.value(field), None, "{field:?} is the bids form's");
        }
        // The bids form has none of the filters' fields to keep.
        let display = Form::new(FormKind::Display, &base).preset("q");
        assert!(
            Field::ALL
                .iter()
                .all(|field| display.value(*field).is_none())
        );
    }

    #[test]
    fn loading_a_preset_gives_the_same_form_and_leaves_the_rest() {
        let mut first = Settings::default();
        first.set(Field::From, Some("S1"));
        first.set(Field::Budget, Some("2B"));
        first.set_flag(Field::Structures, true);
        let mut form = Form::new(FormKind::Filters, &first);
        type_into(&mut form, Field::Cargo, "60k");
        let preset = form.preset("p");
        // A form that holds other things, with a mistake shown, takes all of them.
        let mut other = Settings::default();
        other.set(Field::To, Some("R1"));
        other.set(Field::MaxJumps, Some("x"));
        other.set(Field::SkipBids, Some("3"));
        let mut loaded = Form::new(FormKind::Filters, &other);
        loaded.set_mistakes(vec![
            Options::parse(&other, &world(&[(1, 0.9, 1)], &[]), false).unwrap_err()[0].clone(),
        ]);
        assert!(loaded.mistake(Field::MaxJumps).is_some());
        loaded.note = Some("a note".into());
        loaded.load(&preset);
        for field in FormKind::Filters.fields() {
            assert_eq!(loaded.text(*field), form.text(*field), "{field:?}");
            if field.is_flag() {
                assert_eq!(loaded.is_on(*field), form.is_on(*field), "{field:?}");
            }
        }
        assert_eq!(loaded.mistake(Field::MaxJumps), None);
        assert_eq!(loaded.note, None);
        // What the preset lacks stays as it is, and the settings the form is applied over too.
        let lacking = Preset::new("old", [(Field::Cargo, Value::Text("1k".into()))]);
        loaded.load(&lacking);
        assert_eq!(loaded.text(Field::Cargo), "1k");
        assert_eq!(loaded.text(Field::From), "S1", "kept");
        assert!(loaded.is_on(Field::Structures));
        assert_eq!(loaded.settings(&other).get(Field::SkipBids), Some("3"));
        // A preset does not load into the bids form.
        let mut display = Form::new(FormKind::Display, &other);
        let before = display.clone();
        display.load(&preset);
        assert_eq!(display, before);
    }

    #[test]
    fn the_fields_a_preset_lacks_are_marked_until_typed_in_or_forgotten() {
        let mut form = Form::new(FormKind::Filters, &Settings::default());
        let older = Preset::new(
            "old",
            FIELDS
                .iter()
                .filter(|field| !matches!(field, Field::MinItemRoi | Field::ContractScanCount))
                .map(|&field| match field.is_flag() {
                    true => (field, Value::Flag(false)),
                    false => (field, Value::Text("1".into())),
                }),
        );
        form.load(&older);
        assert_eq!(
            form.unsaved(),
            [Field::MinItemRoi, Field::ContractScanCount]
        );
        // A mark is not a mistake: the value is as before and no mistake is shown.
        assert_eq!(form.mistake(Field::MinItemRoi), None);
        assert_eq!(form.text(Field::MinItemRoi), "");
        // Typing in a field takes its mark, and the other stays.
        form.focus = Field::MinItemRoi;
        form.type_char('5');
        assert_eq!(form.unsaved(), [Field::ContractScanCount]);
        // A toggle does the same.
        let flag = FIELDS
            .iter()
            .copied()
            .find(|field| field.is_flag())
            .unwrap();
        let mut flags = Form::new(FormKind::Filters, &Settings::default());
        flags.load(&Preset::new("none", []));
        assert!(flags.is_unsaved(flag));
        flags.focus = flag;
        flags.type_char(' ');
        assert!(!flags.is_unsaved(flag));
        // Another load sets its own marks, and a preset with every field marks none.
        form.load(&Preset::new("none", []));
        assert_eq!(form.unsaved().len(), FIELDS.len());
        let whole = form.preset("whole");
        form.load(&whole);
        assert!(form.unsaved().is_empty());
        form.load(&older);
        form.forget_unsaved();
        assert!(form.unsaved().is_empty());
        // The bids form has no preset's fields, and so no marks.
        let mut display = Form::new(FormKind::Display, &Settings::default());
        display.load(&older);
        assert!(display.unsaved().is_empty());
    }

    #[test]
    fn the_focus_goes_round_both_ways() {
        let mut form = Form::new(FormKind::Display, &Settings::default());
        form.previous();
        assert_eq!(form.focus, Field::Depth);
        form.next();
        assert_eq!(form.focus, Field::SkipBids);
        form.next();
        assert_eq!(form.focus, Field::MinBids);
    }

    #[test]
    fn letters_are_taken_back_one_at_a_time_or_all_at_once() {
        let mut form = Form::new(FormKind::Filters, &Settings::default());
        type_into(&mut form, Field::From, "Jitaé");
        form.backspace();
        assert_eq!(form.text(Field::From), "Jita");
        form.clear();
        form.backspace();
        assert_eq!(form.text(Field::From), "");
    }

    #[test]
    fn mistakes_are_beside_their_field_until_it_is_edited() {
        let statics = world(&[(1, 0.9, 1)], &[]);
        let mut base = Settings::default();
        base.set(Field::SkipBids, Some("x"));
        let mut form = Form::new(FormKind::Filters, &base);
        type_into(&mut form, Field::To, "Nowhere");
        type_into(&mut form, Field::MaxJumps, "x");
        form.focus = Field::Accounting;
        let mistakes = Options::parse(&form.settings(&base), &statics, true).unwrap_err();
        form.set_mistakes(mistakes);
        assert_eq!(form.focus, Field::To, "the first in the form's order");
        assert!(form.mistake(Field::To).unwrap().contains("Nowhere"));
        assert!(form.mistake(Field::Cargo).unwrap().contains("needed"));
        assert!(form.mistake(Field::MaxJumps).unwrap().contains("whole"));
        assert_eq!(form.mistake(Field::From), None);
        assert!(
            form.note.as_ref().unwrap().contains("--skip-bids"),
            "a mistake of the other form is not lost"
        );
        form.focus = Field::To;
        form.backspace();
        assert_eq!(form.mistake(Field::To), None);
        assert!(form.mistake(Field::Cargo).is_some());
    }
}
