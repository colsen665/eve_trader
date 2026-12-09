//! Fitting text to a width. Widths are counted in terminal columns, as the terminal and the page
//! draw them: a character of a contract's title or a structure's name from ESI may take two
//! columns, or none.

use ratatui::text::Span;
use std::collections::HashMap;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The columns `text` takes.
pub(super) fn width_of(text: &str) -> usize {
    text.width()
}

/// `text` with spaces after it up to `width` columns.
pub(super) fn pad_end(text: &str, width: usize) -> String {
    format!("{text}{}", " ".repeat(width.saturating_sub(width_of(text))))
}

/// The characters of `letters`, from the first, that take at most `room` columns together.
fn fit(letters: impl Iterator<Item = char>, room: usize) -> Vec<char> {
    let mut used = 0;
    let fits = |letter: &char| {
        used += letter.width().unwrap_or(0);
        used <= room
    };
    letters.take_while(fits).collect()
}

/// The start of `text` that is at most `room` columns, and no character cut.
fn start_in(text: &str, room: usize) -> String {
    fit(text.chars(), room).into_iter().collect()
}

/// The end of `text` that is at most `room` columns.
fn end_in(text: &str, room: usize) -> String {
    fit(text.chars().rev(), room).into_iter().rev().collect()
}

/// Cuts `text` to `width`, ending a cut with an ellipsis.
pub(super) fn cut(text: &str, width: usize) -> String {
    if width_of(text) <= width {
        return text.to_string();
    }
    format!("{}…", start_in(text, width.saturating_sub(1)))
}

/// The end of `text`, with an ellipsis when the start is cut.
pub(super) fn tail(text: &str, width: usize) -> String {
    if width_of(text) <= width {
        return text.to_string();
    }
    format!("…{}", end_in(text, width.saturating_sub(1)))
}

/// The start and the end of `text`, with an ellipsis between them when it is cut.
fn middle(text: &str, width: usize) -> String {
    if width_of(text) <= width {
        return text.to_string();
    }
    let end = width.saturating_sub(1) / 2;
    let start = width.saturating_sub(1 + end);
    format!("{}…{}", start_in(text, start), end_in(text, end))
}

/// Cuts names to `width`, each in a way that no other of them ends up the same. Equal names stay
/// equal.
pub(super) fn distinct(names: &[&str], width: usize) -> Vec<String> {
    let mut taken: HashMap<String, &str> = HashMap::new();
    let mut cuts: HashMap<&str, String> = HashMap::new();
    // Those that fit are as they are, so no cut may end up as one of them.
    for name in names.iter().filter(|name| width_of(name) <= width) {
        taken.insert(name.to_string(), name);
    }
    names
        .iter()
        .map(|name| {
            let chosen = cuts.entry(name).or_insert_with(|| {
                let ways = [cut, middle, tail].into_iter().map(|way| way(name, width));
                let numbered = (2..).map(|number| {
                    let number = format!("~{number}");
                    let room = width.saturating_sub(number.len());
                    format!("{}{number}", cut(name, room))
                });
                let free = |text: &String| taken.get(text).is_none_or(|other| other == name);
                let text = ways.chain(numbered).find(free);
                let text = text.expect("some number is free");
                taken.insert(text.clone(), name);
                text
            });
            chosen.clone()
        })
        .collect()
}

/// Splits `text` into rows of at most `width`, at spaces where it can. No character is left out: a
/// word longer than a row is continued on the next. Rows after the first start with `indent`.
pub(super) fn wrap(text: &str, width: usize, indent: usize) -> Vec<String> {
    wrap_parts(text.split(' ').map(str::to_string), width, indent)
}

/// The same, for parts that are only broken when one is longer than a row. A character is never
/// split from its row, so a two-column one that does not fit starts the next row; a row too
/// narrow for one has it alone.
pub(super) fn wrap_parts(
    parts: impl IntoIterator<Item = String>,
    width: usize,
    indent: usize,
) -> Vec<String> {
    let width = width.max(1);
    let indent = indent.min(width - 1);
    let mut rows = Vec::new();
    let mut row = String::new();
    // The columns of the row so far, and those it starts with: none on the first, the indent after.
    let (mut used, mut start) = (0, 0);
    let mut empty = true;
    for part in parts {
        let gap = usize::from(!empty);
        if used + gap + width_of(&part) > width && !empty {
            rows.push(std::mem::replace(&mut row, " ".repeat(indent)));
            (used, start, empty) = (indent, indent, true);
        }
        if !empty {
            row.push(' ');
            used += 1;
        }
        for letter in part.chars() {
            let size = letter.width().unwrap_or(0);
            if used + size > width && used > start {
                rows.push(std::mem::replace(&mut row, " ".repeat(indent)));
                (used, start) = (indent, indent);
            }
            row.push(letter);
            used += size;
        }
        empty = false;
    }
    if !empty || rows.is_empty() {
        rows.push(row);
    }
    rows
}

/// Cuts `spans` to `width` as `cut` cuts a text, each span keeping its style; the ellipsis takes
/// the style of the span the cut falls in.
pub(super) fn cut_spans(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let total: usize = spans.iter().map(|span| width_of(&span.content)).sum();
    if total <= width {
        return spans;
    }
    let mut room = width.saturating_sub(1);
    let mut kept = Vec::new();
    for span in spans {
        let content = start_in(&span.content, room);
        let take = width_of(&content);
        room -= take;
        let cut_here = take < width_of(&span.content);
        let content = match cut_here {
            true => format!("{content}…"),
            false => content,
        };
        kept.push(Span::styled(content, span.style));
        if cut_here {
            break;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_ends_with_an_ellipsis() {
        assert_eq!(cut("abcdef", 4), "abc…");
        assert_eq!(cut("abc", 4), "abc");
        assert_eq!(cut("é𝛼c", 2), "é…");
        assert_eq!(tail("abcdef", 4), "…def");
        assert_eq!(tail("abcd", 4), "abcd");
    }

    #[test]
    fn names_that_differ_are_never_cut_to_the_same() {
        let names = [
            "Jita IV - Moon 4 - Caldari Navy Assembly Plant",
            "Jita IV - Moon 4 - Caldari Navy Testing Plant",
            "Jita IV - Moon 5 - Caldari Navy Assembly Plant",
            "Jita IV - Moon 6 - Caldari Navy Assembly Plant",
            "Jita IV…",
            "Jita IV - Moon 4 - Caldari Navy Assembly Plant",
        ];
        for width in 4..60 {
            let cuts = distinct(&names, width);
            assert!(
                cuts.iter().all(|it| it.chars().count() <= width),
                "{cuts:?}"
            );
            let unique: std::collections::HashSet<_> = cuts.iter().collect();
            assert_eq!(unique.len(), 5, "{cuts:?}");
            assert_eq!(cuts[0], cuts[5]);
        }
        assert_eq!(distinct(&names, 60)[0], names[0]);
        let cuts = distinct(&names, 12);
        assert_eq!(cuts[..2], ["Jita IV - M…", "Jita I…Plant"]);
        assert_eq!(distinct(&names, 8)[4], "Jita IV…");
        assert_ne!(distinct(&names, 8)[0], "Jita IV…");
    }

    #[test]
    fn wrapping_breaks_at_spaces_and_continues_long_words() {
        assert_eq!(wrap("one two three", 7, 0), ["one two", "three"]);
        assert_eq!(wrap("one two three", 7, 2), ["one two", "  three"]);
        assert_eq!(wrap("abcdefghij kl", 4, 0), ["abcd", "efgh", "ij", "kl"]);
        assert_eq!(wrap("abcdef", 4, 1), ["abcd", " ef"]);
        assert_eq!(wrap("", 4, 0), [""]);
    }

    #[test]
    fn wrapping_leaves_nothing_out_at_any_width() {
        let text = "Caldari Navy Antimatter Charge XL (Jita IV - Moon 4) é";
        for width in 1..70 {
            for indent in [0, 2] {
                let rows = wrap(text, width, indent);
                assert!(rows.iter().all(|row| row.chars().count() <= width));
                let solid = |text: &str| text.replace(' ', "");
                assert_eq!(solid(&rows.concat()), solid(text), "{width}");
            }
        }
    }

    #[test]
    fn parts_stay_whole_where_they_fit() {
        let parts = ["Old Man Star 0.3", "> Jita 0.9"].map(str::to_string);
        assert_eq!(
            wrap_parts(parts, 18, 2),
            ["Old Man Star 0.3", "  > Jita 0.9"]
        );
    }

    #[test]
    fn widths_are_those_of_the_columns_a_character_takes() {
        assert_eq!(width_of("abc"), 3);
        assert_eq!(width_of("便宜"), 4);
        // An accent takes none of its own.
        assert_eq!(width_of("e\u{301}"), 1);
        assert_eq!(cut("便宜的飞船", 6), "便宜…");
        assert_eq!(cut("便宜的飞船", 5), "便宜…");
        assert_eq!(cut("便宜的飞船", 10), "便宜的飞船");
        assert_eq!(tail("便宜的飞船", 6), "…飞船");
        assert_eq!(pad_end("便宜", 6), "便宜  ");
        assert_eq!(pad_end("便宜", 3), "便宜");
        let spans = vec![Span::raw("ab"), Span::raw("便宜的")];
        let kept = cut_spans(spans, 6);
        assert_eq!(kept[0].content, "ab");
        assert_eq!(kept[1].content, "便…");
    }

    #[test]
    fn wide_text_is_wrapped_by_its_columns_and_loses_nothing() {
        let text = "Sale 便宜的飞船出售 ミサイルとドローン e\u{301}x end";
        for width in 1..60 {
            for indent in [0, 2] {
                let rows = wrap(text, width, indent);
                let fits = |row: &String| width_of(row) <= width;
                // A row too narrow for its indent and a character holds the character alone.
                let narrow = width < 4;
                assert!(narrow || rows.iter().all(fits), "{width}: {rows:?}");
                let solid = |text: &str| text.split_whitespace().collect::<String>();
                assert_eq!(solid(&rows.concat()), solid(text), "{width}");
            }
        }
        assert_eq!(wrap("便宜的飞船", 6, 0), ["便宜的", "飞船"]);
        // A character that does not fit the rest of a row starts the next one.
        assert_eq!(wrap("a便宜", 4, 0), ["a便", "宜"]);
        assert_eq!(wrap("便宜", 1, 0), ["便", "宜"]);
        let names = ["便宜的飞船出售", "便宜的飞船出租"];
        for width in 4..20 {
            let cuts = distinct(&names, width);
            assert!(cuts.iter().all(|it| width_of(it) <= width), "{cuts:?}");
            assert_ne!(cuts[0], cuts[1], "{cuts:?}");
        }
    }
}
