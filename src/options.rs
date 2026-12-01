//! What to search for, read from the command line.

use crate::cli::Args;
use crate::deals::steady::BidFilter;
use crate::deals::{Limits, Params, SortKey, sales_tax};
use crate::format::parse_amount;
use crate::market::query::{Place, Query, parse_floor, parse_security};
use crate::static_data::StaticData;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub query: Query,
    pub params: Params,
}

/// Without a minimum, a sort by return or per m³ is led by hauls of a few ISK (ADR 0011).
pub const DEFAULT_MIN_PROFIT: f64 = 1e6;

const DEFAULT_DEPTH: usize = 10;

impl Options {
    /// Reads every option, or says everything that is wrong. A hold's size is needed only where
    /// deals are searched for.
    pub fn read(args: &Args, statics: &StaticData, needs_cargo: bool) -> Result<Self, Vec<String>> {
        let mut query = Query::default();
        let mut params = Params {
            limits: Limits {
                cargo: f64::INFINITY,
                budget: f64::INFINITY,
                collateral: f64::INFINITY,
            },
            tax: sales_tax(0),
            min_profit: DEFAULT_MIN_PROFIT,
            min_roi: 0.0,
            sort: SortKey::default(),
            depth: DEFAULT_DEPTH,
            hide_flagged: args.has("--hide-flagged"),
            bids: BidFilter::default(),
        };
        let mut errors = Vec::new();
        let mut read = |name: &str, set: &mut dyn FnMut(&str) -> Result<(), String>| {
            if let Some(Err(error)) = args.value(name).map(set) {
                errors.push(format!("{name}: {error}"));
            }
        };
        read("--from", &mut |text| {
            Place::parse(text, statics).map(|place| query.from = place)
        });
        read("--to", &mut |text| {
            Place::parse(text, statics).map(|place| query.to = place)
        });
        read("--from-security", &mut |text| {
            parse_security(text).map(|filter| query.from_security = filter)
        });
        read("--to-security", &mut |text| {
            parse_security(text).map(|filter| query.to_security = filter)
        });
        read("--route-security", &mut |text| {
            parse_floor(text).map(|filter| query.route_security = filter)
        });
        read("--cargo", &mut |text| {
            parse_amount(text).map(|m3| params.limits.cargo = m3)
        });
        read("--budget", &mut |text| {
            parse_amount(text).map(|isk| params.limits.budget = isk)
        });
        read("--collateral", &mut |text| {
            parse_amount(text).map(|isk| params.limits.collateral = isk)
        });
        read("--min-profit", &mut |text| match text.trim() {
            "0" => {
                params.min_profit = 0.0;
                Ok(())
            }
            text => parse_amount(text).map(|isk| params.min_profit = isk),
        });
        read("--min-roi", &mut |text| {
            parse_amount(text.trim_end_matches('%')).map(|percent| params.min_roi = percent / 100.0)
        });
        read("--sort", &mut |text| {
            SortKey::parse(text).map(|key| params.sort = key)
        });
        read(
            "--accounting",
            &mut |text| match text.trim().parse::<u8>() {
                Ok(level) if level <= 5 => {
                    params.tax = sales_tax(level);
                    Ok(())
                }
                _ => Err(format!("'{text}' is not a level from 0 to 5")),
            },
        );
        read("--min-volume", &mut |text| {
            parse_amount(text).map(|units| params.bids.min_volume = units.ceil() as u64)
        });
        read("--max-spread", &mut |text| {
            percent(text, 0.0, f64::MAX).map(|most| params.bids.max_spread = Some(most))
        });
        read("--min-imbalance", &mut |text| {
            percent(text, -100.0, 100.0).map(|least| params.bids.min_imbalance = Some(least))
        });
        for (name, least) in [
            ("--max-jumps", 0),
            ("--depth", 1),
            ("--skip-bids", 0),
            ("--min-bids", 0),
        ] {
            match args.whole(name, least) {
                Ok(None) => {}
                Ok(Some(number)) if name == "--depth" => params.depth = number.min(1000) as usize,
                Ok(Some(number)) if name == "--skip-bids" => params.bids.skip = number as usize,
                Ok(Some(number)) if name == "--min-bids" => params.bids.min_bids = number as usize,
                Ok(Some(number)) => query.max_jumps = Some(number.min(10_000) as u16),
                Err(error) => errors.push(error),
            }
        }
        query.structures = args.has("--structures");
        if needs_cargo && args.value("--cargo").is_none() {
            errors.push("--cargo is needed, such as --cargo 60k".to_string());
        }
        if errors.is_empty() {
            Ok(Self { query, params })
        } else {
            Err(errors)
        }
    }
}

/// Reads a percentage from `least` to `most`, with or without its sign.
fn percent(text: &str, least: f64, most: f64) -> Result<f64, String> {
    let number = text.trim().trim_end_matches('%').trim().parse::<f64>();
    match number {
        Ok(number) if (least..=most).contains(&number) => Ok(number),
        _ if most == f64::MAX => Err(format!("'{text}' is not a percentage of at least {least}")),
        _ => Err(format!(
            "'{text}' is not a percentage from {least} to {most}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::world;

    fn read(args: &[&str]) -> Result<Options, Vec<String>> {
        let args = Args::parse(args.iter().map(|arg| arg.to_string())).unwrap();
        Options::read(&args, &world(&[(1, 0.9, 1)], &[]), true)
    }

    #[test]
    fn every_option_is_read() {
        let options = read(&[
            "--from",
            "S1",
            "--to",
            "R1",
            "--from-security",
            "0.6..",
            "--to-security",
            "any",
            "--route-security",
            "0.4",
            "--max-jumps",
            "12",
            "--structures",
            "--cargo",
            "60k",
            "--budget",
            "2B",
            "--collateral",
            "3B",
            "--min-profit",
            "10M",
            "--min-roi",
            "5%",
            "--accounting",
            "5",
            "--hide-flagged",
            "--sort",
            "roi",
            "--depth",
            "3",
        ])
        .unwrap();
        let (query, params) = (options.query, options.params);
        assert_eq!((query.from, query.to), (Place::System(1), Place::Region(1)));
        assert_eq!(query.from_security, parse_security("0.6..").unwrap());
        assert_eq!(query.to_security, parse_security("any").unwrap());
        assert_eq!(query.route_security, parse_floor("0.4").unwrap());
        assert_eq!((query.max_jumps, query.structures), (Some(12), true));
        let limits = Limits {
            cargo: 6e4,
            budget: 2e9,
            collateral: 3e9,
        };
        assert_eq!(params.limits, limits);
        assert_eq!((params.min_profit, params.min_roi), (1e7, 0.05));
        assert_eq!(params.tax, sales_tax(5));
        assert_eq!(
            (params.sort, params.depth, params.hide_flagged),
            (SortKey::Roi, 3, true)
        );
    }

    #[test]
    fn the_bid_filters_are_read() {
        let options = read(&[
            "--cargo",
            "1",
            "--skip-bids",
            "1",
            "--min-bids",
            "3",
            "--min-volume",
            "1.5k",
            "--max-spread",
            "20%",
            "--min-imbalance",
            "-50",
        ]);
        let expected = BidFilter {
            skip: 1,
            min_bids: 3,
            min_volume: 1500,
            max_spread: Some(20.0),
            min_imbalance: Some(-50.0),
        };
        assert_eq!(options.unwrap().params.bids, expected);
        assert!(!read(&["--cargo", "1"]).unwrap().params.bids.is_active());
        for bad in [
            ["--skip-bids", "-1"],
            ["--min-bids", "x"],
            ["--min-volume", "0"],
            ["--max-spread", "-1"],
            ["--max-spread", "inf"],
            ["--min-imbalance", "101"],
            ["--min-imbalance", "nan"],
        ] {
            assert!(read(&["--cargo", "1", bad[0], bad[1]]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_defaults_are_those_decided() {
        let options = read(&["--cargo", "1"]).unwrap();
        assert_eq!(options.query, Query::default());
        assert_eq!(options.params.tax, 0.075);
        assert_eq!(options.params.sort, SortKey::ProfitPerJump);
        assert_eq!(options.params.min_profit, 1e6);
        let none = read(&["--cargo", "1", "--min-profit", "0"]).unwrap();
        assert_eq!(none.params.min_profit, 0.0);
        assert_eq!(options.params.limits.budget, f64::INFINITY);
    }

    #[test]
    fn every_mistake_is_reported_at_once() {
        let errors = read(&[
            "--from",
            "x",
            "--accounting",
            "6",
            "--sort",
            "y",
            "--depth",
            "0",
        ]);
        assert_eq!(errors.unwrap_err().len(), 5, "and the missing cargo");
    }
}
