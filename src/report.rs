//! The text report of the best deals.

use crate::deals::flags::LEGEND;
use crate::deals::search::Found;
use crate::deals::{Deal, Line};
use crate::format::{age, format_number, printable, short};
use crate::graph::Graph;
use crate::market::snapshot::RegionBook;
use crate::names::StationNames;
use crate::options::Options;
use crate::static_data::StaticData;
use std::fmt::Write;

/// How many items of a cargo are listed. The rest are counted.
const ITEMS: usize = 10;

/// What the report is written from.
pub struct Report<'a> {
    pub found: &'a Found,
    pub options: &'a Options,
    pub books: &'a [RegionBook],
    pub statics: &'a StaticData,
    pub graph: &'a Graph,
    pub names: &'a StationNames,
    pub now: i64,
}

impl Report<'_> {
    pub fn text(&self) -> String {
        let mut text = self.bids_note();
        for (index, deal) in self.found.deals.iter().enumerate() {
            self.deal(&mut text, index + 1, deal);
        }
        if self.found.deals.is_empty() {
            text.push_str("No deal meets the limits and minimums.\n");
        }
        if self.found.deals.iter().any(|deal| deal.flags.any()) {
            let _ = writeln!(text, "{LEGEND}");
        }
        for warning in warnings(self.books, self.statics) {
            let _ = writeln!(text, "warning: {warning}");
        }
        text
    }

    /// What was left out of the prices, when something was.
    fn bids_note(&self) -> String {
        let bids = &self.options.params.bids;
        let mut parts = Vec::new();
        if bids.skip > 0 {
            parts.push(format!("without each item's {} best", bids.skip));
        }
        if bids.min_bids > 0 {
            parts.push(format!("at least {} near the best", bids.min_bids));
        }
        if bids.min_volume > 0 {
            let units = format_number(bids.min_volume as f64, 0);
            parts.push(format!("at least {units} units near the best"));
        }
        if let Some(most) = bids.max_spread {
            parts.push(format!("a spread of at most {most}%"));
        }
        if let Some(least) = bids.min_imbalance {
            parts.push(format!("an imbalance of at least {least}%"));
        }
        if parts.is_empty() {
            return String::new();
        }
        format!(
            "Bids counted on: {}. Better bids there are a bonus.\n\n",
            parts.join(", ")
        )
    }

    fn deal(&self, text: &mut String, rank: usize, deal: &Deal) {
        let place = |spot: crate::deals::Spot| {
            printable(&self.names.label(spot.location, spot.system, self.statics))
        };
        let _ = writeln!(
            text,
            "{rank}. {}\n   to {}",
            place(deal.from),
            place(deal.to)
        );
        let security = self
            .lowest_security(deal)
            .map_or_else(String::new, |tenths| {
                format!(", lowest security {:.1}", f64::from(tenths) / 10.0)
            });
        let flags = match deal.flags.letters() {
            letters if letters.is_empty() => String::new(),
            letters => format!(", flags {letters}"),
        };
        let data = deal.as_of.map_or_else(String::new, |at| {
            format!(", data {} old", age(self.now - at))
        });
        let _ = writeln!(text, "   {} jumps{security}{data}{flags}", deal.jumps);
        let _ = writeln!(
            text,
            "   profit {} ({} per jump), cost {}, ROI {:.1}%, sells for {}",
            short(deal.profit),
            short(deal.per_jump()),
            short(deal.total_cost()),
            deal.roi() * 100.0,
            short(deal.sale),
        );
        if let Some([goods, fixed, jumps]) = deal.cost_parts() {
            let _ = writeln!(
                text,
                "   goods {}, fixed extra {}, per-jump extra {}",
                short(goods),
                short(fixed),
                short(jumps),
            );
        }
        if let Some(tax) = &deal.own_tax {
            let _ = writeln!(text, "   {}", tax.text());
        }
        let _ = writeln!(
            text,
            "   {} of {} m3",
            format_number(deal.volume, 1),
            format_number(self.options.params.limits.cargo, 0)
        );
        let shown = deal.lines.iter().take(ITEMS);
        let width = shown
            .map(|line| self.name(line).chars().count())
            .max()
            .unwrap_or(0)
            .max(4);
        let _ = writeln!(
            text,
            "   {:>11}  {:<width$} {:>14} {:>14} {:>8} {:>9}  flags",
            "units", "item", "buy up to", "sell down to", "profit", "m3"
        );
        for line in deal.lines.iter().take(ITEMS) {
            self.line(text, line, width);
        }
        let rest = &deal.lines[deal.lines.len().min(ITEMS)..];
        if !rest.is_empty() {
            let profit: f64 = rest.iter().map(|line| line.profit).sum();
            let _ = writeln!(
                text,
                "   and {} more items with a profit of {}",
                rest.len(),
                short(profit)
            );
        }
        for other in deal.others.iter().take(3) {
            let _ = writeln!(
                text,
                "   or to {} in {} jumps, profit {}",
                place(other.to),
                other.jumps,
                short(other.profit)
            );
            if let Some(tax) = &other.own_tax {
                let _ = writeln!(text, "      with {}", tax.text());
            }
        }
        text.push('\n');
    }

    /// Never cut: two thousand names are the same as another in their first 40 letters.
    fn name(&self, line: &Line) -> String {
        self.statics
            .item(line.type_id)
            .map_or_else(|| "?".to_string(), |item| printable(&item.name))
    }

    fn line(&self, text: &mut String, line: &Line, width: usize) {
        let name = self.name(line);
        let _ = writeln!(
            text,
            "   {:>11}  {name:<width$} {:>14} {:>14} {:>8} {:>9}  {}",
            format_number(line.units as f64, 0),
            format_number(line.highest_ask, 2),
            format_number(line.lowest_bid, 2),
            short(line.profit),
            format_number(line.volume, 1),
            line.flags.letters()
        );
    }

    /// Of the route with the fewest jumps, its ends included.
    fn lowest_security(&self, deal: &Deal) -> Option<i32> {
        let from = self.graph.number(deal.from.system)?;
        let to = self.graph.number(deal.to.system)?;
        let route = self
            .graph
            .route(from, to, self.options.query.route_security)?;
        self.graph.lowest_security(&route)
    }
}

/// What is wrong with the books.
pub fn warnings(books: &[RegionBook], statics: &StaticData) -> Vec<String> {
    let mut warnings = Vec::new();
    for book in books {
        let region = printable(statics.region_name(book.region).unwrap_or("?"));
        let side = book.side.as_str();
        if let Some((_, error)) = book.failed.first() {
            warnings.push(format!(
                "{region} {side} orders are incomplete: {} pages failed, the first with {}",
                book.failed.len(),
                printable(error)
            ));
        }
        if book.mixed {
            warnings.push(format!(
                "{region} {side} orders are from different snapshots"
            ));
        }
    }
    warnings
}
