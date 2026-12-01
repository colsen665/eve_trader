//! Stations with a sales tax of their own (ADR 0022). It applies to what is delivered there, whatever
//! station the buy order was placed at, which is not verified in game.

use crate::static_data::StaticData;

/// A station whose sales tax is a share of the usual one, for a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationTax {
    pub station: i64,
    /// What the usual tax is multiplied by.
    pub share: f64,
    /// The first moment it no longer applies, in unix seconds.
    pub end: i64,
}

/// The stations that are known.
///
/// Amarr VIII (Oris) - Emperor Family Academy, at 50% until 2027-05-10 at 00:00 in EVE time, which is
/// UTC. The rate is from CCP's article of 2026-10-28 and the end is inferred from the release date.
/// Neither is verified in game.
pub const STATIONS: [StationTax; 1] = [StationTax {
    station: 60_008_494,
    share: 0.5,
    end: 1_809_907_200,
}];

/// The sales tax of a station where it is not the usual one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnTax {
    pub rate: f64,
    pub usual: f64,
    /// As in [`StationTax`].
    pub end: i64,
}

impl OwnTax {
    /// What is said of it beside a profit.
    pub fn text(&self) -> String {
        let end = chrono::DateTime::from_timestamp(self.end, 0).map_or_else(String::new, |end| {
            end.format(" before %Y-%m-%d").to_string()
        });
        format!(
            "sales tax {} instead of {}{end}, unverified",
            percent(self.rate),
            percent(self.usual)
        )
    }
}

/// A share in percent, with as many of four decimals as it needs.
fn percent(share: f64) -> String {
    let text = format!("{:.4}", share * 100.0);
    format!("{}%", text.trim_end_matches('0').trim_end_matches('.'))
}

/// The sales tax at every place, at one time.
#[derive(Debug, Clone, PartialEq)]
pub struct Taxes {
    usual: f64,
    /// The stations with a tax of their own, with the system each is in.
    own: Vec<(i64, i32, OwnTax)>,
}

impl Taxes {
    /// A station that the static data does not place in a system has the usual tax. What is
    /// possible in a system would otherwise not be known.
    pub fn new(table: &[StationTax], statics: &StaticData, usual: f64, now: i64) -> Self {
        let applies = table.iter().filter(|entry| now < entry.end);
        let own = applies.filter_map(|entry| {
            let tax = OwnTax {
                rate: usual * entry.share,
                usual,
                end: entry.end,
            };
            Some((entry.station, statics.station_system(entry.station)?, tax))
        });
        Self {
            usual,
            own: own.collect(),
        }
    }

    /// The tax of a place, where it is not the usual one.
    pub fn own(&self, place: i64) -> Option<OwnTax> {
        let found = self.own.iter().find(|(station, _, _)| *station == place);
        found.map(|(_, _, tax)| *tax)
    }

    pub fn at(&self, place: i64) -> f64 {
        self.own(place).map_or(self.usual, |tax| tax.rate)
    }

    /// The lowest tax of any place in a system. A bound on what can be earned there has to use it.
    pub fn lowest_in(&self, system: i32) -> f64 {
        let here = self.own.iter().filter(|(_, of, _)| *of == system);
        here.map(|(_, _, tax)| tax.rate).fold(self.usual, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deals::sales_tax;
    use crate::graph::tests::world;
    use chrono::{TimeZone, Utc};

    const ACADEMY: i64 = 60_008_494;

    fn at(table: &[StationTax], now: i64) -> Taxes {
        // System 8494 has station 60,008,494, and system 1 has 60,000,001.
        let statics = world(&[(1, 0.9, 1), (8494, 0.9, 1)], &[]);
        Taxes::new(table, &statics, sales_tax(5), now)
    }

    #[test]
    fn the_academy_takes_half_of_the_usual_tax_at_every_level() {
        let statics = world(&[(8494, 0.9, 1)], &[]);
        for level in 0..=5 {
            let usual = sales_tax(level);
            let taxes = Taxes::new(&STATIONS, &statics, usual, 0);
            assert_eq!(taxes.at(ACADEMY), usual * 0.5);
            assert_eq!(taxes.at(60_003_760), usual);
        }
    }

    #[test]
    fn it_ends_when_the_tenth_of_may_begins_in_eve_time() {
        let time = |day, hour, minute, second| {
            let time = Utc.with_ymd_and_hms(2027, 5, day, hour, minute, second);
            at(&STATIONS, time.unwrap().timestamp()).own(ACADEMY)
        };
        assert!(time(9, 0, 0, 0).is_some());
        assert!(time(9, 23, 59, 59).is_some());
        assert_eq!(time(10, 0, 0, 0), None);
        assert_eq!(time(10, 12, 0, 0), None);
        assert_eq!(time(11, 0, 0, 0), None);
    }

    #[test]
    fn a_bound_uses_the_lowest_tax_of_the_system() {
        let table = |share| {
            [StationTax {
                station: ACADEMY,
                share,
                end: 100,
            }]
        };
        let usual = sales_tax(5);
        assert_eq!(at(&table(0.5), 0).lowest_in(8494), usual * 0.5);
        assert_eq!(at(&table(0.5), 0).lowest_in(1), usual);
        assert_eq!(at(&table(0.5), 100).lowest_in(8494), usual);
        assert_eq!(
            at(&table(2.0), 0).lowest_in(8494),
            usual,
            "other places there have the usual one"
        );
    }

    #[test]
    fn a_station_of_no_known_system_has_the_usual_tax() {
        let statics = world(&[(1, 0.9, 1)], &[]);
        let taxes = Taxes::new(&STATIONS, &statics, 0.05, 0);
        assert_eq!((taxes.own(ACADEMY), taxes.at(ACADEMY)), (None, 0.05));
    }

    #[test]
    fn what_is_said_has_both_rates_and_the_end() {
        let text = |level| {
            let usual = sales_tax(level);
            let statics = world(&[(8494, 0.9, 1)], &[]);
            let taxes = Taxes::new(&STATIONS, &statics, usual, 0);
            taxes.own(ACADEMY).unwrap().text()
        };
        let end = "before 2027-05-10, unverified";
        assert_eq!(
            text(5),
            format!("sales tax 1.6875% instead of 3.375% {end}")
        );
        assert_eq!(
            text(1),
            format!("sales tax 3.3375% instead of 6.675% {end}")
        );
        assert_eq!(text(0), format!("sales tax 3.75% instead of 7.5% {end}"));
        assert_eq!((percent(0.1), percent(0.0)), ("10%".into(), "0%".into()));
    }
}
