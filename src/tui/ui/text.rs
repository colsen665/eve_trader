//! Fitting text to a width. Widths are counted in characters: every name in the static data has
//! characters one column wide.

use ratatui::text::Span;
use std::collections::HashMap;

/// Cuts `text` to `width`, ending a cut with an ellipsis.
pub(super) fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let kept: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{kept}…")
}

/// The end of `text`, with an ellipsis when the start is cut.
pub(super) fn tail(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    let kept: String = text.chars().skip(count - width.saturating_sub(1)).collect();
    format!("…{kept}")
}

/// The start and the end of `text`, with an ellipsis between them when it is cut.
fn middle(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    let end = width.saturating_sub(1) / 2;
    let start = width.saturating_sub(1 + end);
    let kept: String = text.chars().take(start).collect();
    let rest: String = text.chars().skip(count - end).collect();
    format!("{kept}…{rest}")
}

/// Cuts names to `width`, each in a way that no other of them ends up the same. Equal names stay
/// equal.
pub(super) fn distinct(names: &[&str], width: usize) -> Vec<String> {
    let mut taken: HashMap<String, &str> = HashMap::new();
    let mut cuts: HashMap<&str, String> = HashMap::new();
    // Those that fit are as they are, so no cut may end up as one of them.
    for name in names.iter().filter(|name| name.chars().count() <= width) {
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

/// The same, for parts that are only broken when one is longer than a row.
pub(super) fn wrap_parts(
    parts: impl IntoIterator<Item = String>,
    width: usize,
    indent: usize,
) -> Vec<String> {
    let width = width.max(1);
    let indent = indent.min(width - 1);
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    let mut empty = true;
    for part in parts {
        let mut letters: Vec<char> = part.chars().collect();
        let gap = usize::from(!empty);
        if used + gap + letters.len() > width && !empty {
            rows.push(std::mem::replace(&mut row, " ".repeat(indent)));
            used = indent;
            empty = true;
        }
        if !empty {
            row.push(' ');
            used += 1;
        }
        while used + letters.len() > width {
            let rest = letters.split_off(width - used);
            row.extend(letters);
            rows.push(std::mem::replace(&mut row, " ".repeat(indent)));
            used = indent;
            letters = rest;
        }
        used += letters.len();
        row.extend(letters);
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
    let total: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    if total <= width {
        return spans;
    }
    let mut room = width.saturating_sub(1);
    let mut kept = Vec::new();
    for span in spans {
        let count = span.content.chars().count();
        let take = count.min(room);
        room -= take;
        let content: String = span.content.chars().take(take).collect();
        let cut_here = take < count;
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
}
