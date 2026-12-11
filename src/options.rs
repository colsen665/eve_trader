//! What to search for, as text from the command line or the view's forms, and what it means.

use crate::cli::Args;
use crate::deals::steady::BidFilter;
use crate::deals::{Extra, Limits, Params, SortKey, sales_tax};
use crate::format::{format_number, parse_amount, parse_whole};
use crate::market::contracts::MOST_PER_SCAN;
use crate::market::query::{Places, Query, parse_floor, parse_security};
use crate::static_data::StaticData;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub query: Query,
    pub params: Params,
}

/// Without a minimum, a sort by return or per m³ is led by hauls of a few ISK (ADR 0011).
pub const DEFAULT_MIN_PROFIT: f64 = 1e6;

/// What a flag that is on by default is set to where it is off.
const OFF: &str = "false";

const DEFAULT_DEPTH: usize = 10;

/// The most deals that are listed.
const MOST_DEPTH: u64 = 1000;

/// One thing that can be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    From,
    To,
    FromSecurity,
    ToSecurity,
    RouteSecurity,
    Cargo,
    Budget,
    Collateral,
    ExtraCost,
    ExtraCostPerJump,
    MinProfit,
    MinRoi,
    MinItemRoi,
    Sort,
    Accounting,
    MinVolume,
    MaxSpread,
    MinImbalance,
    IncludeNpcOrders,
    MaxJumps,
    Depth,
    SkipBids,
    MinBids,
    Structures,
    /// Whether the market's sell orders are a source (ADR 0037). On where nothing is set; set, it
    /// is off (`Settings::flag`). On the command line only `--no-market` exists, which sets it.
    Market,
    Contracts,
    ContractScanCount,
    /// Whether the logged-in characters' assets are a source (ADR 0037). Off by default.
    Assets,
    HideFlagged,
}

impl Field {
    /// In the order mistakes are reported.
    pub const ALL: [Self; 29] = [
        Self::From,
        Self::To,
        Self::FromSecurity,
        Self::ToSecurity,
        Self::RouteSecurity,
        Self::Cargo,
        Self::Budget,
        Self::Collateral,
        Self::ExtraCost,
        Self::ExtraCostPerJump,
        Self::MinProfit,
        Self::MinRoi,
        Self::MinItemRoi,
        Self::Sort,
        Self::Accounting,
        Self::MinVolume,
        Self::MaxSpread,
        Self::MinImbalance,
        Self::IncludeNpcOrders,
        Self::MaxJumps,
        Self::Depth,
        Self::SkipBids,
        Self::MinBids,
        Self::Structures,
        Self::Market,
        Self::Contracts,
        Self::ContractScanCount,
        Self::Assets,
        Self::HideFlagged,
    ];

    /// Its option on the command line.
    pub fn option(self) -> &'static str {
        match self {
            Self::From => "--from",
            Self::To => "--to",
            Self::FromSecurity => "--from-security",
            Self::ToSecurity => "--to-security",
            Self::RouteSecurity => "--route-security",
            Self::Cargo => "--cargo",
            Self::Budget => "--budget",
            Self::Collateral => "--collateral",
            Self::ExtraCost => "--extra-cost",
            Self::ExtraCostPerJump => "--extra-cost-per-jump",
            Self::MinProfit => "--min-profit",
            Self::MinRoi => "--min-roi",
            Self::MinItemRoi => "--min-item-roi",
            Self::Sort => "--sort",
            Self::Accounting => "--accounting",
            Self::MinVolume => "--min-volume",
            Self::MaxSpread => "--max-spread",
            Self::MinImbalance => "--min-imbalance",
            Self::IncludeNpcOrders => "--include-npc-orders",
            Self::MaxJumps => "--max-jumps",
            Self::Depth => "--depth",
            Self::SkipBids => "--skip-bids",
            Self::MinBids => "--min-bids",
            Self::Structures => "--structures",
            Self::Market => "--no-market",
            Self::Contracts => "--contracts",
            Self::Assets => "--assets",
            Self::ContractScanCount => "--contract-scan-count",
            Self::HideFlagged => "--hide-flagged",
        }
    }

    /// Whether it is either set or not, and has no text of its own.
    pub fn is_flag(self) -> bool {
        matches!(
            self,
            Self::Structures
                | Self::Market
                | Self::Contracts
                | Self::Assets
                | Self::HideFlagged
                | Self::IncludeNpcOrders
        )
    }

    /// Whether a flag is on where nothing says: it is then stored only where it is off, as the
    /// text `false`.
    pub fn is_on_by_default(self) -> bool {
        self == Self::Market
    }

    /// What the command line's option sets the flag to: its text in the settings.
    fn given_text(self) -> &'static str {
        match self.is_on_by_default() {
            true => OFF,
            false => "",
        }
    }

    /// Its name in the files that keep settings: its option without the dashes, but for *Market*,
    /// whose option `--no-market` turns it off and whose key is positive.
    pub fn key(self) -> &'static str {
        match self {
            Self::Market => "market",
            _ => self.option().trim_start_matches('-'),
        }
    }

    /// What a file's value says of this field: nothing where it is missing or null, text for a
    /// text field, on or off for a flag, and otherwise that it is of the wrong type.
    pub fn said(self, value: Option<&serde_json::Value>) -> Said<'_> {
        match (value, self.is_flag()) {
            (None | Some(serde_json::Value::Null), _) => Said::Nothing,
            (Some(serde_json::Value::String(text)), false) => Said::Text(text),
            (Some(serde_json::Value::Bool(on)), true) => Said::Flag(*on),
            _ => Said::Wrong,
        }
    }
}

/// What a file's value says of a field (`Field::said`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said<'a> {
    Nothing,
    Text(&'a str),
    Flag(bool),
    Wrong,
}

/// The text of every field that is set. A flag that is set has an empty text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings(BTreeMap<Field, String>);

impl Settings {
    /// Those given on the command line.
    pub fn from_args(args: &Args) -> Self {
        let given = |field: Field| match field.is_flag() {
            true => args
                .has(field.option())
                .then(|| field.given_text().to_string()),
            false => args.value(field.option()).map(str::to_string),
        };
        Self(
            Field::ALL
                .into_iter()
                .filter_map(|field| Some((field, given(field)?)))
                .collect(),
        )
    }

    /// The settings the page opens with where none are saved (ADR 0027): The Forge to Domain, a
    /// small scan. Where `statics` lacks either place, the defaults. The native view opens on the
    /// defaults and does not call this.
    // Natively only the tests call it.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn page_default(statics: &StaticData) -> Self {
        let mut settings = Self::default();
        settings.set(Field::From, Some("The Forge"));
        settings.set(Field::To, Some("Domain"));
        // A hold, so Enter on the opening form scans (user, 2026-12-06).
        settings.set(Field::Cargo, Some("60k"));
        match Options::parse(&settings, statics, false) {
            Ok(_) => settings,
            Err(_) => Self::default(),
        }
    }

    pub fn get(&self, field: Field) -> Option<&str> {
        self.0.get(&field).map(String::as_str)
    }

    /// Whether a field is set at all, which for a flag that is on by default is where it is off.
    pub fn has(&self, field: Field) -> bool {
        self.0.contains_key(&field)
    }

    /// Whether a flag is on: set, or for one that is on by default, not turned off.
    pub fn flag(&self, field: Field) -> bool {
        match field.is_on_by_default() {
            true => self.get(field) != Some(OFF),
            false => self.has(field),
        }
    }

    /// Sets a field from what is typed for it: trimmed, and a text field that is blank is at its
    /// default. A flag is set by any text, which is empty, and is off for `None`.
    pub fn set_typed(&mut self, field: Field, typed: Option<&str>) {
        let text = typed.map(str::trim);
        self.set(
            field,
            text.filter(|text| field.is_flag() || !text.is_empty()),
        );
    }

    /// Sets a field, or with `None` leaves it at its default.
    pub fn set(&mut self, field: Field, text: Option<&str>) {
        match text {
            Some(text) => self.0.insert(field, text.to_string()),
            None => self.0.remove(&field),
        };
    }

    pub fn set_flag(&mut self, field: Field, on: bool) {
        match field.is_on_by_default() {
            true => self.set(field, (!on).then_some(OFF)),
            false => self.set(field, on.then_some("")),
        }
    }

    /// These settings, and those of `under` for every field not set here.
    #[must_use]
    pub fn over(mut self, under: Self) -> Self {
        for (field, text) in under.0 {
            self.0.entry(field).or_insert(text);
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Problem {
    Invalid(String),
    /// It takes something else, which is named.
    Takes(String),
    Missing,
}

/// What is wrong with a field's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mistake {
    pub field: Field,
    problem: Problem,
}

impl Mistake {
    /// For the command line, where the option is named.
    pub fn with_option(&self) -> String {
        let name = self.field.option();
        match &self.problem {
            Problem::Invalid(text) => format!("{name}: {text}"),
            Problem::Takes(what) => format!("{name} takes {what}"),
            Problem::Missing => format!("{name} is needed, such as {name} 60k"),
        }
    }

    /// For a form, where the text is beside its field.
    pub fn message(&self) -> String {
        match &self.problem {
            Problem::Invalid(text) => text.clone(),
            Problem::Takes(what) => format!("takes {what}"),
            Problem::Missing => "is needed, such as 60k".to_string(),
        }
    }
}

impl Options {
    /// Whether a scan has a source to buy from: the market's sell orders, contracts, or the
    /// characters' assets (ADR 0037).
    pub fn has_source(&self) -> bool {
        self.params.market || self.query.contracts || self.params.assets
    }

    /// Reads every option, or says everything that is wrong. A hold's size is needed only where
    /// deals are searched for.
    pub fn read(args: &Args, statics: &StaticData, needs_cargo: bool) -> Result<Self, Vec<String>> {
        Self::read_settings(&Settings::from_args(args), statics, needs_cargo)
    }

    /// The same for `settings` that came from the command line, with the preset's fields under
    /// them: each mistake names its option.
    pub fn read_settings(
        settings: &Settings,
        statics: &StaticData,
        needs_cargo: bool,
    ) -> Result<Self, Vec<String>> {
        Self::parse(settings, statics, needs_cargo)
            .map_err(|mistakes| mistakes.iter().map(Mistake::with_option).collect())
    }

    /// Reads every field that is set, or says everything that is wrong.
    pub fn parse(
        settings: &Settings,
        statics: &StaticData,
        needs_cargo: bool,
    ) -> Result<Self, Vec<Mistake>> {
        let mut options = Self {
            query: Query::default(),
            params: Params {
                limits: Limits {
                    cargo: f64::INFINITY,
                    budget: f64::INFINITY,
                    collateral: f64::INFINITY,
                },
                extra: Extra::default(),
                tax: sales_tax(0),
                min_profit: DEFAULT_MIN_PROFIT,
                min_roi: 0.0,
                min_item_roi: 0.0,
                sort: SortKey::default(),
                depth: DEFAULT_DEPTH,
                hide_flagged: false,
                bids: BidFilter::default(),
                include_npc: false,
                market: true,
                assets: false,
            },
        };
        let mut mistakes: Vec<Mistake> = Field::ALL
            .into_iter()
            .filter_map(|field| {
                let problem = options.set(field, settings.get(field)?, statics).err()?;
                Some(Mistake { field, problem })
            })
            .collect();
        if needs_cargo && !settings.has(Field::Cargo) {
            mistakes.push(Mistake {
                field: Field::Cargo,
                problem: Problem::Missing,
            });
        }
        if mistakes.is_empty() {
            Ok(options)
        } else {
            Err(mistakes)
        }
    }

    fn set(&mut self, field: Field, text: &str, statics: &StaticData) -> Result<(), Problem> {
        let Self { query, params } = self;
        let whole = |least| parse_whole(text, least).map_err(Problem::Takes);
        let read = match field {
            Field::From => Places::parse(text, statics).map(|places| query.from = places),
            Field::To => Places::parse(text, statics).map(|places| query.to = places),
            Field::FromSecurity => parse_security(text).map(|filter| query.from_security = filter),
            Field::ToSecurity => parse_security(text).map(|filter| query.to_security = filter),
            Field::RouteSecurity => parse_floor(text).map(|filter| query.route_security = filter),
            Field::Cargo => parse_amount(text).map(|m3| params.limits.cargo = m3),
            Field::Budget => parse_amount(text).map(|isk| params.limits.budget = isk),
            Field::Collateral => parse_amount(text).map(|isk| params.limits.collateral = isk),
            Field::ExtraCost => amount_or_none(text).map(|isk| params.extra.fixed = isk),
            Field::ExtraCostPerJump => amount_or_none(text).map(|isk| params.extra.per_jump = isk),
            Field::MinProfit => amount_or_none(text).map(|isk| params.min_profit = isk),
            Field::MinRoi => least_return(text).map(|share| params.min_roi = share),
            Field::MinItemRoi => least_return(text).map(|share| params.min_item_roi = share),
            Field::Sort => SortKey::parse(text).map(|key| params.sort = key),
            Field::Accounting => match text.trim().parse::<u8>() {
                Ok(level) if level <= 5 => {
                    params.tax = sales_tax(level);
                    Ok(())
                }
                _ => Err(format!("'{text}' is not a level from 0 to 5")),
            },
            Field::MinVolume => {
                parse_amount(text).map(|units| params.bids.min_volume = units.ceil() as u64)
            }
            Field::MaxSpread => {
                percent(text, 0.0, f64::MAX).map(|most| params.bids.max_spread = Some(most))
            }
            Field::MinImbalance => {
                percent(text, -100.0, 100.0).map(|least| params.bids.min_imbalance = Some(least))
            }
            Field::MaxJumps => {
                query.max_jumps = Some(whole(0)?.min(10_000) as u16);
                Ok(())
            }
            Field::Depth => {
                params.depth = whole(1)?.min(MOST_DEPTH) as usize;
                Ok(())
            }
            Field::SkipBids => {
                params.bids.skip = whole(0)? as usize;
                Ok(())
            }
            Field::MinBids => {
                params.bids.min_bids = whole(0)? as usize;
                Ok(())
            }
            Field::Structures => {
                query.structures = true;
                Ok(())
            }
            Field::Market => {
                params.market = text != OFF;
                Ok(())
            }
            Field::Contracts => {
                query.contracts = true;
                Ok(())
            }
            Field::Assets => {
                query.assets = true;
                params.assets = true;
                Ok(())
            }
            Field::ContractScanCount => {
                query.contract_scan_count = contract_scan_count(text)?;
                Ok(())
            }
            Field::HideFlagged => {
                params.hide_flagged = true;
                Ok(())
            }
            Field::IncludeNpcOrders => {
                params.include_npc = true;
                Ok(())
            }
        };
        read.map_err(Problem::Invalid)
    }
}

/// Reads how many contracts a scan asks the items of: a whole number from 1 to [`MOST_PER_SCAN`].
fn contract_scan_count(text: &str) -> Result<usize, Problem> {
    match text.trim().parse::<usize>() {
        Ok(count) if (1..=MOST_PER_SCAN).contains(&count) => Ok(count),
        _ => Err(Problem::Takes(format!(
            "a whole number from 1 to {}, not '{text}'",
            format_number(MOST_PER_SCAN as f64, 0)
        ))),
    }
}

/// Reads a least return given in percent, with or without its sign, as a share: 5 is 0.05. The
/// minimum return of a deal and that of each unit carried are read alike (ADR 0035).
fn least_return(text: &str) -> Result<f64, String> {
    let plain = text.trim_end_matches('%');
    let sized = plain
        .trim()
        .ends_with(|letter: char| letter.is_ascii_alphabetic());
    match parse_amount(plain) {
        Ok(percent) if !sized => Ok(percent / 100.0),
        _ => Err(format!(
            "'{text}' is not a percentage above zero, such as 5 or 2.5"
        )),
    }
}

/// Reads an amount, or 0 for none.
fn amount_or_none(text: &str) -> Result<f64, String> {
    match text.trim() {
        "0" => Ok(0.0),
        text => parse_amount(text),
    }
}

/// Reads a percentage from `least` to `most`, with or without its sign.
fn percent(text: &str, least: f64, most: f64) -> Result<f64, String> {
    let number = text.trim().trim_end_matches('%').trim().parse::<f64>();
    match number {
        Ok(number) if (least..=most).contains(&number) => Ok(number),
        _ if most == f64::MAX => Err(format!("'{text}' is not a percentage of at least {least}")),
        _ => Err(format!(
            "'{text}' is not a percentage from {least} to {most}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::world;
    use crate::market::query::Place;

    fn read(args: &[&str]) -> Result<Options, Vec<String>> {
        let args = Args::parse(args.iter().map(|arg| arg.to_string())).unwrap();
        Options::read(&args, &world(&[(1, 0.9, 1)], &[]), true)
    }

    #[test]
    fn every_option_is_read() {
        let options = read(&[
            "--from",
            "S1",
            "--to",
            "R1",
            "--from-security",
            "0.6..",
            "--to-security",
            "any",
            "--route-security",
            "0.4",
            "--max-jumps",
            "12",
            "--structures",
            "--contracts",
            "--cargo",
            "60k",
            "--budget",
            "2B",
            "--collateral",
            "3B",
            "--min-profit",
            "10M",
            "--min-roi",
            "5%",
            "--accounting",
            "5",
            "--hide-flagged",
            "--include-npc-orders",
            "--sort",
            "roi",
            "--depth",
            "3",
        ])
        .unwrap();
        let (query, params) = (options.query, options.params);
        let (from, to) = (Place::System(1).into(), Place::Region(1).into());
        assert_eq!((query.from, query.to), (from, to));
        assert_eq!(query.from_security, parse_security("0.6..").unwrap());
        assert_eq!(query.to_security, parse_security("any").unwrap());
        assert_eq!(query.route_security, parse_floor("0.4").unwrap());
        assert_eq!((query.max_jumps, query.structures), (Some(12), true));
        assert!(query.contracts);
        let limits = Limits {
            cargo: 6e4,
            budget: 2e9,
            collateral: 3e9,
        };
        assert_eq!(params.limits, limits);
        assert_eq!((params.min_profit, params.min_roi), (1e7, 0.05));
        assert_eq!(params.tax, sales_tax(5));
        assert_eq!(
            (params.sort, params.depth, params.hide_flagged),
            (SortKey::Roi, 3, true)
        );
        assert!(params.include_npc);
    }

    #[test]
    fn the_market_is_a_source_unless_no_market_is_given_and_is_a_flag_without_a_value() {
        let on = read(&["--cargo", "1"]).unwrap();
        assert!(on.params.market, "on by default");
        assert!(on.has_source());
        let off = read(&["--cargo", "1", "--no-market"]).unwrap();
        assert!(!off.params.market);
        // Only the market changes: the query and the rest of the parameters stay.
        assert_eq!(on.query, off.query);
        assert_eq!(
            Params {
                market: true,
                ..off.params
            },
            on.params
        );
        // The option turns it off; its key and the settings are positive.
        assert!(Field::Market.is_flag() && Field::Market.is_on_by_default());
        assert!(!Field::Contracts.is_on_by_default());
        assert_eq!(Field::Market.option(), "--no-market");
        assert_eq!(Field::Market.key(), "market");
        // Just before --contracts, in the order mistakes are reported too.
        let at = |field| Field::ALL.iter().position(|it| *it == field).unwrap();
        assert_eq!(at(Field::Market) + 1, at(Field::Contracts));
        // On where nothing is set, off where set to off, and turned on again it is set to nothing.
        let mut settings = Settings::default();
        assert!(settings.flag(Field::Market) && !settings.has(Field::Market));
        settings.set_flag(Field::Market, false);
        assert!(!settings.flag(Field::Market) && settings.has(Field::Market));
        settings.set_flag(Field::Market, false);
        assert!(!settings.flag(Field::Market), "off twice is off");
        settings.set_flag(Field::Market, true);
        assert!(settings.flag(Field::Market) && !settings.has(Field::Market));
        let given = Settings::from_args(&Args::parse(["--no-market".to_string()]).unwrap());
        assert!(!given.flag(Field::Market));
        // The other flags are set where they are on.
        settings.set_flag(Field::Contracts, true);
        assert!(settings.flag(Field::Contracts) && settings.has(Field::Contracts));
        // A source is on while either is: only both off leave none.
        assert!(!off.has_source());
        let both = read(&["--cargo", "1", "--no-market", "--contracts"]).unwrap();
        assert!(!both.params.market && both.has_source());
    }

    #[test]
    fn contracts_are_off_unless_asked_for_and_are_a_flag_without_a_value() {
        assert!(!read(&["--cargo", "1"]).unwrap().query.contracts);
        let on = read(&["--cargo", "1", "--contracts"]).unwrap();
        assert!(on.query.contracts);
        // Only the query's contracts change: the rest stays as it was.
        let off = read(&["--cargo", "1"]).unwrap();
        assert_eq!(on.params, off.params);
        let query = Query {
            contracts: false,
            ..on.query
        };
        assert_eq!(query, off.query);
        assert!(Field::Contracts.is_flag());
        assert_eq!(Field::Contracts.key(), "contracts");
        let mut settings = Settings::default();
        settings.set_flag(Field::Contracts, true);
        assert_eq!(settings.get(Field::Contracts), Some(""));
    }

    #[test]
    fn assets_are_off_unless_asked_for_are_a_flag_and_are_a_source() {
        let off = read(&["--cargo", "1"]).unwrap();
        assert!(!off.query.assets && !off.params.assets);
        let on = read(&["--cargo", "1", "--assets"]).unwrap();
        // The scan reads them and the search carries them; nothing else changes.
        assert!(on.query.assets && on.params.assets);
        assert_eq!(
            Query {
                assets: false,
                ..on.query.clone()
            },
            off.query
        );
        assert_eq!(
            Params {
                assets: false,
                ..on.params
            },
            off.params
        );
        // After the count of contracts, in the order mistakes are reported too.
        let at = |field| Field::ALL.iter().position(|it| *it == field).unwrap();
        assert_eq!(at(Field::ContractScanCount) + 1, at(Field::Assets));
        // With the market off, the assets alone are a source.
        let alone = read(&["--cargo", "1", "--no-market", "--assets"]).unwrap();
        assert!(!alone.params.market && alone.has_source());
        let given = Settings::from_args(&Args::parse(["--assets".to_string()]).unwrap());
        assert!(given.flag(Field::Assets) && given.has(Field::Assets));
    }

    #[test]
    fn the_contract_scan_count_is_500_by_default_and_the_flag_and_the_field_take_and_refuse_the_same()
     {
        use crate::market::contracts::{ITEMS_PER_SCAN, MOST_PER_SCAN};
        assert_eq!(ITEMS_PER_SCAN, 500);
        assert_eq!(MOST_PER_SCAN, 50_000);
        assert_eq!(
            read(&["--cargo", "1"]).unwrap().query.contract_scan_count,
            500
        );
        assert_eq!(Query::default().contract_scan_count, 500);
        assert!(!Field::ContractScanCount.is_flag());
        assert_eq!(Field::ContractScanCount.option(), "--contract-scan-count");
        assert_eq!(Field::ContractScanCount.key(), "contract-scan-count");
        let statics = world(&[(1, 0.9, 1)], &[]);
        // The field's text is read as the flag's value is, since both go through the settings.
        let by_field = |text: &str| {
            let mut settings = Settings::default();
            settings.set(Field::Cargo, Some("1"));
            settings.set_typed(Field::ContractScanCount, Some(text));
            Options::parse(&settings, &statics, true)
        };
        for (text, count) in [
            ("1", 1),
            ("500", 500),
            (" 7 ", 7),
            ("49999", 49_999),
            ("50000", 50_000),
        ] {
            let by_flag = read(&["--cargo", "1", "--contract-scan-count", text]).unwrap();
            assert_eq!(by_flag.query.contract_scan_count, count, "{text}");
            assert_eq!(by_field(text).unwrap(), by_flag, "{text}");
        }
        for text in [
            "0",
            "50001",
            "100000",
            "x",
            "1.5",
            "-1",
            "1e3",
            "1,000",
            "99999999999999999999",
        ] {
            let said = format!(
                "--contract-scan-count takes a whole number from 1 to 50,000, not '{text}'"
            );
            assert_eq!(
                read(&["--cargo", "1", "--contract-scan-count", text]).unwrap_err(),
                [said],
                "{text}"
            );
            let mistakes = by_field(text).unwrap_err();
            assert_eq!(mistakes.len(), 1, "{text}");
            assert_eq!(mistakes[0].field, Field::ContractScanCount);
            assert_eq!(
                mistakes[0].message(),
                format!("takes a whole number from 1 to 50,000, not '{text}'")
            );
        }
        // Blank in the form is the default.
        assert_eq!(by_field("  ").unwrap().query.contract_scan_count, 500);
        // The rest of the query is as it was.
        let off = read(&["--cargo", "1"]).unwrap();
        let on = read(&["--cargo", "1", "--contract-scan-count", "9"]).unwrap();
        assert_eq!(on.params, off.params);
        assert!(!on.query.contracts, "it does not turn contracts on");
        assert_eq!(
            Query {
                contract_scan_count: 500,
                ..on.query
            },
            off.query
        );
    }

    #[test]
    fn the_extra_costs_are_amounts_of_isk_and_none_by_default() {
        let plain = read(&["--cargo", "1"]).unwrap();
        assert_eq!(plain.params.extra, Extra::default());
        let set = read(&[
            "--cargo",
            "1",
            "--extra-cost",
            "2M",
            "--extra-cost-per-jump",
            "150k",
        ])
        .unwrap();
        let extra = Extra {
            fixed: 2e6,
            per_jump: 1.5e5,
        };
        assert_eq!(set.params.extra, extra);
        assert_eq!(set.query, plain.query, "they change no query (ADR 0021)");
        assert_eq!(set.params.limits, plain.params.limits, "nor the budget");
        let zero = read(&[
            "--cargo",
            "1",
            "--extra-cost",
            " 0 ",
            "--extra-cost-per-jump",
            "0",
        ]);
        assert_eq!(zero.unwrap().params.extra, Extra::default());
        for option in ["--extra-cost", "--extra-cost-per-jump"] {
            for bad in ["x", "-1", "2Q", ""] {
                let errors = read(&["--cargo", "1", option, bad]).unwrap_err();
                let expected = format!(
                    "{option}: '{bad}' is not an amount above zero, such as 60k, 1.5M, or 2B"
                );
                assert_eq!(errors, [expected], "{bad}");
            }
        }
    }

    #[test]
    fn a_bad_min_roi_or_min_item_roi_is_called_a_percentage_not_an_amount() {
        for option in ["--min-roi", "--min-item-roi"] {
            let errors = read(&["--cargo", "1", option, "1X"]).unwrap_err();
            let expected =
                format!("{option}: '1X' is not a percentage above zero, such as 5 or 2.5");
            assert_eq!(errors, [expected]);
            for sized in ["5k", "1.5M", "2b", "1t", "5k%"] {
                let errors = read(&["--cargo", "1", option, sized]).unwrap_err();
                assert_eq!(errors.len(), 1, "{sized}");
                assert!(
                    errors[0].contains("is not a percentage above zero"),
                    "{sized}"
                );
            }
        }
        for (text, share) in [("5", 0.05), ("2.5", 0.025), ("5%", 0.05), ("1,000", 10.0)] {
            assert_eq!(least_return(text), Ok(share), "{text}");
        }
    }

    #[test]
    fn the_least_return_of_a_unit_is_read_as_the_min_roi_is_and_none_by_default() {
        let plain = read(&["--cargo", "1"]).unwrap();
        assert_eq!(
            plain.params.min_item_roi, 0.0,
            "none: every unit the fill takes earns"
        );
        assert!(!Field::MinItemRoi.is_flag());
        assert_eq!(Field::MinItemRoi.option(), "--min-item-roi");
        assert_eq!(Field::MinItemRoi.key(), "min-item-roi");
        let statics = world(&[(1, 0.9, 1)], &[]);
        let by_field = |field: Field, text: &str| {
            let mut settings = Settings::default();
            settings.set(Field::Cargo, Some("1"));
            settings.set_typed(field, Some(text));
            Options::parse(&settings, &statics, true)
        };
        for (text, share) in [("1", 0.01), ("0.3", 0.003), ("5%", 0.05), (" 2.5 ", 0.025)] {
            let by_flag = read(&["--cargo", "1", "--min-item-roi", text]).unwrap();
            assert_eq!(by_flag.params.min_item_roi, share, "{text}");
            assert_eq!(
                by_field(Field::MinItemRoi, text).unwrap(),
                by_flag,
                "{text}"
            );
            // The same text means the same share to --min-roi.
            let roi = read(&["--cargo", "1", "--min-roi", text]).unwrap();
            assert_eq!(roi.params.min_roi, by_flag.params.min_item_roi, "{text}");
            // It changes nothing else, and no query (ADR 0021).
            let params = Params {
                min_item_roi: 0.0,
                ..by_flag.params
            };
            assert_eq!((by_flag.query, params), (plain.query.clone(), plain.params));
        }
        for bad in ["0", "-1", "x", "", "%", "nan", "1e2"] {
            let roi = read(&["--cargo", "1", "--min-roi", bad]).unwrap_err();
            let item = read(&["--cargo", "1", "--min-item-roi", bad]).unwrap_err();
            assert_eq!(
                item,
                [roi[0].replace("--min-roi", "--min-item-roi")],
                "{bad}"
            );
            let (roi, item) = (
                by_field(Field::MinRoi, bad),
                by_field(Field::MinItemRoi, bad),
            );
            let message = |said: Result<Options, Vec<Mistake>>| said.unwrap_err()[0].message();
            if bad.trim().is_empty() {
                // Blank in the form is none.
                assert_eq!(item.unwrap().params.min_item_roi, 0.0);
                continue;
            }
            assert_eq!(message(item), message(roi), "{bad}");
        }
    }

    #[test]
    fn npc_buy_orders_are_left_out_unless_the_flag_is_set() {
        let left_out = read(&["--cargo", "1"]).unwrap().params;
        assert!(!left_out.include_npc);
        let mut settings = Settings::default();
        settings.set(Field::Cargo, Some("1"));
        settings.set_flag(Field::IncludeNpcOrders, true);
        let statics = world(&[(1, 0.9, 1)], &[]);
        let options = Options::parse(&settings, &statics, true).unwrap();
        assert!(options.params.include_npc);
        // A flag takes no text, and a value given to it is refused.
        let given = ["--include-npc-orders=yes".to_string()];
        assert!(Args::parse(given).is_err());
        assert!(Field::IncludeNpcOrders.is_flag());
        assert_eq!(Field::IncludeNpcOrders.option(), "--include-npc-orders");
    }

    #[test]
    fn lists_of_places_are_read() {
        let options = read(&["--cargo", "1", "--from", "S1, R1", "--to", " r1 ,s1,S1 "]).unwrap();
        let both = [Place::Region(1), Place::System(1)];
        assert_eq!(options.query.from.places(), both);
        assert_eq!(options.query.from, options.query.to, "in any order");
        let one = read(&["--cargo", "1", "--from", "S1"]).unwrap();
        assert_eq!(one.query.from.places(), [Place::System(1)]);
        let any = read(&["--cargo", "1", "--to", "S1, any"]).unwrap();
        assert_eq!(any.query, Query::default());
        let errors = read(&["--cargo", "1", "--from", "S1,,R1", "--to", "R1, Nowhere"]);
        assert_eq!(
            errors.unwrap_err(),
            [
                "--from: 'S1,,R1' has an empty place: a comma goes between two places",
                "--to: there is no region or system 'Nowhere'",
            ]
        );
        let mut settings = Settings::default();
        settings.set(Field::To, Some("S1,"));
        let mistakes = Options::parse(&settings, &world(&[(1, 0.9, 1)], &[]), false).unwrap_err();
        let shown: Vec<_> = mistakes.iter().map(|it| (it.field, it.message())).collect();
        let empty = "'S1,' has an empty place: a comma goes between two places".to_string();
        assert_eq!(shown, [(Field::To, empty)]);
    }

    #[test]
    fn the_bid_filters_are_read() {
        let options = read(&[
            "--cargo",
            "1",
            "--skip-bids",
            "1",
            "--min-bids",
            "3",
            "--min-volume",
            "1.5k",
            "--max-spread",
            "20%",
            "--min-imbalance",
            "-50",
        ]);
        let expected = BidFilter {
            skip: 1,
            min_bids: 3,
            min_volume: 1500,
            max_spread: Some(20.0),
            min_imbalance: Some(-50.0),
        };
        assert_eq!(options.unwrap().params.bids, expected);
        assert!(!read(&["--cargo", "1"]).unwrap().params.bids.is_active());
        for bad in [
            ["--skip-bids", "-1"],
            ["--min-bids", "x"],
            ["--min-volume", "0"],
            ["--max-spread", "-1"],
            ["--max-spread", "inf"],
            ["--min-imbalance", "101"],
            ["--min-imbalance", "nan"],
        ] {
            assert!(read(&["--cargo", "1", bad[0], bad[1]]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_defaults_are_those_decided() {
        let options = read(&["--cargo", "1"]).unwrap();
        assert_eq!(options.query, Query::default());
        assert_eq!(options.params.tax, 0.075);
        assert_eq!(options.params.sort, SortKey::ProfitPerJump);
        assert_eq!(options.params.min_profit, 1e6);
        let none = read(&["--cargo", "1", "--min-profit", "0"]).unwrap();
        assert_eq!(none.params.min_profit, 0.0);
        assert_eq!(options.params.limits.budget, f64::INFINITY);
    }

    #[test]
    fn every_mistake_is_reported_at_once() {
        let errors = read(&[
            "--from",
            "x",
            "--accounting",
            "6",
            "--sort",
            "y",
            "--depth",
            "0",
        ]);
        assert_eq!(errors.unwrap_err().len(), 5, "and the missing cargo");
    }

    #[test]
    fn the_least_of_a_whole_number_is_accepted() {
        for (name, least) in [
            ("--max-jumps", "0"),
            ("--depth", "1"),
            ("--skip-bids", "0"),
            ("--min-bids", "0"),
        ] {
            assert!(read(&["--cargo", "1", name, least]).is_ok(), "{name}");
        }
    }

    #[test]
    fn mistakes_are_worded_for_the_command_line_and_for_a_form() {
        let errors = read(&["--max-jumps", "x", "--budget", "y", "--depth", "0"]).unwrap_err();
        assert_eq!(
            errors,
            [
                "--budget: 'y' is not an amount above zero, such as 60k, 1.5M, or 2B",
                "--max-jumps takes a whole number of at least 0, not 'x'",
                "--depth takes a whole number of at least 1, not '0'",
                "--cargo is needed, such as --cargo 60k",
            ]
        );
        let mut settings = Settings::default();
        settings.set(Field::MaxJumps, Some("x"));
        let mistakes = Options::parse(&settings, &world(&[(1, 0.9, 1)], &[]), true).unwrap_err();
        let shown: Vec<_> = mistakes.iter().map(|it| (it.field, it.message())).collect();
        let takes = "takes a whole number of at least 0, not 'x'".to_string();
        let missing = "is needed, such as 60k".to_string();
        assert_eq!(shown, [(Field::MaxJumps, takes), (Field::Cargo, missing)]);
    }

    #[test]
    fn every_field_is_an_option_of_the_command_line() {
        for field in Field::ALL {
            let mut args = vec![field.option().to_string()];
            if !field.is_flag() {
                args.push("1".to_string());
            }
            let settings = Settings::from_args(&Args::parse(args).unwrap());
            // Each option sets its field; --no-market sets the market's to off.
            let expected = match (field.is_flag(), field) {
                (false, _) => "1",
                (true, Field::Market) => "false",
                (true, _) => "",
            };
            assert_eq!(settings.get(field), Some(expected), "{field:?}");
        }
    }

    #[test]
    fn the_page_opens_on_the_forge_to_domain_where_the_data_has_them() {
        let named = |first: &str, second: &str| {
            StaticData::from_json(&serde_json::json!({
                "version": 2,
                "regions": [[10000002, first], [10000043, second]],
                "systems": [[1, "S1", 0.9, 10000002], [2, "S2", 0.9, 10000043]],
                "gates": [[1, 2], [2, 1]],
                "stations": [[60_000_001, 1, 1_000_001], [60_000_002, 2, 1_000_002]],
                "types": [{"id": 1, "name": "T1", "volume": 1.0}],
            }))
        };
        let settings = Settings::page_default(&named("The Forge", "Domain"));
        assert_eq!(settings.get(Field::From), Some("The Forge"));
        assert_eq!(settings.get(Field::To), Some("Domain"));
        assert_eq!(settings.get(Field::Cargo), Some("60k"));
        for field in Field::ALL {
            if !matches!(field, Field::From | Field::To | Field::Cargo) {
                assert!(!settings.has(field), "{field:?} is left at its default");
            }
        }
        // The defaults of a native view are not these.
        assert_eq!(Settings::default().get(Field::From), None);
        let other = named("Heimatar", "Metropolis");
        assert_eq!(Settings::page_default(&other), Settings::default());
    }

    #[test]
    fn what_is_set_goes_over_what_is_not() {
        let mut over = Settings::default();
        over.set(Field::From, Some("a"));
        let mut under = Settings::default();
        under.set(Field::From, Some("b"));
        under.set(Field::To, Some("c"));
        under.set_flag(Field::Structures, true);
        let both = over.over(under);
        assert_eq!(both.get(Field::From), Some("a"));
        assert_eq!(both.get(Field::To), Some("c"));
        assert!(both.has(Field::Structures));
    }

    #[test]
    fn a_file_value_says_what_its_field_takes() {
        let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        let (text, flag) = (Field::Cargo, Field::Structures);
        assert_eq!(text.key(), "cargo");
        assert_eq!(Field::IncludeNpcOrders.key(), "include-npc-orders");
        assert_eq!(text.said(None), Said::Nothing);
        assert_eq!(text.said(Some(&value("null"))), Said::Nothing);
        assert_eq!(text.said(Some(&value("\"60k\""))), Said::Text("60k"));
        assert_eq!(flag.said(Some(&value("false"))), Said::Flag(false));
        for (field, wrong) in [(text, "true"), (text, "5"), (flag, "\"yes\""), (flag, "[]")] {
            assert_eq!(
                field.said(Some(&value(wrong))),
                Said::Wrong,
                "{field:?} {wrong}"
            );
        }
    }

    #[test]
    fn typed_text_is_trimmed_and_blank_is_the_default() {
        let mut settings = Settings::default();
        settings.set_typed(Field::Cargo, Some(" 60k "));
        assert_eq!(settings.get(Field::Cargo), Some("60k"));
        settings.set_typed(Field::Cargo, Some("  "));
        assert_eq!(settings.get(Field::Cargo), None);
        settings.set_typed(Field::Cargo, Some("1"));
        settings.set_typed(Field::Cargo, None);
        assert_eq!(settings.get(Field::Cargo), None);
        settings.set_typed(Field::Structures, Some(""));
        assert!(settings.has(Field::Structures), "a flag has an empty text");
        settings.set_typed(Field::Structures, None);
        assert!(!settings.has(Field::Structures));
    }
}
