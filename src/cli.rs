//! The command line: one table of options, which parsing and `--help` both read.

/// An option, the name of its value if it takes one, and its help line.
struct Spec {
    name: &'static str,
    value: Option<&'static str>,
    help: &'static str,
}

const fn flag(name: &'static str, help: &'static str) -> Spec {
    Spec {
        name,
        value: None,
        help,
    }
}

const fn with(name: &'static str, value: &'static str, help: &'static str) -> Spec {
    Spec {
        name,
        value: Some(value),
        help,
    }
}

const OPTIONS: &[Spec] = &[
    flag(
        "--update-static",
        "Download the static data again, about 100 MB",
    ),
    flag("--clear-cache", "Delete the cached ESI responses"),
    with("--cache-dir", "DIR", "Keep the cached ESI responses in DIR"),
    with(
        "--cache-minutes",
        "N",
        "Use cached responses up to N minutes past their expiry",
    ),
    flag("--expire", "Ask ESI even when a cached response is current"),
    with("--max-inflight", "N", "Requests sent at once, 4 by default"),
    flag(
        "--verbose",
        "Log to standard error, and print where files are kept",
    ),
    flag("--version", "Print the version"),
    flag("--help", "Print this help"),
];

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
        match text.trim().parse() {
            Ok(number) if number >= least => Ok(Some(number)),
            _ => Err(format!(
                "{name} takes a whole number of at least {least}, not '{text}'"
            )),
        }
    }
}

pub fn help() -> String {
    let left = |spec: &Spec| match spec.value {
        Some(value) => format!("{} {value}", spec.name),
        None => spec.name.to_string(),
    };
    let width = OPTIONS
        .iter()
        .map(|spec| left(spec).len())
        .max()
        .unwrap_or(0);
    let mut text = format!(
        "eve_trader {}\nFinds profitable hauls between EVE Online stations.\n\nOptions:\n",
        env!("CARGO_PKG_VERSION")
    );
    for spec in OPTIONS {
        text.push_str(&format!("  {:width$}  {}\n", left(spec), spec.help));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn the_help_lists_every_option() {
        let help = help();
        for spec in OPTIONS {
            assert!(help.contains(spec.name), "{}", spec.name);
            assert!(!spec.help.is_empty());
        }
    }
}
