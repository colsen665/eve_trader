//! How a scan is going.

use super::*;
use crate::engine::Step;
use crate::market::fetch::{Progress, older_pages};

pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App, info: &Info) {
    let block = Block::bordered().title(" Scan ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = usize::from(inner.width);
    let mut lines: Vec<Styled> = Vec::new();
    for (name, text, style) in entries(app, info) {
        let rows = wrap(&format!("{name:<14}{text}"), width, 14);
        lines.extend(rows.into_iter().map(|row| (row, style)));
    }
    lines.push((String::new(), Style::new()));
    // The newest log lines that fit, such as a wait that ESI asked for.
    let room = usize::from(inner.height).saturating_sub(lines.len());
    let log: Vec<String> = app
        .log
        .iter()
        .flat_map(|line| wrap(line, width, 2))
        .collect();
    let skipped = log.len().saturating_sub(room);
    lines.extend(
        log.into_iter()
            .skip(skipped)
            .map(|row| (row, Style::new().dark_gray())),
    );
    paragraph(frame, inner, lines);
}

fn entries(app: &App, info: &Info) -> Vec<(&'static str, String, Style)> {
    let plain = Style::new();
    let red = Style::new().red();
    let scan = &app.scan;
    let number = |value: u64| format_number(value as f64, 0);
    let (read, books) = scan.counting;
    let mut entries = vec![
        ("", scan.title.clone(), plain.bold()),
        ("First pages", format!("{read} of {books}"), plain),
    ];
    let (done, total) = scan.pages;
    match &scan.plan {
        Some(
            plan @ Progress::Planned {
                pages,
                tokens,
                budget: left,
            },
        ) => {
            let text = format!(
                "{} more pages, at most {} tokens",
                number(*pages),
                number(*tokens)
            );
            entries.push(("Plan", text, plain));
            entries.push(("Budget", budget(info), plain));
            entries.push(match plan.exceeds_budget() {
                _ if left.is_none() => (
                    "Pacing",
                    "Not known, since ESI has not said what is left".to_string(),
                    plain,
                ),
                true => (
                    "Pacing",
                    "More than is left, so the scan waits for budget partway".to_string(),
                    red,
                ),
                false => ("Pacing", "Not needed for this plan".to_string(), plain),
            });
            let share = done.checked_mul(100).and_then(|it| it.checked_div(total));
            let text = match share {
                Some(share) => format!("{} of {}, {share}%", number(done), number(total)),
                None => "none to come".to_string(),
            };
            entries.push(("Pages", text, plain));
        }
        _ => {
            entries.push((
                "Plan",
                "known when every first page is in".to_string(),
                plain,
            ));
            entries.push(("Budget", budget(info), plain));
        }
    }
    let stats = info.stats;
    let text = format!(
        "{} in flight, {} waiting, {} retries, {} errors",
        stats.in_flight,
        stats.waiting,
        number(stats.retries),
        number(stats.errors)
    );
    entries.push(("Requests", text, plain));
    // Only what the order requests say: the average prices have an error limit of their own.
    entries.push(match info.orders_error_limit {
        ErrorLimit::Left { errors, resets_in } => (
            "Error limit",
            format!("{errors} errors left, the window resets in {resets_in} s"),
            if errors < 20 { red } else { plain },
        ),
        ErrorLimit::NotSent => (
            "Error limit",
            "ESI sends none with the order requests".to_string(),
            plain,
        ),
        ErrorLimit::Unanswered => (
            "Error limit",
            "Not known until an order request is answered".to_string(),
            plain,
        ),
    });
    if let Some((done, total)) = scan.contracts {
        let text = format!(
            "{} of {} item lists asked for",
            number(done as u64),
            number(total as u64)
        );
        entries.push(("Contracts", text, plain));
    }
    if let Some(assets) = &scan.assets {
        // What was read of the characters' assets, and a line each for what failed (ADR 0037).
        entries.push(("Assets", assets.summary(), plain));
        let warnings = assets.warnings().into_iter();
        entries.extend(warnings.map(|warning| ("", warning, red)));
    }
    for again in &scan.again {
        if let Progress::Again {
            region,
            side,
            pages,
        } = again
        {
            let text = format!(
                "{} {}: {}",
                info.statics.region_name(*region).unwrap_or("?"),
                side.as_str(),
                older_pages(*pages)
            );
            entries.push(("Refetch", text, Style::new().yellow()));
        }
    }
    let step = match scan.step {
        Some(Step::Contracts { .. }) => "Asking for the items of contracts",
        Some(Step::Averages) => "Reading the average prices",
        Some(Step::Grouping) => "Sorting the orders and searching",
        _ => "",
    };
    if !step.is_empty() {
        entries.push(("Now", step.to_string(), plain));
    }
    entries
}

fn budget(info: &Info) -> String {
    match &info.orders_budget {
        Some(budget) => {
            let low = u64::from(budget.remaining) * 10 < u64::from(budget.limit);
            format!(
                "{} of {} tokens left per {} ({}){}",
                format_number(f64::from(budget.remaining), 0),
                format_number(f64::from(budget.limit), 0),
                budget.window,
                budget.group,
                if low { ", requests are spaced out" } else { "" }
            )
        }
        None => "ESI has not said yet".to_string(),
    }
}
