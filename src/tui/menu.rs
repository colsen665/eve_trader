//! The tree of the space menu (ADR 0036), as data. Space in a list starts it, a letter goes down a
//! level, and a leaf names what it opens. The view's keys (`app`) and the popup and the help
//! (`ui`) read this one table, and a test holds it to the fields of the two forms.
//!
//! To add something to the menu, add an [`Item`] to a [`Level`]. A new kind of leaf is a variant
//! of [`Leaf`], and the one place that acts on it is `App::menu_act`.

use super::form::{FormKind, OFFERS_ASSETS};
use crate::options::Field;
use std::sync::OnceLock;

/// What a leaf opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaf {
    /// A form, whole.
    Form(FormKind),
    /// A dialog with one field of a form.
    Field(FormKind, Field),
    /// A dialog with the fields of a group together.
    Group(FormKind, &'static Level),
    /// The list of presets, as Ctrl-O does in the filters form (ADR 0033).
    OpenPreset,
    /// The prompt for a preset's name, as Ctrl-S does in the filters form.
    StorePreset,
}

/// What a letter of a level does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// Goes down to the level.
    Down(&'static Level),
    /// Opens what the leaf names, at once.
    Do(Leaf),
}

/// One letter of a level and what it is called in the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub key: char,
    pub label: &'static str,
    pub then: Then,
}

impl Item {
    /// Whether this is the way to a field the page's form lacks (*Assets*), which that view leaves
    /// out.
    fn needs_assets(&self) -> bool {
        matches!(self.then, Then::Do(Leaf::Field(_, Field::Assets)))
    }

    /// Whether this is a way to presets only, which a view that has none (the page) leaves out: a
    /// leaf for presets, or a level all of whose items are.
    fn needs_presets(&self) -> bool {
        match self.then {
            Then::Do(leaf) => matches!(leaf, Leaf::OpenPreset | Leaf::StorePreset),
            Then::Down(level) => {
                !level.items.is_empty() && level.items.iter().all(Self::needs_presets)
            }
        }
    }
}

/// What Space does at a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// Nothing: the top level has no whole to open.
    Nothing,
    /// The form, whole.
    Form(FormKind),
    /// A dialog with the fields of the level's leaves.
    Group(FormKind),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Level {
    pub name: &'static str,
    pub opens: Opens,
    pub items: &'static [Item],
}

/// What a key does at a level.
#[derive(Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Down to this level.
    Down(&'static Level),
    Act(Leaf),
    /// `/` at the top level: the search.
    Search,
    /// The key is not in the level.
    Missing,
}

/// The search of the actions of the tree (ADR 0036): what is typed, and the entry selected among
/// those that match it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub query: String,
    pub selected: usize,
}

/// The most characters of a query.
pub const QUERY_LEN: usize = 40;

/// An action of the tree as the search lists it: its whole path from the top, that path in lower
/// case for the matching, and what it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub text: String,
    lower: String,
    pub leaf: Leaf,
}

/// The menu as it stands: the letters that led to `level`, and what was said of the last key the
/// level did not have. The footer's status is left as it was. With a `search`, the top level's
/// popup is replaced by the search's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub path: Vec<char>,
    pub level: &'static Level,
    pub said: Option<String>,
    pub search: Option<Search>,
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu {
    /// The top level.
    pub fn new() -> Self {
        Self {
            path: Vec::new(),
            level: &ROOT,
            said: None,
            search: None,
        }
    }

    /// What `key` does here: Space opens the level whole, a letter goes down or opens what it
    /// names. `presets` says whether the view offers presets.
    pub fn press(&self, key: char, presets: bool) -> Pressed {
        if key == '/' && self.at_top() {
            return Pressed::Search;
        }
        if key == ' ' {
            return self.level.whole().map_or(Pressed::Missing, Pressed::Act);
        }
        match self.level.items(presets).find(|item| item.key == key) {
            Some(Item {
                then: Then::Down(level),
                ..
            }) => Pressed::Down(level),
            Some(Item {
                then: Then::Do(leaf),
                ..
            }) => Pressed::Act(*leaf),
            None => Pressed::Missing,
        }
    }

    /// Whether this is the top level, which has the search and, going back, closes the menu.
    pub fn at_top(&self) -> bool {
        self.path.is_empty()
    }

    /// The menu one step back: out of the search to the level it began at, else one level up.
    /// `None` at the top level without a search, where the menu closes.
    pub fn back(mut self) -> Option<Self> {
        match self.search.take() {
            Some(_) => Some(self),
            None => self.up(),
        }
    }

    /// The menu one level up: the last letter of the path goes, and the level is found again from
    /// the top by the path. `None` at the top level, where the menu closes.
    pub fn up(mut self) -> Option<Self> {
        self.path.pop()?;
        self.level = self.path.iter().fold(&ROOT, |level, key| {
            level
                .items
                .iter()
                .find_map(|item| match item.then {
                    Then::Down(below) if item.key == *key => Some(below),
                    _ => None,
                })
                .unwrap_or(level)
        });
        self.said = None;
        Some(self)
    }

    /// The menu with the search begun.
    pub fn searching(self) -> Self {
        Self {
            search: Some(Search::default()),
            said: None,
            ..self
        }
    }

    /// The entries the search lists: those of the tree that its query matches.
    pub fn found(&self, presets: bool) -> Vec<&'static Entry> {
        let query = self
            .search
            .as_ref()
            .map_or(String::new(), |search| search.query.to_lowercase());
        let parts: Vec<&str> = query.split(' ').filter(|part| !part.is_empty()).collect();
        entries(presets)
            .iter()
            .filter(|entry| fits(&entry.lower, &parts))
            .collect()
    }

    /// The menu one level down by `key`.
    pub fn down(mut self, key: char, level: &'static Level) -> Self {
        self.path.push(key);
        Self {
            level,
            said: None,
            ..self
        }
    }
}

/// The keys that lead to a level, from Space: `Space f s`.
pub fn path_text(path: &[char]) -> String {
    path.iter().fold("Space".to_string(), |mut text, key| {
        text.push(' ');
        text.push(*key);
        text
    })
}

/// Every action of the tree, in its order, with its whole path from the top as
/// `spc f filters > r ROI > i item`. Where the view has no `presets`, those are left out. Built
/// once for each.
pub fn entries(presets: bool) -> &'static [Entry] {
    static WITH: OnceLock<Vec<Entry>> = OnceLock::new();
    static WITHOUT: OnceLock<Vec<Entry>> = OnceLock::new();
    let cell = if presets { &WITH } else { &WITHOUT };
    cell.get_or_init(|| {
        walk(presets)
            .into_iter()
            .filter_map(|(path, visit)| {
                let Visit::Leaf(leaf) = visit else {
                    return None;
                };
                let steps: Vec<String> = path
                    .iter()
                    .map(|item| format!("{} {}", item.key, item.label))
                    .collect();
                let text = format!("spc {}", steps.join(" > "));
                let lower = text.to_lowercase();
                Some(Entry { text, lower, leaf })
            })
            .collect()
    })
}

/// Whether `lower`, in lower case, holds the lower-case `parts` of a query, split at spaces, each
/// after the one before it and none overlapping. A space is the only wildcard, and no parts match
/// everything.
fn fits(lower: &str, parts: &[&str]) -> bool {
    let mut rest = lower;
    parts.iter().all(|part| match rest.find(part) {
        Some(at) => {
            rest = &rest[at + part.len()..];
            true
        }
        None => false,
    })
}

const fn field(key: char, label: &'static str, kind: FormKind, field: Field) -> Item {
    Item {
        key,
        label,
        then: Then::Do(Leaf::Field(kind, field)),
    }
}

const fn down(key: char, label: &'static str, level: &'static Level) -> Item {
    Item {
        key,
        label,
        then: Then::Down(level),
    }
}

const F: FormKind = FormKind::Filters;
const D: FormKind = FormKind::Display;

const FROM: Level = Level {
    name: "from",
    opens: Opens::Group(F),
    items: &[
        field('p', "place", F, Field::From),
        field('s', "security", F, Field::FromSecurity),
    ],
};

const TO: Level = Level {
    name: "to",
    opens: Opens::Group(F),
    items: &[
        field('p', "place", F, Field::To),
        field('s', "security", F, Field::ToSecurity),
    ],
};

const WAY: Level = Level {
    name: "way",
    opens: Opens::Group(F),
    items: &[
        field('s', "security", F, Field::RouteSecurity),
        field('j', "max jumps", F, Field::MaxJumps),
    ],
};

const HOLD: Level = Level {
    name: "hold",
    opens: Opens::Group(F),
    items: &[
        field('v', "volume", F, Field::Cargo),
        field('b', "budget", F, Field::Budget),
        field('c', "collateral", F, Field::Collateral),
    ],
};

const COSTS: Level = Level {
    name: "costs",
    opens: Opens::Group(F),
    items: &[
        field('f', "fixed", F, Field::ExtraCost),
        field('j', "per jump", F, Field::ExtraCostPerJump),
        field('a', "accounting", F, Field::Accounting),
    ],
};

const ROI: Level = Level {
    name: "ROI",
    opens: Opens::Group(F),
    items: &[
        field('d', "deal", F, Field::MinRoi),
        field('i', "item", F, Field::MinItemRoi),
    ],
};

const SOURCES: Level = Level {
    name: "sources",
    opens: Opens::Group(F),
    items: &[
        field('s', "structures", F, Field::Structures),
        field('m', "market", F, Field::Market),
        field('c', "contracts", F, Field::Contracts),
        field('a', "assets", F, Field::Assets),
        field('n', "contract count", F, Field::ContractScanCount),
    ],
};

const FILTERS: Level = Level {
    name: "filters",
    opens: Opens::Form(F),
    items: &[
        down('f', "from", &FROM),
        down('t', "to", &TO),
        down('w', "way", &WAY),
        down('h', "hold", &HOLD),
        down('c', "costs", &COSTS),
        field('p', "profit", F, Field::MinProfit),
        down('r', "ROI", &ROI),
        down('s', "sources", &SOURCES),
    ],
};

const BIDS_OF_A_CARGO: Level = Level {
    name: "bids",
    opens: Opens::Group(D),
    items: &[
        field('s', "skip", D, Field::SkipBids),
        field('m', "min bids", D, Field::MinBids),
        field('n', "NPC buy orders", D, Field::IncludeNpcOrders),
    ],
};

const MARKET: Level = Level {
    name: "market",
    opens: Opens::Group(D),
    items: &[
        field('v', "min volume", D, Field::MinVolume),
        field('s', "max spread", D, Field::MaxSpread),
        field('i', "min imbalance", D, Field::MinImbalance),
    ],
};

const BIDS: Level = Level {
    name: "bids dialog",
    opens: Opens::Form(D),
    items: &[
        down('b', "bids", &BIDS_OF_A_CARGO),
        down('m', "market", &MARKET),
        field('d', "depth", D, Field::Depth),
    ],
};

const PRESETS: Level = Level {
    name: "presets",
    opens: Opens::Nothing,
    items: &[
        Item {
            key: 'o',
            label: "open",
            then: Then::Do(Leaf::OpenPreset),
        },
        Item {
            key: 's',
            label: "store",
            then: Then::Do(Leaf::StorePreset),
        },
    ],
};

/// The top level, which Space opens.
pub const ROOT: Level = Level {
    name: "menu",
    opens: Opens::Nothing,
    items: &[
        down('f', "filters", &FILTERS),
        down('v', "bids", &BIDS),
        down('p', "presets", &PRESETS),
    ],
};

impl Level {
    /// The items of the level that a view shows, with `presets` saying whether it offers them.
    pub fn items(&self, presets: bool) -> impl Iterator<Item = &Item> {
        self.offered()
            .filter(move |item| presets || !item.needs_presets())
    }

    /// The items of the level that this build offers: not *Assets* where it reads no assets.
    fn offered(&self) -> impl Iterator<Item = &Item> {
        let offers = |item: &&Item| OFFERS_ASSETS || !item.needs_assets();
        self.items.iter().filter(offers)
    }

    /// Whether Space opens something here.
    pub fn has_whole(&self) -> bool {
        self.opens != Opens::Nothing
    }

    /// What Space opens here, or `None` where it opens nothing.
    pub fn whole(&'static self) -> Option<Leaf> {
        match self.opens {
            Opens::Nothing => None,
            Opens::Form(kind) => Some(Leaf::Form(kind)),
            Opens::Group(kind) => Some(Leaf::Group(kind, self)),
        }
    }

    /// The fields of the leaves at or below this level, in the tree's order.
    pub fn fields(&self) -> Vec<Field> {
        self.offered()
            .flat_map(|item| match item.then {
                Then::Do(Leaf::Field(_, field)) => vec![field],
                Then::Do(_) => Vec::new(),
                Then::Down(level) => level.fields(),
            })
            .collect()
    }

    /// What the popup says Space does here, or `None` where it does nothing.
    pub fn whole_text(&self) -> Option<String> {
        match self.opens {
            Opens::Nothing => None,
            Opens::Form(_) => Some("opens the form, whole".to_string()),
            Opens::Group(_) => Some("opens its fields together".to_string()),
        }
    }
}

/// What the walk of the tree reaches: a level, or an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visit {
    Level(&'static Level),
    Leaf(Leaf),
}

/// The one walk of the tree, in order, a level before its items: each level and each leaf with the
/// items that lead to it from the top. Where the view has no `presets`, those are left out.
pub fn walk(presets: bool) -> Vec<(Vec<&'static Item>, Visit)> {
    fn step(
        path: &mut Vec<&'static Item>,
        level: &'static Level,
        presets: bool,
        into: &mut Vec<(Vec<&'static Item>, Visit)>,
    ) {
        into.push((path.clone(), Visit::Level(level)));
        for item in level.items(presets) {
            path.push(item);
            match item.then {
                Then::Down(below) => step(path, below, presets, into),
                Then::Do(leaf) => into.push((path.clone(), Visit::Leaf(leaf))),
            }
            path.pop();
        }
    }
    let mut into = Vec::new();
    step(&mut Vec::new(), &ROOT, presets, &mut into);
    into
}

/// The path from the top of every level, in order, with the level: for the help.
pub fn levels(presets: bool) -> Vec<(Vec<char>, &'static Level)> {
    walk(presets)
        .into_iter()
        .filter_map(|(path, visit)| match visit {
            Visit::Level(level) => Some((path.iter().map(|item| item.key).collect(), level)),
            Visit::Leaf(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `text` matches `query`, as the search takes it: case ignored.
    fn matches(text: &str, query: &str) -> bool {
        let query = query.to_lowercase();
        let parts: Vec<&str> = query.split(' ').filter(|part| !part.is_empty()).collect();
        fits(&text.to_lowercase(), &parts)
    }

    /// Every leaf with the letters that reach it.
    fn all_leaves() -> Vec<(String, Leaf)> {
        walk(true)
            .into_iter()
            .filter_map(|(path, visit)| match visit {
                Visit::Leaf(leaf) => Some((path.iter().map(|item| item.key).collect(), leaf)),
                Visit::Level(_) => None,
            })
            .collect()
    }

    #[test]
    fn every_field_of_both_forms_has_exactly_one_leaf() {
        let fields: Vec<(String, Field)> = all_leaves()
            .into_iter()
            .filter_map(|(path, leaf)| match leaf {
                Leaf::Field(_, field) => Some((path, field)),
                _ => None,
            })
            .collect();
        for kind in [FormKind::Filters, FormKind::Display] {
            for &wanted in kind.fields() {
                let at: Vec<&String> = fields
                    .iter()
                    .filter(|(_, field)| *field == wanted)
                    .map(|(path, _)| path)
                    .collect();
                assert_eq!(at.len(), 1, "{wanted:?} of {kind:?}: {at:?}");
            }
        }
        let total = FormKind::Filters.fields().len() + FormKind::Display.fields().len();
        assert_eq!(fields.len(), total, "no leaf for a field the forms lack");
        for (path, leaf) in all_leaves() {
            if let Leaf::Field(kind, field) = leaf {
                assert!(
                    kind.fields().contains(&field),
                    "{path}: {field:?} of {kind:?}"
                );
            }
        }
    }

    #[test]
    fn the_letters_of_each_level_are_distinct() {
        for (path, level) in levels(true) {
            let mut keys: Vec<char> = level.items.iter().map(|item| item.key).collect();
            let count = keys.len();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), count, "{path:?} {}", level.name);
            assert!(!keys.contains(&' '), "space is the level's whole");
        }
    }

    #[test]
    fn a_leaf_is_at_the_paths_of_the_adr() {
        let paths: Vec<String> = all_leaves().into_iter().map(|(path, _)| path).collect();
        for path in [
            "ffp", "ffs", "ftp", "fts", "fws", "fwj", "fhv", "fhb", "fhc", "fcf", "fcj", "fca",
            "fp", "frd", "fri", "fss", "fsm", "fsc", "fsa", "fsn", "vbs", "vbm", "vbn", "vmv",
            "vms", "vmi", "vd", "po", "ps",
        ] {
            assert!(paths.contains(&path.to_string()), "{path}");
        }
        assert_eq!(paths.len(), 29);
    }

    /// The menu after these letters, which must each go down.
    fn at(keys: &str) -> Menu {
        keys.chars()
            .fold(Menu::new(), |menu, key| match menu.press(key, true) {
                Pressed::Down(level) => menu.down(key, level),
                other => panic!("{key:?} of {keys:?}: {other:?}"),
            })
    }

    #[test]
    fn a_group_opens_its_fields_together_and_a_form_opens_whole() {
        let whole = |keys| at(keys).level.whole();
        assert_eq!(whole("fw"), Some(Leaf::Group(FormKind::Filters, &WAY)));
        assert_eq!(whole("vm"), Some(Leaf::Group(FormKind::Display, &MARKET)));
        assert_eq!(whole("f"), Some(Leaf::Form(FormKind::Filters)));
        assert_eq!(whole("v"), Some(Leaf::Form(FormKind::Display)));
        assert_eq!(ROOT.whole(), None);
        assert_eq!(whole("p"), None);
        assert!(at("f").level.has_whole() && !ROOT.has_whole() && !at("p").level.has_whole());
        assert_eq!(
            COSTS.fields(),
            [Field::ExtraCost, Field::ExtraCostPerJump, Field::Accounting]
        );
        // The fields below a form's level, at every depth, are the form's fields.
        for (level, kind) in [(&FILTERS, FormKind::Filters), (&BIDS, FormKind::Display)] {
            let mut below = level.fields();
            let mut fields = kind.fields().to_vec();
            below.sort_by_key(|field| format!("{field:?}"));
            fields.sort_by_key(|field| format!("{field:?}"));
            assert_eq!(below, fields, "{kind:?}");
        }
    }

    #[test]
    fn presses_go_down_open_or_are_missing() {
        let field = |kind, field| Pressed::Act(Leaf::Field(kind, field));
        assert_eq!(at("").press('f', true), Pressed::Down(&FILTERS));
        assert_eq!(at("f").press('w', true), Pressed::Down(&WAY));
        assert_eq!(
            at("fw").press('s', true),
            field(FormKind::Filters, Field::RouteSecurity)
        );
        assert_eq!(
            at("fc").press('a', true),
            field(FormKind::Filters, Field::Accounting)
        );
        assert_eq!(
            at("f").press('p', true),
            field(FormKind::Filters, Field::MinProfit)
        );
        assert_eq!(
            at("v").press('d', true),
            field(FormKind::Display, Field::Depth)
        );
        assert_eq!(
            at("f").press(' ', true),
            Pressed::Act(Leaf::Form(FormKind::Filters))
        );
        assert_eq!(at("p").press('o', true), Pressed::Act(Leaf::OpenPreset));
        assert_eq!(at("p").press('s', true), Pressed::Act(Leaf::StorePreset));
        assert_eq!(at("").press('q', true), Pressed::Missing);
        assert_eq!(at("").press('/', true), Pressed::Search);
        assert_eq!(at("f").press('/', true), Pressed::Missing);
        assert_eq!(at("f").press('q', true), Pressed::Missing);
        assert_eq!(at("").press(' ', true), Pressed::Missing);
    }

    #[test]
    fn a_view_without_presets_has_no_p() {
        assert_eq!(Menu::new().press('p', false), Pressed::Missing);
        assert_eq!(at("p").press('o', false), Pressed::Missing);
        let keys: Vec<char> = ROOT.items(false).map(|item| item.key).collect();
        assert_eq!(keys, ['f', 'v']);
        assert!(
            levels(false)
                .iter()
                .all(|(path, _)| path.first() != Some(&'p'))
        );
        assert_eq!(Menu::new().press('p', true), Pressed::Down(&PRESETS));
    }

    #[test]
    fn the_sources_level_has_assets_on_a_and_the_page_would_leave_it_out() {
        // The path to its dialog, `fsa`, is in the list of leaf paths of the tests above.
        let letters: String = SOURCES.items(true).map(|item| item.key).collect();
        assert_eq!(letters, "smcan");
        let fields = SOURCES.fields();
        assert_eq!(fields.contains(&Field::Assets), OFFERS_ASSETS);
        // The one item the page's view would drop is the way to *Assets*.
        let dropped: Vec<char> = SOURCES
            .items
            .iter()
            .filter(|item| item.needs_assets())
            .map(|item| item.key)
            .collect();
        assert_eq!(dropped, ['a']);
    }

    #[test]
    fn a_path_reads_as_space_and_its_letters() {
        assert_eq!(path_text(&[]), "Space");
        assert_eq!(path_text(&['f', 's']), "Space f s");
        assert_eq!(at("fr").path, ['f', 'r']);
    }

    #[test]
    fn up_goes_one_level_by_the_path_and_the_top_closes() {
        let menu = at("fr");
        let menu = menu.up().unwrap();
        assert_eq!(menu.path, ['f']);
        assert_eq!(*menu.level, FILTERS);
        let menu = menu.up().unwrap();
        assert!(menu.path.is_empty() && *menu.level == ROOT);
        assert_eq!(menu.up(), None);
        let mut said = at("fw");
        said.said = Some("x".to_string());
        assert_eq!(said.up().unwrap().said, None);
    }

    #[test]
    fn the_matching_takes_the_parts_in_order_anywhere_and_ignores_case() {
        let item = "spc f filters > r ROI > i item";
        assert!(matches(item, "ro item"));
        assert!(matches(item, "RO ITEM"));
        assert!(matches(item, ""));
        assert!(matches(item, "  "));
        assert!(matches(item, "oi"));
        assert!(!matches(item, "item ro"), "the parts come in order");
        assert!(!matches(item, "ro  zzz"));
        assert!(!matches("spc f filters > r ROI > d deal", "ro item"));
        // A part may not overlap the one before it.
        assert!(!matches("ab", "ab b"));
        assert!(matches("a > b", "a >"), "a plain character");
        assert!(!matches("abc", "a*c"), "* is a plain character");
    }

    fn found(presets: bool, query: &str) -> Vec<String> {
        let mut menu = Menu::new().searching();
        menu.search.as_mut().unwrap().query = query.to_string();
        menu.found(presets)
            .into_iter()
            .map(|e| e.text.clone())
            .collect()
    }

    #[test]
    fn the_search_lists_the_actions_as_their_paths() {
        assert_eq!(found(true, "ro item"), ["spc f filters > r ROI > i item"]);
        assert_eq!(
            found(true, "way"),
            [
                "spc f filters > w way > s security",
                "spc f filters > w way > j max jumps"
            ]
        );
        assert_eq!(
            found(true, "way jumps"),
            ["spc f filters > w way > j max jumps"]
        );
        assert!(found(true, "zzz").is_empty());
        assert_eq!(found(true, "WAY JUMPS").len(), 1);
        assert_eq!(found(true, "").len(), 29);
        assert_eq!(found(false, "").len(), 27);
        assert_eq!(found(true, "preset").len(), 2);
        assert!(found(false, "preset").is_empty());
        // Market is the sources' second action, before contracts, and assets follow them.
        assert_eq!(
            found(true, "sources"),
            [
                "spc f filters > s sources > s structures",
                "spc f filters > s sources > m market",
                "spc f filters > s sources > c contracts",
                "spc f filters > s sources > a assets",
                "spc f filters > s sources > n contract count",
            ]
        );
        assert_eq!(
            found(true, "npc"),
            ["spc v bids > b bids > n NPC buy orders"]
        );
    }

    #[test]
    fn the_entries_are_the_actions_in_the_trees_order() {
        let leaves: Vec<Leaf> = entries(true).iter().map(|entry| entry.leaf).collect();
        let by_letters: Vec<Leaf> = all_leaves().into_iter().map(|(_, leaf)| leaf).collect();
        assert_eq!(leaves, by_letters);
        assert!(
            leaves
                .iter()
                .all(|leaf| !matches!(leaf, Leaf::Form(_) | Leaf::Group(..)))
        );
        assert!(entries(true).iter().all(|e| e.text.starts_with("spc ")));
    }
}
