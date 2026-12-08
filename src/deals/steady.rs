//! Which buy orders a cargo may count on (ADR 0020). A single high bid can be withdrawn or filled
//! before the cargo arrives, so bids without enough behind them are left out of the prices. What is
//! bought is not filtered: a single cheap sell order is an opportunity.

use crate::esi::markets::MarketOrder;

/// How near the best bid an order has to be to stand behind it, and the best ask likewise.
const NEAR: f64 = 0.1;

/// The lowest price, as a share of the best bid, that still stands behind it. Bids below the
/// profitable ones count towards the figures down to here.
pub const LOWEST_NEAR: f64 = 1.0 - NEAR;

/// What is asked of an item's bids. The default asks nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BidFilter {
    /// How many of the best bids are left out whatever is behind them.
    pub skip: usize,
    /// The least orders within 10% of the best bid, itself included.
    pub min_bids: usize,
    /// The least units on them.
    pub min_volume: u64,
    /// The widest gap between the best bid and the best ask, in percent of the bid.
    pub max_spread: Option<f64>,
    /// The least of: the units bid near the best bid less those offered near the best ask, in
    /// percent of both, from -100 to 100.
    pub min_imbalance: Option<f64>,
}

impl BidFilter {
    pub fn is_active(&self) -> bool {
        *self != Self::default()
    }

    /// Whether the destination's sell orders are needed, which a one-way scan does not fetch.
    pub fn needs_asks(&self) -> bool {
        self.max_spread.is_some() || self.min_imbalance.is_some()
    }

    /// Whether `bids`, of which `best` is the highest price that has to be stood behind, meet the
    /// thresholds. A figure that cannot be worked out fails its threshold.
    fn passes(&self, best: f64, bids: &[&MarketOrder], asks: Option<Asks>) -> bool {
        let near = bids
            .iter()
            .filter(|order| order.price >= best * LOWEST_NEAR);
        let (count, volume) = near.fold((0, 0), |(count, volume), order| {
            (count + 1, volume + i64::from(order.volume_remain))
        });
        let spread = asks.map(|asks| (asks.best - best) / best * 100.0);
        let imbalance = asks
            .map(|asks| (volume - asks.near) as f64 / (volume + asks.near).max(1) as f64 * 100.0);
        count >= self.min_bids
            && volume >= i64::try_from(self.min_volume).unwrap_or(i64::MAX)
            && self
                .max_spread
                .is_none_or(|most| spread.is_some_and(|spread| spread <= most))
            && self
                .min_imbalance
                .is_none_or(|least| imbalance.is_some_and(|it| it >= least))
    }
}

/// The sell orders a cargo's buyers could turn to instead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asks {
    /// The lowest price.
    pub best: f64,
    /// The units within 10% of it.
    pub near: i64,
}

impl Asks {
    /// `None` when nothing is for sale.
    pub fn of<'a>(orders: impl Iterator<Item = &'a MarketOrder> + Clone) -> Option<Self> {
        let best = orders
            .clone()
            .map(|order| order.price)
            .min_by(f64::total_cmp)?;
        let near = orders.filter(|order| order.price <= best * (1.0 + NEAR));
        Some(Self {
            best,
            near: near.map(|order| i64::from(order.volume_remain)).sum(),
        })
    }
}

/// The bids a cargo may count on, highest first, of those that can be filled where it is
/// delivered. Only bids above `floor`, the lowest price that is not profitable, are returned, but
/// those below it count towards the figures.
///
/// The best bid is left out until what is behind the next one meets the thresholds, so an item with
/// steady buyers is kept when someone overbids. An NPC order, which is among `bids` only with
/// `--include-npc-orders` (ADR 0029), is never left out. It counts towards the figures of the
/// others.
pub fn steady<'a>(
    bids: &[&'a MarketOrder],
    asks: Option<Asks>,
    filter: &BidFilter,
    floor: f64,
) -> Vec<&'a MarketOrder> {
    let mut kept = bids.to_vec();
    let mut skip = filter.skip;
    kept.retain(|order| {
        let skipped = skip > 0 && !order.npc;
        skip -= usize::from(skipped);
        !skipped
    });
    while let Some(index) = kept.iter().position(|order| !order.npc) {
        let best = kept[index].price;
        if best <= floor || filter.passes(best, &kept, asks) {
            break;
        }
        kept.remove(index);
    }
    kept.retain(|order| order.price > floor);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::markets::OrderRange;
    use crate::market::reach::tests::order;

    fn book(bids: &[(f64, i32)]) -> Vec<MarketOrder> {
        bids.iter()
            .map(|&(price, volume_remain)| MarketOrder {
                price,
                volume_remain,
                ..order(1, OrderRange::Region)
            })
            .collect()
    }

    fn prices(book: &[MarketOrder], asks: Option<Asks>, filter: BidFilter, floor: f64) -> Vec<f64> {
        let bids: Vec<&MarketOrder> = book.iter().collect();
        steady(&bids, asks, &filter, floor)
            .iter()
            .map(|order| order.price)
            .collect()
    }

    fn npc(mut book: Vec<MarketOrder>, index: usize) -> Vec<MarketOrder> {
        book[index].npc = true;
        book
    }

    const NONE: BidFilter = BidFilter {
        skip: 0,
        min_bids: 0,
        min_volume: 0,
        max_spread: None,
        min_imbalance: None,
    };

    #[test]
    fn without_a_filter_every_profitable_bid_counts() {
        let book = book(&[(500.0, 1), (300.0, 1), (200.0, 1), (100.0, 1)]);
        assert_eq!(prices(&book, None, NONE, 200.0), [500.0, 300.0]);
    }

    #[test]
    fn the_best_bids_are_skipped() {
        let book = book(&[(500.0, 1), (400.0, 1), (300.0, 1)]);
        let skip = |skip| prices(&book, None, BidFilter { skip, ..NONE }, 0.0);
        assert_eq!(skip(1), [400.0, 300.0]);
        assert_eq!(skip(2), [300.0]);
        assert_eq!(skip(9), [0.0; 0]);
    }

    #[test]
    fn an_outlier_is_left_out_and_the_item_kept() {
        let book = book(&[(500.0, 1), (310.0, 1), (300.0, 1), (290.0, 1)]);
        let least = |min_bids| prices(&book, None, BidFilter { min_bids, ..NONE }, 200.0);
        assert_eq!(least(1), [500.0, 310.0, 300.0, 290.0]);
        assert_eq!(least(3), [310.0, 300.0, 290.0]);
        assert_eq!(least(4), [0.0; 0]);
    }

    #[test]
    fn the_band_is_ten_percent_and_includes_its_end() {
        let filter = BidFilter {
            min_bids: 2,
            ..NONE
        };
        assert_eq!(
            prices(&book(&[(100.0, 1), (90.0, 1)]), None, filter, 0.0).len(),
            2
        );
        assert_eq!(
            prices(&book(&[(100.0, 1), (89.9, 1)]), None, filter, 0.0).len(),
            0
        );
    }

    #[test]
    fn bids_below_the_profitable_ones_stand_behind_them() {
        let filter = BidFilter {
            min_bids: 2,
            ..NONE
        };
        assert_eq!(
            prices(&book(&[(100.0, 1), (95.0, 1)]), None, filter, 97.0),
            [100.0]
        );
    }

    #[test]
    fn the_units_near_the_best_bid_have_to_be_enough() {
        let book = book(&[(100.0, 5), (95.0, 20), (50.0, 900)]);
        let least = |min_volume| prices(&book, None, BidFilter { min_volume, ..NONE }, 60.0);
        assert_eq!(least(25), [100.0, 95.0]);
        assert_eq!(least(26), [0.0; 0]);
    }

    #[test]
    fn the_spread_is_in_percent_of_the_bid() {
        let book = book(&[(200.0, 1)]);
        let asks = Some(Asks {
            best: 250.0,
            near: 1,
        });
        let most = |percent| BidFilter {
            max_spread: Some(percent),
            ..NONE
        };
        assert_eq!(prices(&book, asks, most(25.0), 0.0).len(), 1);
        assert_eq!(prices(&book, asks, most(24.9), 0.0).len(), 0);
        assert_eq!(
            prices(&book, None, most(1e9), 0.0).len(),
            0,
            "nothing for sale fails it"
        );
    }

    #[test]
    fn the_imbalance_is_bid_less_offered_in_percent_of_both() {
        let book = book(&[(100.0, 25)]);
        let asks = Some(Asks {
            best: 120.0,
            near: 75,
        });
        let least = |percent| BidFilter {
            min_imbalance: Some(percent),
            ..NONE
        };
        assert_eq!(prices(&book, asks, least(-50.0), 0.0).len(), 1);
        assert_eq!(prices(&book, asks, least(-49.9), 0.0).len(), 0);
        assert_eq!(prices(&book, None, least(-100.0), 0.0).len(), 0);
    }

    #[test]
    fn an_npc_order_is_never_left_out() {
        let book = npc(book(&[(500.0, 1), (400.0, 1), (300.0, 1)]), 1);
        let skip = BidFilter { skip: 2, ..NONE };
        assert_eq!(prices(&book, None, skip, 0.0), [400.0]);
        let alone = BidFilter {
            min_bids: 5,
            min_volume: 99,
            max_spread: Some(1.0),
            ..NONE
        };
        assert_eq!(prices(&book, None, alone, 0.0), [400.0]);
    }

    #[test]
    fn an_npc_order_stands_behind_the_others() {
        let book = npc(book(&[(100.0, 1), (95.0, 1)]), 1);
        assert_eq!(
            prices(
                &book,
                None,
                BidFilter {
                    min_bids: 2,
                    ..NONE
                },
                0.0
            ),
            [100.0, 95.0]
        );
    }

    #[test]
    fn asks_are_the_best_and_what_is_near_it() {
        let orders = book(&[(110.0, 3), (100.0, 2), (111.0, 9)]);
        assert_eq!(
            Asks::of(orders.iter()),
            Some(Asks {
                best: 100.0,
                near: 5
            })
        );
        assert_eq!(Asks::of([].iter()), None);
    }

    #[test]
    fn only_spread_and_imbalance_need_asks() {
        assert!(
            !BidFilter {
                skip: 1,
                min_bids: 2,
                min_volume: 3,
                ..NONE
            }
            .needs_asks()
        );
        assert!(
            BidFilter {
                max_spread: Some(1.0),
                ..NONE
            }
            .needs_asks()
        );
        assert!(
            BidFilter {
                min_imbalance: Some(1.0),
                ..NONE
            }
            .needs_asks()
        );
        assert!(!NONE.is_active());
    }
}
