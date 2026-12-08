//! How long orders last and where they are, counted over the raw books before anything is left out.
//! `--scan-stats` prints it, to check how NPC orders can be told apart (ADR 0029).

use crate::esi::markets::{LONGEST_PLAYER_ORDER, MarketOrder, OrderRange, Side};
use crate::format::{format_number, printable};
use crate::market::snapshot::RegionBook;
use crate::static_data::StaticData;
use std::collections::BTreeMap;

/// How many orders are kept as examples of each group.
const SAMPLES: usize = 5;

/// Orders lasting one duration longer than a player's can.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Long {
    pub count: usize,
    /// The orders with the lowest IDs, lowest first.
    pub samples: Vec<MarketOrder>,
}

/// The counts of one side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SideDurations {
    /// All orders.
    pub total: usize,
    /// Of all orders, those in structures. The rest are in NPC stations.
    pub in_structures: usize,
    /// Orders longer than a player's can last, by duration in days.
    pub long_lived: BTreeMap<u16, Long>,
    /// Of the long-lived, those in structures.
    pub long_lived_in_structures: usize,
    /// Of the long-lived, those with `volume_remain` below `volume_total`.
    pub long_lived_partly_filled: usize,
    /// Of the long-lived in NPC stations, those whose station's owner does not list their type on
    /// their side (ADR 0029). The program takes them to be players' orders.
    pub long_lived_outside_trades: usize,
    /// Orders in NPC stations lasting exactly as long as a player's can, the lowest IDs, to look
    /// up who issued them.
    pub at_player_length_in_stations: Vec<MarketOrder>,
}

/// Keeps the [`SAMPLES`] orders with the lowest IDs, lowest first.
fn keep_lowest(samples: &mut Vec<MarketOrder>, order: &MarketOrder) {
    let at = samples.partition_point(|kept| kept.order_id < order.order_id);
    if at < SAMPLES {
        samples.insert(at, *order);
        samples.truncate(SAMPLES);
    }
}

impl SideDurations {
    fn add(&mut self, order: &MarketOrder, side: Side, statics: &StaticData) {
        self.total += 1;
        let structure = order.in_structure();
        if structure {
            self.in_structures += 1;
        }
        if !order.is_long_lived() {
            if order.duration == LONGEST_PLAYER_ORDER && !structure {
                keep_lowest(&mut self.at_player_length_in_stations, order);
            }
            return;
        }
        let long = self.long_lived.entry(order.duration).or_default();
        long.count += 1;
        keep_lowest(&mut long.samples, order);
        if structure {
            self.long_lived_in_structures += 1;
        }
        if order.partly_filled {
            self.long_lived_partly_filled += 1;
        }
        if !structure && !order.is_npc_on(statics, side) {
            self.long_lived_outside_trades += 1;
        }
    }

    /// The lines `--scan-stats` prints for one side. `type_name` and `place` say what a type and
    /// the location of an order are called; both are cleaned of control characters here.
    pub fn lines(
        &self,
        title: &str,
        type_name: &dyn Fn(i32) -> String,
        place: &dyn Fn(&MarketOrder) -> String,
    ) -> Vec<String> {
        let count = |number: usize| format_number(number as f64, 0);
        let long: usize = self.long_lived.values().map(|long| long.count).sum();
        let sample = |order: &MarketOrder| {
            let filled = if order.partly_filled {
                ", partly filled"
            } else {
                ""
            };
            let range = if order.is_buy_order {
                format!(", range {}", range_text(order.range))
            } else {
                String::new()
            };
            format!(
                "    order {}: {} ({}), {}, price {}, {} left{filled}{range}, issued {}",
                order.order_id,
                printable(&type_name(order.type_id)),
                order.type_id,
                printable(&place(order)),
                format_number(order.price, 2),
                count(order.volume_remain.max(0) as usize),
                issued_text(order.issued)
            )
        };
        let mut lines = vec![format!(
            "{title} orders: {} in total, {} in NPC stations, {} in structures",
            count(self.total),
            count(self.total - self.in_structures),
            count(self.in_structures)
        )];
        lines.push(format!(
            "  {LONGEST_PLAYER_ORDER} days or fewer: {}",
            count(self.total - long)
        ));
        if !self.at_player_length_in_stations.is_empty() {
            lines.push(format!(
                "    in NPC stations, exactly {LONGEST_PLAYER_ORDER} days, lowest order IDs:"
            ));
            lines.extend(self.at_player_length_in_stations.iter().map(sample));
        }
        for (duration, long) in &self.long_lived {
            lines.push(format!("  {duration} days: {}", count(long.count)));
            lines.extend(long.samples.iter().map(sample));
        }
        lines.push(format!(
            "  over {LONGEST_PLAYER_ORDER} days: {} in NPC stations, {} in structures, {} partly \
             filled",
            count(long - self.long_lived_in_structures),
            count(self.long_lived_in_structures),
            count(self.long_lived_partly_filled)
        ));
        lines.push(format!(
            "  over {LONGEST_PLAYER_ORDER} days in NPC stations, outside their owner's trades: {} \
             (taken to be players' orders)",
            count(self.long_lived_outside_trades)
        ));
        lines
    }
}

fn range_text(range: OrderRange) -> String {
    match range {
        OrderRange::Station => "station".to_string(),
        OrderRange::SolarSystem => "system".to_string(),
        OrderRange::Jumps(jumps) => format!("{jumps} jumps"),
        OrderRange::Region => "region".to_string(),
    }
}

fn issued_text(unix_seconds: i64) -> String {
    chrono::DateTime::from_timestamp(unix_seconds, 0).map_or_else(
        || "?".to_string(),
        |time| time.format("%Y-%m-%d").to_string(),
    )
}

/// The counts of both sides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Durations {
    pub sells: SideDurations,
    pub buys: SideDurations,
}

impl Durations {
    /// Counts every order of the books, by the side the order says it is on. Nothing is filtered.
    /// `statics` tells which long-lived orders are outside their owner's trades.
    pub fn count(books: &[RegionBook], statics: &StaticData) -> Self {
        let mut counted = Self::default();
        for order in books.iter().flat_map(|book| &book.orders) {
            if order.is_buy_order {
                counted.buys.add(order, Side::Buy, statics);
            } else {
                counted.sells.add(order, Side::Sell, statics);
            }
        }
        counted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::markets::{FIRST_STRUCTURE_ID, OrderRange, Side};
    use crate::graph::tests::traded_world;
    use crate::market::reach::tests::order;

    fn make(id: i64, buy: bool, duration: u16, location: i64, partly: bool) -> MarketOrder {
        MarketOrder {
            order_id: id,
            is_buy_order: buy,
            duration,
            location_id: location,
            partly_filled: partly,
            ..order(1, OrderRange::Region)
        }
    }

    fn book(orders: Vec<MarketOrder>) -> RegionBook {
        RegionBook {
            region: 1,
            side: Side::Buy,
            orders,
            as_of: Some(5),
            pages: 1,
            failed: Vec::new(),
            mixed: false,
        }
    }

    /// Counted in a world where the owner of every station supplies and demands type 1.
    fn count(books: &[RegionBook]) -> Durations {
        Durations::count(books, &traded_world(&[(1, 0.9, 1)], &[], &[1], &[1]))
    }

    const STATION: i64 = 60_000_001;
    const STRUCTURE: i64 = FIRST_STRUCTURE_ID + 5;

    fn ids(orders: &[MarketOrder]) -> Vec<i64> {
        orders.iter().map(|order| order.order_id).collect()
    }

    #[test]
    fn durations_up_to_90_are_summed_and_the_rest_listed() {
        let counted = count(&[book(vec![
            make(1, true, 1, STATION, false),
            make(2, true, 90, STATION, false),
            make(3, true, 365, STATION, false),
            make(4, true, 365, STATION, false),
            make(5, true, 91, STATION, false),
        ])]);
        let buys = &counted.buys;
        assert_eq!(buys.total, 5);
        assert_eq!(buys.long_lived.len(), 2);
        assert_eq!(buys.long_lived[&91].count, 1);
        assert_eq!(buys.long_lived[&365].count, 2);
        assert_eq!(counted.sells, SideDurations::default());
    }

    #[test]
    fn sides_are_counted_apart_across_books() {
        let counted = count(&[
            book(vec![make(1, true, 365, STATION, false)]),
            book(vec![
                make(2, false, 365, STATION, false),
                make(3, false, 30, STATION, false),
            ]),
        ]);
        assert_eq!((counted.buys.total, counted.sells.total), (1, 2));
        assert_eq!(counted.sells.long_lived[&365].count, 1);
    }

    #[test]
    fn locations_are_counted_for_all_orders_and_for_the_long_lived() {
        let counted = count(&[book(vec![
            make(1, true, 30, STATION, false),
            make(2, true, 30, STRUCTURE, false),
            make(3, true, 30, STRUCTURE, false),
            make(4, true, 365, STATION, false),
            make(5, true, 365, STRUCTURE, false),
        ])]);
        assert_eq!((counted.buys.total, counted.buys.in_structures), (5, 3));
        assert_eq!(counted.buys.long_lived_in_structures, 1);
    }

    #[test]
    fn only_partly_filled_long_lived_orders_are_counted_as_such() {
        let counted = count(&[book(vec![
            make(1, true, 365, STATION, true),
            make(2, true, 365, STATION, false),
            make(3, true, 30, STATION, true),
            make(4, false, 365, STATION, true),
        ])]);
        assert_eq!(counted.buys.long_lived_partly_filled, 1);
        assert_eq!(counted.sells.long_lived_partly_filled, 1);
    }

    #[test]
    fn samples_are_the_five_lowest_ids_of_a_long_duration() {
        let mut orders: Vec<MarketOrder> = [90, 70, 10, 60, 30, 20, 50, 40]
            .into_iter()
            .map(|id| make(id, true, 365, STATION, false))
            .collect();
        orders.push(make(5, true, 91, STATION, false));
        let counted = count(&[book(orders)]);
        assert_eq!(
            ids(&counted.buys.long_lived[&365].samples),
            [10, 20, 30, 40, 50]
        );
        assert_eq!(counted.buys.long_lived[&365].count, 8);
        assert_eq!(ids(&counted.buys.long_lived[&91].samples), [5]);
    }

    #[test]
    fn orders_of_exactly_90_days_are_sampled_in_stations_only() {
        let mut orders: Vec<MarketOrder> = (10..18)
            .rev()
            .map(|id| make(id, false, 90, STATION, false))
            .collect();
        orders.push(make(1, false, 90, STRUCTURE, false));
        orders.push(make(2, false, 89, STATION, false));
        orders.push(make(3, true, 90, STATION, false));
        let counted = count(&[book(orders)]);
        assert_eq!(
            ids(&counted.sells.at_player_length_in_stations),
            [10, 11, 12, 13, 14]
        );
        assert_eq!(ids(&counted.buys.at_player_length_in_stations), [3]);
        assert!(counted.sells.long_lived.is_empty());
    }

    #[test]
    fn long_lived_orders_outside_their_owners_trades_are_counted_per_side() {
        // The owner supplies type 1 and demands type 2.
        let statics = traded_world(&[(1, 0.9, 1)], &[], &[1], &[2]);
        let of_type = |id, buy, duration, location, type_id| MarketOrder {
            type_id,
            ..make(id, buy, duration, location, false)
        };
        let counted = Durations::count(
            &[book(vec![
                of_type(1, false, 365, STATION, 1),
                of_type(2, false, 365, STATION, 2),
                of_type(3, false, 365, STATION, 3),
                of_type(4, true, 365, STATION, 1),
                of_type(5, true, 365, STATION, 2),
                of_type(9, true, 365, STATION, 2),
                of_type(6, true, 91, STATION, 3),
                of_type(7, true, 365, STRUCTURE, 3),
                of_type(8, true, 90, STATION, 3),
            ])],
            &statics,
        );
        assert_eq!(counted.sells.long_lived_outside_trades, 2, "demand, none");
        // Orders 4 and 6. Read as sell orders, 5 and 9 would be outside instead, and 4 inside.
        assert_eq!(counted.buys.long_lived_outside_trades, 2, "supply, none");
        let lines = counted
            .buys
            .lines("buy", &|_| "T".to_string(), &|_| "P".to_string());
        assert!(
            lines.contains(
                &"  over 90 days in NPC stations, outside their owner's trades: 2 (taken to be \
                  players' orders)"
                    .to_string()
            ),
            "{lines:?}"
        );
    }

    #[test]
    fn the_lines_show_what_finds_an_order_in_game() {
        let mut long = make(7, true, 365, STRUCTURE, true);
        long.price = 1234.5;
        long.volume_remain = 4;
        long.issued = 1_700_000_000;
        long.range = OrderRange::Jumps(5);
        let mut at_90 = make(6, true, 90, STATION, false);
        at_90.price = 10.0;
        at_90.volume_remain = 1500;
        at_90.range = OrderRange::Region;
        let counted = count(&[book(vec![make(8, true, 30, STATION, false), at_90, long])]);
        let lines = counted
            .buys
            .lines("buy", &|id| format!("Type {id}"), &|order| {
                format!("at {}", order.location_id)
            });
        assert_eq!(
            lines,
            [
                "buy orders: 3 in total, 2 in NPC stations, 1 in structures",
                "  90 days or fewer: 2",
                "    in NPC stations, exactly 90 days, lowest order IDs:",
                "    order 6: Type 1 (1), at 60000001, price 10.00, 1,500 left, range region, \
                 issued 1970-01-01",
                "  365 days: 1",
                "    order 7: Type 1 (1), at 1000000000005, price 1,234.50, 4 left, partly \
                 filled, range 5 jumps, issued 2023-11-14",
                "  over 90 days: 0 in NPC stations, 1 in structures, 1 partly filled",
                "  over 90 days in NPC stations, outside their owner's trades: 0 (taken to be \
                 players' orders)",
            ]
        );
    }

    #[test]
    fn names_with_control_characters_are_cleaned_in_the_lines() {
        let counted = count(&[book(vec![make(6, true, 90, STATION, false)])]);
        let lines = counted
            .buys
            .lines("buy", &|_| "T\u{1b}[2J".to_string(), &|_| {
                "P\u{9b}1m".to_string()
            });
        let text = lines.join("\n");
        assert!(
            text.contains("T\u{fffd}[2J (1), P\u{fffd}1m, price"),
            "{text}"
        );
        assert!(
            !text.contains('\u{1b}') && !text.contains('\u{9b}'),
            "{text}"
        );
    }

    #[test]
    fn a_sell_order_line_has_no_range() {
        let counted = count(&[book(vec![make(7, false, 365, STATION, false)])]);
        let lines = counted
            .sells
            .lines("sell", &|_| "T".to_string(), &|_| "P".to_string());
        assert!(!lines.iter().any(|line| line.contains("range")));
    }
}
