//! The command line: one table of options, which parsing and `--help` both read.

use crate::format::parse_whole;

/// An option, the name of its value if it takes one, and its help line.
struct Spec {
    name: &'static str,
    value: Option<&'static str>,
    /// Whether the value may be left out, as `--logout` without a number.
    optional: bool,
    help: &'static str,
}

const fn flag(name: &'static str, help: &'static str) -> Spec {
    Spec {
        name,
        value: None,
        optional: false,
        help,
    }
}

const fn with(name: &'static str, value: &'static str, help: &'static str) -> Spec {
    Spec {
        name,
        value: Some(value),
        optional: false,
        help,
    }
}

/// An option whose value may be left out. `value` is shown in the help as it is, such as `[N]`.
const fn maybe(name: &'static str, value: &'static str, help: &'static str) -> Spec {
    Spec {
        name,
        value: Some(value),
        optional: true,
        help,
    }
}

const OPTIONS: &[Spec] = &[
    with(
        "--from",
        "PLACES",
        "Where to buy: any, a region, or a system, or several separated by commas, any of which \
         will do. region: or system: before a name that is both. any by default",
    ),
    with(
        "--to",
        "PLACES",
        "Where to sell, in the same form. any by default",
    ),
    with(
        "--from-security",
        "RANGE",
        "Security where goods are bought: 0.5, 0.5..0.7, 0.5.., any. 0.5.. by default",
    ),
    with(
        "--to-security",
        "RANGE",
        "Security where goods are sold. 0.5.. by default",
    ),
    with(
        "--route-security",
        "LEVEL",
        "Lowest security passed through on the way, or any. 0.5 by default",
    ),
    with(
        "--max-jumps",
        "N",
        "The most jumps between the two ends. No limit by default",
    ),
    flag(
        "--structures",
        "Include player structures, flagged. Whether you can dock there is not known",
    ),
    flag(
        "--no-market",
        "Leave the market's sell orders out of the sources, so that goods come from contracts or \
         assets only. With neither --contracts nor --assets a scan asks ESI for nothing. The \
         market is a source by default",
    ),
    flag(
        "--contracts",
        "Buy public item-exchange contracts too, asking ESI for the items of up to \
         --contract-scan-count of them a scan, and the view the rest between scans. Off by default",
    ),
    with(
        "--contract-scan-count",
        "N",
        "How many contracts a scan asks the items of with --contracts, newest first: 1 to 50000. \
         500 by default",
    ),
    flag(
        "--assets",
        "Haul the items in the logged-in characters' hangars too, valued at what the best bid \
         where they are pays after tax. A deal carries one character's assets. Needs --login with \
         the assets scope. The view has it as the Assets checkbox. Off by default",
    ),
    with(
        "--cargo",
        "M3",
        "The hold's size, such as 60k. Needed by --report",
    ),
    with(
        "--budget",
        "ISK",
        "The most the goods may cost, such as 2B. No limit by default",
    ),
    with(
        "--collateral",
        "ISK",
        "The most the goods may sell for, on every route. No limit by default",
    ),
    with(
        "--extra-cost",
        "ISK",
        "A fixed cost of each haul, such as 2M, taken from its profit and added to its cost, not \
         to the budget. 0 by default",
    ),
    with(
        "--extra-cost-per-jump",
        "ISK",
        "A cost of each jump of a haul, source to destination, counted as --extra-cost is. 0 by \
         default",
    ),
    with(
        "--min-profit",
        "ISK",
        "The least profit of a deal, 1M by default. 0 for none",
    ),
    with(
        "--min-roi",
        "PERCENT",
        "The least profit of a deal, in percent of its cost. A deal below it is filled again \
         under a higher least return of each unit, up to it. None by default",
    ),
    with(
        "--min-item-roi",
        "PERCENT",
        "The least return of each unit carried, its sale after tax less its price, in percent of \
         its price. A unit below it is left out; a contract is held to it as a whole. None by \
         default",
    ),
    with(
        "--accounting",
        "LEVEL",
        "The Accounting skill, 0 to 5, for the sales tax. 0 by default",
    ),
    with(
        "--skip-bids",
        "N",
        "Price every item as if its N best bids did not exist, in case they go",
    ),
    with(
        "--min-bids",
        "N",
        "The least buy orders within 10% of an item's best bid",
    ),
    with(
        "--min-volume",
        "UNITS",
        "The least units on the buy orders within 10% of an item's best bid",
    ),
    with(
        "--max-spread",
        "PERCENT",
        "The most the lowest ask may be above the best bid, in percent of the bid",
    ),
    with(
        "--min-imbalance",
        "PERCENT",
        "The least units bid less units offered, each within 10% of the best, -100 to 100",
    ),
    flag(
        "--include-npc-orders",
        "Sell to NPC buy orders too, and count them in the bid filters. Left out by default",
    ),
    flag(
        "--hide-flagged",
        "Leave suspicious items out of every cargo",
    ),
    with(
        "--sort",
        "KEY",
        "jump, profit, roi, or m3: by profit per jump, profit, return, or profit per m3. jump by \
         default",
    ),
    with(
        "--depth",
        "N",
        "How many deals to list, 10 by default, at most 1000",
    ),
    with(
        "--preset",
        "NAME",
        "Start with the fields of the filters that the view saved as NAME with Ctrl-S. The options \
         given here go over them, and they over the view's saved settings",
    ),
    flag("--report", "Scan, and print the best deals"),
    flag(
        "--interest",
        "With --report: fetch only the items of interest for the hold's size, by item or by \
         region where that costs fewer tokens",
    ),
    flag("--scan-stats", "Scan, and print what it found and cost"),
    flag(
        "--update-static",
        "Download the static data again, about 100 MB. Alone, print what it holds",
    ),
    flag(
        "--clear-cache",
        "Delete the cached ESI responses, and nothing else",
    ),
    flag(
        "--login",
        "Log in one more EVE character, for setting waypoints and reading its assets: print the \
         address of EVE's login page, and wait for its answer on 127.0.0.1 and ::1. The \
         characters logged in before stay. Needs the application's client ID and port in \
         sso.json in the configuration directory",
    ),
    flag(
        "--list",
        "Print the EVE characters logged in, each with its number, and whether its login lacks \
         the assets scope",
    ),
    maybe(
        "--logout",
        "N",
        "Log out the EVE character with the number N that --list gives, and only it; \
         --logout all logs out every one and deletes login.json, also a damaged one",
    ),
    with("--cache-dir", "DIR", "Keep the cached ESI responses in DIR"),
    with(
        "--cache-minutes",
        "N",
        "Use cached responses up to N minutes past their expiry, 0 by default",
    ),
    flag(
        "--expire",
        "Ask ESI even when a cached response is current, except for a contract's items",
    ),
    with(
        "--max-inflight",
        "N",
        "Requests sent at once, 4 by default, at most 64",
    ),
    flag(
        "--verbose",
        "Log to standard error, and print where files are kept",
    ),
    flag("--version", "Print the version"),
    flag("--help", "Print this help"),
];

/// The names of every option, in the order of the help.
pub fn names() -> impl Iterator<Item = &'static str> {
    OPTIONS.iter().map(|spec| spec.name)
}

/// The options given, in the form they were written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args {
    given: Vec<(&'static str, Option<String>)>,
}

impl Args {
    /// Reads the arguments, or says everything that is wrong with them.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, Vec<String>> {
        let mut parsed = Self::default();
        let mut errors = Vec::new();
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (arg.as_str(), None),
            };
            let Some(spec) = OPTIONS.iter().find(|spec| spec.name == name) else {
                errors.push(format!("unknown option {arg}"));
                continue;
            };
            let value = match (spec.value, inline) {
                (None, None) => None,
                (None, Some(_)) => {
                    errors.push(format!("{name} takes no value"));
                    continue;
                }
                (Some(_), Some(value)) => Some(value),
                (Some(_), None) if spec.optional => args.next_if(|next| !next.starts_with("--")),
                // A value may start with a dash, such as a security of -0.5..0, but an option
                // name is never one.
                (Some(meta), None) => match args.next_if(|next| !next.starts_with("--")) {
                    Some(value) => Some(value),
                    None => {
                        errors.push(format!("{name} needs a value: {name} {meta}"));
                        continue;
                    }
                },
            };
            if parsed.given.iter().any(|(given, _)| *given == spec.name) {
                errors.push(format!("{name} is given twice"));
                continue;
            }
            parsed.given.push((spec.name, value));
        }
        if errors.is_empty() {
            Ok(parsed)
        } else {
            Err(errors)
        }
    }

    pub fn has(&self, name: &str) -> bool {
        debug_assert!(
            OPTIONS.iter().any(|spec| spec.name == name),
            "{name} is not an option"
        );
        self.given.iter().any(|(given, _)| *given == name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        debug_assert!(
            OPTIONS.iter().any(|spec| spec.name == name),
            "{name} is not an option"
        );
        self.given
            .iter()
            .find(|(given, _)| *given == name)
            .and_then(|(_, value)| value.as_deref())
    }

    /// A whole number of at least `least`, or `None` when the option is not given.
    pub fn whole(&self, name: &str, least: u64) -> Result<Option<u64>, String> {
        let Some(text) = self.value(name) else {
            return Ok(None);
        };
        parse_whole(text, least)
            .map(Some)
            .map_err(|what| format!("{name} takes {what}"))
    }
}

/// The widest line of `--help`, in columns.
const HELP_WIDTH: usize = 80;

/// What `--help` says before the options, a paragraph each.
const PREAMBLE: &[&str] = &[
    "Without --report, --scan-stats, --update-static, --clear-cache, --login, --list, --logout, \
     --version, or --help, it opens the view, where ? lists the keys. The view keeps its \
     settings, and the options given here go over them. In the filters, Ctrl-S saves the \
     fields under a name and Ctrl-O loads one.",
];

/// What `--help` says after the options, a paragraph each. The legend of the flags follows.
const NOTES: &[&str] = &[
    "Goods are bought from sell orders and sold into buy orders at once. A cargo is filled \
     greedily, so it is not guaranteed to be the best mix. The sales tax is that of the Accounting \
     level, and half of it at Amarr VIII (Oris) - Emperor Family Academy before 2027-05-10, by \
     CCP's notes and not verified in game.",
    "The bid filters leave a best bid out of the prices until the ones behind it pass, and never \
     look at what is bought, nor at the value of an asset. Each is off unless set. NPC buy orders are left out, entirely, unless \
     --include-npc-orders is given: an order lasting over 90 days at a station whose owning \
     corporation lists its type as demand is taken to be one, which is not verified in game \
     outside The Forge. With the flag they are never filtered and count towards the figures of \
     the others. NPC sell orders are always used. Spread and imbalance also fetch the \
     destination's sell orders.",
    "--verbose prints where the static data, the cache, and the settings are kept.",
];

/// The words of `text` in lines of at most `width` columns. A word wider than that has a line of
/// its own.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

pub fn help() -> String {
    let left = |spec: &Spec| match (spec.value, spec.optional) {
        (Some(value), false) => format!("{} {value}", spec.name),
        (Some(value), true) => format!("{} [{value}]", spec.name),
        (None, _) => spec.name.to_string(),
    };
    let width = OPTIONS
        .iter()
        .map(|spec| left(spec).len())
        .max()
        .unwrap_or(0);
    let paragraph = |text: &str| wrap(text, HELP_WIDTH).join("\n") + "\n\n";
    let mut text = format!(
        "eve_trader {}\nFinds profitable hauls between EVE Online stations.\n\n\
         Usage: eve_trader [OPTIONS]\n\n",
        env!("CARGO_PKG_VERSION")
    );
    for part in PREAMBLE {
        text.push_str(&paragraph(part));
    }
    text.push_str("Options:\n");
    // The help of an option goes on in lines under its own column.
    let indent = 2 + width + 2;
    for spec in OPTIONS {
        let lines = wrap(spec.help, HELP_WIDTH - indent);
        for (index, line) in lines.iter().enumerate() {
            let start = if index == 0 {
                left(spec)
            } else {
                String::new()
            };
            text.push_str(&format!("  {start:width$}  {line}\n"));
        }
    }
    text.push('\n');
    for part in NOTES {
        text.push_str(&paragraph(part));
    }
    text.push_str("Flags in the list:\n");
    text.push_str(&paragraph(crate::deals::flags::LEGEND));
    text.truncate(text.trim_end().len());
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Field;
    use std::collections::BTreeSet;

    fn parse(args: &[&str]) -> Result<Args, Vec<String>> {
        Args::parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn options_and_values_are_read() {
        let args = parse(&["--verbose", "--max-inflight", "8", "--cache-dir=/x=y"]).unwrap();
        assert!(args.has("--verbose") && !args.has("--expire"));
        assert_eq!(args.whole("--max-inflight", 1), Ok(Some(8)));
        assert_eq!(args.value("--cache-dir"), Some("/x=y"));
        assert_eq!(args.whole("--cache-minutes", 0), Ok(None));
    }

    #[test]
    fn every_mistake_is_reported_at_once() {
        let errors = parse(&["--nope", "--max-inflight", "--expire=1", "stray"]).unwrap_err();
        assert_eq!(errors.len(), 4, "{errors:?}");
        assert!(parse(&["--expire", "--expire"]).is_err());
    }

    #[test]
    fn a_number_out_of_range_is_refused() {
        for text in ["0", "-1", "x", "1.5"] {
            let args = parse(&["--max-inflight", text]).unwrap();
            assert!(args.whole("--max-inflight", 1).is_err(), "{text}");
        }
    }

    /// The option names that `source` writes as a whole string literal, such as `"--report"`.
    fn literals_in(source: &str) -> BTreeSet<&str> {
        source
            .match_indices("\"--")
            .filter_map(|(at, _)| {
                let rest = &source[at + 1..];
                let end =
                    rest.find(|letter: char| !(letter.is_ascii_lowercase() || letter == '-'))?;
                rest[end..].starts_with('"').then(|| &rest[..end])
            })
            .collect()
    }

    #[test]
    fn the_help_has_every_option_of_the_table_and_each_is_read() {
        let help = help();
        let table: BTreeSet<&str> = OPTIONS.iter().map(|spec| spec.name).collect();
        assert_eq!(
            table.len(),
            OPTIONS.len(),
            "an option is in the table twice"
        );
        let fields: BTreeSet<&str> = Field::ALL.iter().map(|field| field.option()).collect();
        let main = literals_in(include_str!("main.rs"));
        for spec in OPTIONS {
            assert!(!spec.help.trim().is_empty(), "{} has no help", spec.name);
            let lines: Vec<&str> = help.lines().collect();
            let at = lines.iter().position(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                let value = spec.value.is_none_or(|value| {
                    let shown = match spec.optional {
                        true => format!("[{value}]"),
                        false => value.to_string(),
                    };
                    words.get(1) == Some(&shown.as_str())
                });
                words.first() == Some(&spec.name) && value
            });
            let indent = " ".repeat(help_column(&help));
            // The option's line and those that go on under its help column.
            let shown = at.map(|at| {
                let rest = lines[at + 1..]
                    .iter()
                    .take_while(|line| line.starts_with(&indent));
                let words = std::iter::once(lines[at]).chain(rest.copied());
                words
                    .flat_map(str::split_whitespace)
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            let expected = spec.help.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                shown.is_some_and(|shown| shown.ends_with(&expected)),
                "{} has no line of its own in the help",
                spec.name
            );
            assert!(
                fields.contains(spec.name) || main.contains(spec.name),
                "{} is in the help, and nothing reads it",
                spec.name
            );
        }
        for name in fields.iter().chain(&main) {
            assert!(table.contains(name), "{name} is read, and has no help");
        }
        for field in Field::ALL {
            let spec = OPTIONS.iter().find(|spec| spec.name == field.option());
            assert_eq!(
                spec.map(|spec| spec.value.is_none()),
                Some(field.is_flag()),
                "{field:?}"
            );
        }
    }

    /// The column where the help of the options starts.
    fn help_column(help: &str) -> usize {
        let first = help.lines().find(|line| line.starts_with("  --")).unwrap();
        let name_end = 2 + first[2..].find("  ").unwrap();
        name_end + first[name_end..].len() - first[name_end..].trim_start().len()
    }

    #[test]
    fn the_help_fits_in_80_columns_and_goes_on_under_its_column() {
        let help = help();
        let column = help_column(&help);
        for line in help.lines() {
            assert!(line.chars().count() <= HELP_WIDTH, "{line}");
            assert_eq!(line, line.trim_end(), "space at the end");
            // Words are one space apart, past the gap before the help of an option.
            let words = match line.starts_with("  --") {
                true => &line[column..],
                false => line.trim_start(),
            };
            assert!(!words.contains("  "), "{line}");
        }
        let options = help
            .lines()
            .skip_while(|line| *line != "Options:")
            .skip(1)
            .take_while(|line| !line.is_empty());
        let mut continued = 0;
        for line in options {
            let indent = line.len() - line.trim_start().len();
            if indent == 2 && line.trim_start().starts_with("--") {
                assert_eq!(&line[column - 2..column], "  ", "{line}");
                assert_ne!(&line[column..column + 1], " ", "{line}");
            } else {
                assert_eq!(indent, column, "{line}");
                continued += 1;
            }
        }
        assert!(continued > 0, "no help goes on, so no indent was checked");
        assert_eq!(wrap("a bb ccc", 4), ["a bb", "ccc"]);
        assert_eq!(wrap("wordier", 3), ["wordier"]);
    }

    /// Every word of `text` that starts with two dashes and a letter, such as `--cargo`.
    fn options_in(text: &str) -> BTreeSet<&str> {
        let is_name = |letter: char| letter.is_ascii_lowercase() || letter == '-';
        text.match_indices("--")
            .filter(|(at, _)| !text[..*at].ends_with(is_name))
            .filter_map(|(at, _)| {
                let rest = &text[at..];
                let end = 2 + rest[2..]
                    .find(|letter: char| !is_name(letter))
                    .unwrap_or(rest.len() - 2);
                let name = rest[..end].trim_end_matches('-');
                rest[2..]
                    .starts_with(|letter: char| letter.is_ascii_lowercase())
                    .then_some(name)
            })
            .collect()
    }

    #[test]
    fn the_readme_has_a_row_for_every_option_and_names_no_other() {
        let readme = include_str!("../README.md");
        let table: BTreeSet<&str> = OPTIONS.iter().map(|spec| spec.name).collect();
        let rows: Vec<&str> = readme
            .lines()
            .filter_map(|line| line.strip_prefix("| `"))
            .filter_map(|row| row.split(['`', ' ']).next())
            .filter(|name| name.starts_with("--"))
            .collect();
        assert_eq!(rows.len(), table.len(), "{rows:?}");
        assert_eq!(rows.into_iter().collect::<BTreeSet<_>>(), table);
        // Commands of other programs, such as the build, have options of their own.
        let named: BTreeSet<&str> = readme
            .lines()
            .filter(|line| !line.starts_with("cargo ") && !line.starts_with("trunk "))
            .flat_map(options_in)
            .collect();
        assert_eq!(named, table);
    }

    #[test]
    fn the_help_and_the_readme_explain_the_letter_c_that_is_no_warning() {
        let help: String = help().split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(help.contains("C: buys a public contract"), "{help}");
        let readme: String = include_str!("../README.md")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for part in [
            "also has `C` after them",
            "`C` marks and does not warn",
            "`F` and `--hide-flagged` leave the haul in",
        ] {
            assert!(readme.contains(part), "{part}");
        }
    }

    #[test]
    fn contracts_are_a_flag_in_the_help_and_the_readme_that_say_they_are_off_by_default() {
        let spec = OPTIONS
            .iter()
            .find(|spec| spec.name == "--contracts")
            .unwrap();
        assert!(spec.value.is_none(), "a flag takes no value");
        let args = Args::parse(["--contracts".to_string()]).unwrap();
        assert!(args.has("--contracts"));
        let help: String = help().split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            help.contains("--contracts Buy public item-exchange contracts too, asking ESI for the items of up to --contract-scan-count of them a scan, and the view the rest between scans. Off by default"),
            "{help}"
        );
        let readme = include_str!("../README.md");
        let row = readme
            .lines()
            .find(|line| line.starts_with("| `--contracts`"));
        let row = row.expect("a row for --contracts");
        for part in [
            "at most `--contract-scan-count` a scan",
            "Off by default",
            "`--interest`",
        ] {
            assert!(row.contains(part), "{part} in {row}");
        }
    }

    #[test]
    fn assets_are_a_flag_after_the_contracts_in_the_help_and_the_readme_and_off_by_default() {
        let spec = OPTIONS.iter().find(|spec| spec.name == "--assets").unwrap();
        assert!(spec.value.is_none(), "a flag takes no value");
        let args = Args::parse(["--assets".to_string()]).unwrap();
        assert!(args.has("--assets"));
        let help: String = help().split_whitespace().collect::<Vec<_>>().join(" ");
        for part in [
            "--assets Haul the items in the logged-in characters' hangars too",
            "A deal carries one character's assets",
            "Off by default",
        ] {
            assert!(help.contains(part), "{part} in {help}");
        }
        let readme = include_str!("../README.md");
        let row = readme.lines().find(|line| line.starts_with("| `--assets`"));
        let row = row.expect("a row for --assets");
        for part in ["Off by default", "`--login`", "best bid", "`--budget`"] {
            assert!(row.contains(part), "{part} in {row}");
        }
        // After the contracts and their count in the help (ADR 0037).
        let names: Vec<&str> = OPTIONS.iter().map(|spec| spec.name).collect();
        let at = |name: &str| names.iter().position(|it| *it == name).unwrap();
        assert_eq!(at("--assets"), at("--contract-scan-count") + 1);
    }

    #[test]
    fn no_market_is_a_flag_in_the_help_and_the_readme_that_say_the_market_is_on_by_default() {
        let spec = OPTIONS
            .iter()
            .find(|spec| spec.name == "--no-market")
            .unwrap();
        assert!(spec.value.is_none(), "a flag takes no value");
        let args = Args::parse(["--no-market".to_string()]).unwrap();
        assert!(args.has("--no-market"));
        let help: String = help().split_whitespace().collect::<Vec<_>>().join(" ");
        for part in [
            "--no-market Leave the market's sell orders out of the sources",
            "a scan asks ESI for nothing",
            "The market is a source by default",
        ] {
            assert!(help.contains(part), "{part} in {help}");
        }
        let readme = include_str!("../README.md");
        let row = readme
            .lines()
            .find(|line| line.starts_with("| `--no-market`"));
        let row = row.expect("a row for --no-market");
        for part in ["sell orders", "`--contracts`", "On by default"] {
            assert!(row.contains(part), "{part} in {row}");
        }
        // Its row follows --structures and comes before --contracts, in the help as in the README.
        let rows: Vec<&str> = readme
            .lines()
            .filter(|line| line.starts_with("| `--"))
            .collect();
        let at = |name: &str| {
            rows.iter()
                .position(|row| row.starts_with(&format!("| `{name}")))
        };
        assert_eq!(at("--no-market"), at("--structures").map(|at| at + 1));
        assert_eq!(at("--contracts"), at("--no-market").map(|at| at + 1));
        let names: Vec<&str> = OPTIONS.iter().map(|spec| spec.name).collect();
        let at = |name: &str| names.iter().position(|it| *it == name).unwrap();
        assert_eq!(at("--no-market"), at("--structures") + 1);
        assert_eq!(at("--contracts"), at("--no-market") + 1);
    }

    #[test]
    fn the_contract_scan_count_follows_contracts_in_the_help_and_the_readme_with_its_bounds() {
        let spec = OPTIONS
            .iter()
            .find(|spec| spec.name == "--contract-scan-count")
            .unwrap();
        assert_eq!(spec.value, Some("N"));
        let names: Vec<&str> = OPTIONS.iter().map(|spec| spec.name).collect();
        let at = |name: &str| names.iter().position(|it| *it == name).unwrap();
        assert_eq!(at("--contract-scan-count"), at("--contracts") + 1);
        let args = Args::parse(["--contract-scan-count".to_string(), "7".to_string()]).unwrap();
        assert_eq!(args.value("--contract-scan-count"), Some("7"));
        let readme = include_str!("../README.md");
        let row = readme
            .lines()
            .find(|line| line.starts_with("| `--contract-scan-count N`"))
            .expect("a row for --contract-scan-count");
        for part in ["1 to 50000", "500 by default", "`--contracts`"] {
            assert!(row.contains(part), "{part} in {row}");
        }
        assert!(spec.help.contains("1 to 50000") && spec.help.contains("500 by default"));
    }
}
