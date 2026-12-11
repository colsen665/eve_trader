//! The text report of the best deals.

use crate::deals::flags::LEGEND;
use crate::deals::search::Found;
use crate::deals::{Assets, Deal, Line, Lot, LotItem};
use crate::format::{age, format_number, plural, printable, short};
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
        text.push_str(&self.least_return_note());
        for (index, deal) in self.found.deals.iter().enumerate() {
            self.deal(&mut text, index + 1, deal);
        }
        if self.found.deals.is_empty() {
            text.push_str("No deal meets the limits and minimums.\n");
        }
        if self
            .found
            .deals
            .iter()
            .any(|deal| !deal.letters().is_empty())
        {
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

    /// The least return of each unit carried, when one is set (ADR 0035).
    fn least_return_note(&self) -> String {
        let least = self.options.params.min_item_roi;
        if least <= 0.0 {
            return String::new();
        }
        format!(
            "Each unit carried returns at least {}% after tax, and each contract as a \
             whole.\n\n",
            share_percent(least)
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
        let flags = match deal.letters() {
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
        if let Some(raised) = raised_text(deal, self.options.params.min_item_roi) {
            let _ = writeln!(text, "   {raised}");
        }
        let _ = writeln!(
            text,
            "   {} of {} m3",
            format_number(deal.volume, 1),
            format_number(self.options.params.limits.cargo, 0)
        );
        let shown = deal.lines.iter().take(ITEMS);
        let width = shown
            .map(|line| self.item_name(line.type_id).chars().count())
            .max()
            .unwrap_or(0)
            .max(4);
        // A deal of contracts alone, as with the market off (ADR 0037), has no market goods to head.
        if !deal.lines.is_empty() {
            let _ = writeln!(
                text,
                "   {:>11}  {:<width$} {:>14} {:>14} {:>8} {:>9}  flags",
                "units", "item", "buy up to", "sell down to", "profit", "m3"
            );
        }
        for line in deal.lines.iter().take(ITEMS) {
            self.line(text, line, width);
        }
        let rest = &deal.lines[deal.lines.len().min(ITEMS)..];
        if !rest.is_empty() {
            let profit: f64 = rest.iter().map(|line| line.profit).sum();
            let _ = writeln!(
                text,
                "   and {} with a profit of {}",
                plural(rest.len(), "more item"),
                short(profit)
            );
        }
        if let Some(assets) = &deal.assets {
            self.assets(text, assets);
        }
        // A deal filled again under a least return has its contracts held to it too.
        let least = self.options.params.min_item_roi > 0.0 || deal.min_item_roi > 0.0;
        for lot in &deal.lots {
            self.lot(text, lot, least);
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

    /// A contract bought whole: what it is, its two volumes, and its items in order of sale value
    /// per m3, the first [`ITEMS`] of them. `least` is whether a least return of each unit was
    /// asked for, which its volume that pays then covers besides the minimum profit.
    fn lot(&self, text: &mut String, lot: &Lot, least: bool) {
        let _ = writeln!(text, "   {}", lot_head(lot, self.now));
        let minimums = if least { "minimums" } else { "minimum profit" };
        let _ = writeln!(
            text,
            "   {} m3 pay its price and the {minimums}, {} m3 in all; carries {} m3 that sell \
             for {}, profit {}",
            format_number(lot.viable, 1),
            format_number(lot.total_volume, 1),
            format_number(lot.volume, 1),
            short(lot.sale),
            short(lot.profit)
        );
        let shown: Vec<_> = lot.items.iter().take(ITEMS).collect();
        let names: Vec<String> = shown
            .iter()
            .map(|item| lot_item_entry(&self.item_name(item.type_id), item))
            .collect();
        let width = names.iter().map(|name| name.chars().count()).max();
        let width = width.unwrap_or(0).max(4);
        let _ = writeln!(
            text,
            "   {:>11}  {:<width$} {:>11} {:>8} {:>9}  use",
            "units", "item", "carried", "sells for", "m3"
        );
        for (item, name) in shown.into_iter().zip(&names) {
            let _ = writeln!(
                text,
                "   {:>11}  {:<width$} {:>11} {:>8} {:>9}  {}",
                format_number(item.units as f64, 0),
                name,
                format_number(item.carried as f64, 0),
                short(item.sale),
                item.carried_volume()
                    .map_or("?".to_string(), |it| format_number(it, 1)),
                item.usage_text()
            );
        }
        let rest = lot.items.len().saturating_sub(ITEMS);
        if rest > 0 {
            let _ = writeln!(text, "   and {rest} more items, in the same order");
        }
    }

    /// A character's assets carried (ADR 0037): whose they are, what they count as costing, and
    /// each type with the units carried, followed by `of` and the units held at the source where
    /// those are more, the cost of a unit there, the price to sell down to, the profit and the
    /// volume, the first [`ITEMS`] of them.
    fn assets(&self, text: &mut String, assets: &Assets) {
        let _ = writeln!(
            text,
            "   Assets of {}, from their hangar at the source: cost {} at the best bid there after \
             tax, not paid",
            printable(&assets.name),
            short(assets.cost())
        );
        let shown = assets.lines.iter().take(ITEMS);
        let width = shown
            .clone()
            .map(|line| self.item_name(line.type_id).chars().count())
            .max()
            .unwrap_or(0)
            .max(4);
        let units: Vec<String> = shown
            .clone()
            .map(|line| asset_units(line.units, line.held))
            .collect();
        let wide = units.iter().map(|units| units.chars().count()).max();
        let wide = wide.unwrap_or(0).max(11);
        let _ = writeln!(
            text,
            "   {:>wide$}  {:<width$} {:>14} {:>14} {:>8} {:>9}  flags",
            "units", "item", "cost at source", "sell down to", "profit", "m3"
        );
        for (line, units) in shown.zip(&units) {
            let _ = writeln!(
                text,
                "   {units:>wide$}  {:<width$} {:>14} {:>14} {:>8} {:>9}  {}",
                self.item_name(line.type_id),
                format_number(line.value, 2),
                format_number(line.lowest_bid, 2),
                short(line.profit),
                format_number(line.volume, 1),
                line.flags.letters()
            );
        }
        let rest = &assets.lines[assets.lines.len().min(ITEMS)..];
        if !rest.is_empty() {
            let profit: f64 = rest.iter().map(|line| line.profit).sum();
            let _ = writeln!(
                text,
                "   and {} with a profit of {}",
                plural(rest.len(), "more asset"),
                short(profit)
            );
        }
    }

    /// Never cut: two thousand names are the same as another in their first 40 letters.
    fn item_name(&self, type_id: i32) -> String {
        self.statics
            .item(type_id)
            .map_or_else(|| "?".to_string(), |item| printable(&item.name))
    }

    fn line(&self, text: &mut String, line: &Line, width: usize) {
        let name = self.item_name(line.type_id);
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

/// The units of an asset line: those carried, and where the character holds more of the type at
/// the source, `of` and the units held. So the held units show only where they differ.
pub(crate) fn asset_units(units: u64, held: u64) -> String {
    let carried = format_number(units as f64, 0);
    match held == units {
        true => carried,
        false => format!("{carried} of {}", format_number(held as f64, 0)),
    }
}

/// A share as a percentage, rounded so that 0.3% read as a share is not shown as
/// 0.30000000000000004%.
pub(crate) fn share_percent(share: f64) -> String {
    format!("{}", (share * 100.0 * 1e9).round() / 1e9)
}

/// What the details and the report say of a deal filled again under a higher least return of
/// each unit than `least`, the option's, to meet the minimum return (ADR 0035), when it was.
pub(crate) fn raised_text(deal: &Deal, least: f64) -> Option<String> {
    (deal.min_item_roi > least).then(|| {
        format!(
            "min item ROI raised to {}% to meet min ROI",
            share_percent(deal.min_item_roi)
        )
    })
}

/// An item's name, with what makes it another entry of the same type.
pub(crate) fn lot_item_label(name: &str, blueprint_copy: bool) -> String {
    match blueprint_copy {
        true => format!("{name} (blueprint copy)"),
        false => name.to_string(),
    }
}

/// An item of a contract as the details and the report list it: its name and what makes it another
/// entry of the same type, and the mark of an assembled ship, which has to be repackaged at the
/// source (ADR 0030).
pub(crate) fn lot_item_entry(name: &str, item: &LotItem) -> String {
    let label = lot_item_label(name, item.blueprint_copy);
    match item.assembled_text() {
        Some(mark) => format!("{label} ({mark})"),
        None => label,
    }
}

/// What a contract is: its number, price, title, issuer, and expiry. ESI gives no name for the
/// issuer without another request, so the ID stands in for it.
pub(crate) fn lot_head(lot: &Lot, now: i64) -> String {
    let price = short(lot.price);
    let mut parts = vec![format!("Contract {} for {price}", lot.contract_id)];
    if let Some(title) = lot
        .title
        .as_deref()
        .map(str::trim)
        .filter(|it| !it.is_empty())
    {
        parts.push(format!("\"{}\"", printable(title)));
    }
    if let Some(issuer) = lot.issuer_id {
        parts.push(format!("issuer {issuer}"));
    }
    parts.push(match lot.expires - now {
        left if left > 0 => format!("expires in {}", age(left)),
        _ => "expired".to_string(),
    });
    parts.join(", ")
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
