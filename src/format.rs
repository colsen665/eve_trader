/// Insert thousands separators into a string of digits.
pub fn group_digits(digits: &str) -> String {
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    grouped
}

/// Format a number with thousands separators and the given number of decimals.
pub fn format_number(value: f64, decimals: usize) -> String {
    let text = format!("{:.*}", decimals, value.abs());
    // No sign for what rounds to nothing: -0.0 and -0.001 are not shown as -0.00.
    let sign = if value < 0.0 && text.bytes().any(|digit| matches!(digit, b'1'..=b'9')) {
        "-"
    } else {
        ""
    };
    match text.split_once('.') {
        Some((int_part, frac_part)) => format!("{}{}.{}", sign, group_digits(int_part), frac_part),
        None => format!("{}{}", sign, group_digits(&text)),
    }
}

/// [`format_number`] for a value that may be unknown, which reads `n/a`.
pub fn format_optional(value: Option<f64>, decimals: usize) -> String {
    value.map_or_else(|| "n/a".to_string(), |value| format_number(value, decimals))
}

/// Format an ISK amount, shown in millions or billions when large enough.
pub fn format_isk(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude >= 1e9 {
        format!("{:.2} billion ISK", value / 1e9)
    } else if magnitude >= 1e6 {
        format!("{:.2} million ISK", value / 1e6)
    } else {
        format!("{} ISK", format_number(value, 2))
    }
}

/// An amount with its unit as a letter, such as `1.23B`. Three figures are shown.
pub fn short(value: f64) -> String {
    if !value.is_finite() {
        return "n/a".to_string();
    }
    let units = [(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "k")];
    for (size, letter) in units {
        // 999.95k would be written as 1000k.
        if value.abs() >= size * 0.9995 {
            let scaled = value / size;
            let decimals = match scaled.abs() {
                figure if figure >= 99.95 => 0,
                figure if figure >= 9.995 => 1,
                _ => 2,
            };
            return format!("{scaled:.decimals$}{letter}");
        }
    }
    // Rounding to nothing reads 0.00, not -0.00.
    format!("{value:.2}").replace("-0.00", "0.00")
}

/// Reads an amount such as `60000`, `60,000`, `60k`, `1.5M`, or `2B`. It has to be above zero.
pub fn parse_amount(text: &str) -> Result<f64, String> {
    let plain = text.trim().replace([',', '_', ' '], "");
    let (digits, size) = match plain
        .chars()
        .last()
        .map(|letter| letter.to_ascii_lowercase())
    {
        Some('k') => (&plain[..plain.len() - 1], 1e3),
        Some('m') => (&plain[..plain.len() - 1], 1e6),
        Some('b') => (&plain[..plain.len() - 1], 1e9),
        Some('t') => (&plain[..plain.len() - 1], 1e12),
        _ => (plain.as_str(), 1.0),
    };
    let numeric = digits
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'.');
    match digits.parse::<f64>() {
        Ok(number) if numeric && number > 0.0 => Ok(number * size),
        _ => Err(format!(
            "'{text}' is not an amount above zero, such as 60k, 1.5M, or 2B"
        )),
    }
}

/// Reads a whole number of at least `least`, or says what is needed instead.
pub fn parse_whole(text: &str, least: u64) -> Result<u64, String> {
    match text.trim().parse() {
        Ok(number) if number >= least => Ok(number),
        _ => Err(format!("a whole number of at least {least}, not '{text}'")),
    }
}

/// `noun` in the form that agrees with `count`: as it is for one, with an `s` after it
/// otherwise (`unit`, `units`).
pub fn agree(count: u64, noun: &str) -> String {
    match count {
        1 => noun.to_string(),
        _ => format!("{noun}s"),
    }
}

/// `count` and `noun` in the form that agrees with it: `1 item`, `0 items`, `12 items`.
pub fn plural(count: usize, noun: &str) -> String {
    format!("{count} {}", agree(count as u64, noun))
}

/// A time span in its largest unit, such as `4m`.
pub fn age(seconds: i64) -> String {
    match seconds.max(0) {
        seconds if seconds < 60 => format!("{seconds}s"),
        seconds if seconds < 3600 => format!("{}m", seconds / 60),
        seconds if seconds < 86400 => format!("{}h", seconds / 3600),
        seconds => format!("{}d", seconds / 86400),
    }
}

/// The error's text followed by those of its sources. reqwest leaves the cause out of its own
/// text, such as a timeout or a refused `http://` address.
pub fn with_sources(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

/// What is wrong with a JSON text, without any of the text: its kind and where.
pub fn json_problem(error: &serde_json::Error) -> String {
    use serde_json::error::Category;
    let kind = match error.classify() {
        Category::Io => "it could not be read",
        Category::Syntax => "it is not JSON",
        Category::Data => "a field is missing or of the wrong kind",
        Category::Eof => "it ends too soon",
    };
    format!("{kind}, at line {} column {}", error.line(), error.column())
}

/// Text from outside, such as ESI's, with every control character replaced, so that a terminal
/// it is printed to obeys none of it and no line breaks in it. So is every character that reorders
/// the text around it, the left-to-right and right-to-left marks, embeddings, overrides and
/// isolates, and the Arabic letter mark: they would show a name or a contract's title in an order
/// other than the one it is stored in, so that the end of a line is not the end of its text.
pub fn printable(text: &str) -> String {
    let reorders = |letter: char| {
        matches!(
            letter,
            '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{61c}'
        )
    };
    text.replace(
        |letter: char| letter.is_control() || reorders(letter),
        "\u{fffd}",
    )
}

/// `text` cut to `most` characters, with `...` where it was cut.
pub fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{}...", &text[..at]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_noun_agrees_with_its_count() {
        assert_eq!(agree(0, "unit"), "units");
        assert_eq!(agree(1, "unit"), "unit");
        assert_eq!(agree(2, "unit"), "units");
        let counted: Vec<String> = [0, 1, 2, 1200].map(|count| plural(count, "item")).into();
        assert_eq!(counted, ["0 items", "1 item", "2 items", "1200 items"]);
    }

    #[test]
    fn control_characters_are_replaced() {
        assert_eq!(
            printable("a\u{1b}[31mb\u{9b}2Jc\nd\te"),
            "a\u{fffd}[31mb\u{fffd}2Jc\u{fffd}d\u{fffd}e"
        );
        assert_eq!(printable("Jita IV - Moon 4 ü"), "Jita IV - Moon 4 ü");
    }

    #[test]
    fn characters_that_reorder_text_are_replaced() {
        // The marks, the embeddings and overrides, the isolates, and the Arabic letter mark.
        let reorder = ('\u{200e}'..='\u{200f}')
            .chain('\u{202a}'..='\u{202e}')
            .chain('\u{2066}'..='\u{2069}')
            .chain(['\u{61c}']);
        for mark in reorder {
            let text = format!("Cheap{mark}ships");
            assert_eq!(printable(&text), "Cheap\u{fffd}ships", "{:x}", mark as u32);
        }
        let text = "\u{202e}gnp.exe";
        assert_eq!(printable(text), "\u{fffd}gnp.exe");
        // Those next to them stay: a joiner, spaces and marks of no direction, and the characters beside the ranges.
        for kept in [
            '\u{200b}', '\u{200d}', '\u{2060}', '\u{2065}', '\u{202f}', '\u{2070}',
        ] {
            let text = format!("a{kept}b");
            assert_eq!(printable(&text), text, "{:x}", kept as u32);
        }
        assert_eq!(printable("שלום עולם مرحبا"), "שלום עולם مرحبا");
    }

    #[test]
    fn short_amounts_keep_three_figures() {
        let cases = [
            (0.5, "0.50"),
            (999.0, "999.00"),
            (999.9, "1.00k"),
            (12_345.0, "12.3k"),
            (123_456.0, "123k"),
            (999_999.0, "1.00M"),
            (2.5e9, "2.50B"),
            (-3.21e6, "-3.21M"),
            (f64::INFINITY, "n/a"),
        ];
        for (value, text) in cases {
            assert_eq!(short(value), text, "{value}");
        }
    }

    #[test]
    fn amounts_are_read_with_their_units() {
        let cases = [
            ("60000", 6e4),
            ("60,000", 6e4),
            ("60k", 6e4),
            ("1.5M", 1.5e6),
            ("2 b", 2e9),
        ];
        for (text, value) in cases {
            assert_eq!(parse_amount(text), Ok(value), "{text}");
        }
        for bad in ["", "k", "-5", "0", "1e9", "inf", "nan", "5x", "1.2.3", "é"] {
            assert!(parse_amount(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_whole_number_may_be_the_least() {
        assert_eq!(parse_whole("0", 0), Ok(0));
        assert_eq!(parse_whole(" 1 ", 1), Ok(1));
        for bad in ["0", "-1", "1.5", "x", ""] {
            assert!(parse_whole(bad, 1).is_err(), "{bad}");
        }
    }

    #[test]
    fn ages_are_in_their_largest_unit() {
        assert_eq!(
            [age(-5), age(59), age(60), age(7200), age(200_000)],
            ["0s", "59s", "1m", "2h", "2d"]
        );
    }

    #[test]
    fn format_number_groups_thousands() {
        assert_eq!(format_number(1234567.891, 2), "1,234,567.89");
        assert_eq!(format_number(-1234.5, 1), "-1,234.5");
        assert_eq!(format_number(999.0, 0), "999");
    }

    #[test]
    fn nothing_is_never_shown_with_a_sign() {
        let nothing = [-0.0, -0.001, -0.004];
        assert_eq!(nothing.map(|value| format_number(value, 2)), ["0.00"; 3]);
        assert_eq!(format_number(-0.4, 0), "0");
        assert_eq!(format_number(-0.006, 2), "-0.01");
        assert_eq!(nothing.map(short), ["0.00"; 3]);
        assert_eq!(short(-0.001), "0.00");
        assert_eq!(short(-12.5), "-12.50");
    }

    #[test]
    fn an_unknown_value_reads_n_a() {
        assert_eq!(format_optional(None, 2), "n/a");
        assert_eq!(format_optional(Some(1234.5), 2), "1,234.50");
    }

    #[test]
    fn format_isk_uses_the_largest_fitting_unit() {
        assert_eq!(format_isk(2_500_000_000.0), "2.50 billion ISK");
        assert_eq!(format_isk(3_000_000.0), "3.00 million ISK");
        assert_eq!(format_isk(999.5), "999.50 ISK");
    }
}
