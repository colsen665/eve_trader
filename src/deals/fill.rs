//! Filling a hold (ADR 0013): which items, and how many of each, to carry between two places.
//!
//! The fill is greedy. It is not guaranteed to be the best mix, and is never worse than the best
//! single item.

use super::{Limits, returns};

/// A sell order at the source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ask {
    pub price: f64,
    pub units: u64,
    /// Whether its price is paid in ISK, against the budget. A character's assets are not: their
    /// price is what they would sell for where they are, which counts in the cost and the return
    /// and spends nothing (ADR 0037).
    pub paid: bool,
}

impl Ask {
    /// An ask paid for in ISK, as a sell order is.
    pub fn paid(price: f64, units: u64) -> Self {
        Self {
            price,
            units,
            paid: true,
        }
    }

    /// What a unit takes of the budget.
    fn spends(&self) -> f64 {
        match self.paid {
            true => self.price,
            false => 0.0,
        }
    }
}

/// A buy order that can be filled at the destination.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bid {
    pub order_id: i64,
    pub price: f64,
    pub units: u64,
    /// The fewest units it takes in one sale.
    pub min_units: u64,
}

impl Bid {
    /// An order with less left than its minimum takes what is left.
    fn least(&self) -> u64 {
        self.min_units.min(self.units)
    }
}

/// An item that could be carried.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub type_id: i32,
    /// Of one unit, in m³.
    pub volume: f64,
    /// Cheapest first.
    pub asks: Vec<Ask>,
    /// Highest first.
    pub bids: Vec<Bid>,
}

/// What is sold into one buy order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sold {
    pub order_id: i64,
    pub units: u64,
    pub price: f64,
}

/// How much of a candidate is carried.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Share {
    pub units: u64,
    pub cost: f64,
    /// Before tax.
    pub sale: f64,
    pub highest_ask: f64,
    pub lowest_bid: f64,
    pub bids: Vec<Sold>,
    /// What is sold of each ask into each bid, in the order of the walk, so that units of one ask,
    /// such as a contract's, can be told from the others (ADR 0030).
    pub parts: Vec<Part>,
}

/// Units of one ask, by its index among the candidate's, sold into one bid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub ask: usize,
    pub sold: Sold,
}

/// What is carried of each candidate, in their order, and the profit after tax.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub shares: Vec<Share>,
    pub profit: f64,
}

/// Units of one item that share an ask and a bid, so each earns the same.
#[derive(Debug, Clone, Copy)]
struct Segment {
    ask: f64,
    /// What a unit takes of the budget: the ask, or nothing for an ask that is not paid.
    spend: f64,
    ask_index: usize,
    bid: f64,
    bid_index: usize,
    units: u64,
}

/// What is left of the limits.
#[derive(Clone, Copy)]
struct Room {
    cargo: f64,
    budget: f64,
    collateral: f64,
}

impl Room {
    fn new(limits: &Limits) -> Self {
        Self {
            cargo: limits.cargo,
            budget: limits.budget,
            collateral: limits.collateral,
        }
    }

    /// How many whole units fit. The tolerance keeps 0.3 / 0.1 from being 2.
    fn fits(&self, volume: f64, segment: &Segment) -> u64 {
        let most = |room: f64, each: f64| {
            if each <= 0.0 || room == f64::INFINITY {
                u64::MAX
            } else {
                (room.max(0.0) / each * (1.0 + 1e-12) + 1e-9) as u64
            }
        };
        segment
            .units
            .min(most(self.cargo, volume))
            .min(most(self.budget, segment.spend))
            .min(most(self.collateral, segment.bid))
    }

    fn take(&mut self, units: u64, volume: f64, segment: &Segment) {
        self.cargo -= units as f64 * volume;
        self.budget -= units as f64 * segment.spend;
        self.collateral -= units as f64 * segment.bid;
    }
}

/// The profitable pairs of asks and bids, best first. `usable` says which bids take part. A unit
/// that returns less than `least` on its ask is left out (ADR 0035): the asks come cheapest first
/// and the bids highest first, so each unit returns no more than the one before it, and the walk
/// ends at the first that falls short.
fn segments(candidate: &Candidate, usable: &[bool], keep: f64, least: f64) -> Vec<Segment> {
    let mut found = Vec::new();
    let mut bids = (0..candidate.bids.len()).filter(|&index| usable[index]);
    let mut asks = candidate.asks.iter().enumerate();
    let (mut bid, mut ask) = (bids.next(), asks.next());
    let mut bid_left = bid.map_or(0, |index| candidate.bids[index].units);
    let mut ask_left = ask.map_or(0, |(_, ask)| ask.units);
    while let (Some(index), Some((ask_index, offer))) = (bid, ask) {
        let price = candidate.bids[index].price;
        if price * keep <= offer.price || !returns(price * keep, offer.price, least) {
            break;
        }
        let units = bid_left.min(ask_left);
        if units > 0 {
            found.push(Segment {
                ask: offer.price,
                spend: offer.spends(),
                ask_index,
                bid: price,
                bid_index: index,
                units,
            });
        }
        bid_left -= units;
        ask_left -= units;
        if bid_left == 0 {
            bid = bids.next();
            bid_left = bid.map_or(0, |index| candidate.bids[index].units);
        }
        if ask_left == 0 {
            ask = asks.next();
            ask_left = ask.map_or(0, |(_, ask)| ask.units);
        }
    }
    found
}

/// How much of each limit a unit's profit is set against: m³, cost, and sale value.
type Weights = [f64; 3];

/// The units taken of each segment of each item.
type Taken = Vec<Vec<u64>>;

/// The segment after `index` that an item goes on with: the next, where `index` fitted whole, and
/// else the next whose ask spends no budget, as a character's asset does (ADR 0037), since the
/// budget may be what stopped it. The ones after a segment that did not fit whole earn less, and
/// need the same room but the budget.
fn next_segment(segments: &[Segment], index: usize, whole: bool) -> Option<usize> {
    let later = index + 1..segments.len();
    match whole {
        true => later.into_iter().next(),
        false => later.into_iter().find(|&at| segments[at].spend == 0.0),
    }
}

/// Takes from the items in order of profit per weighted share of the limits, each item's segments
/// in their order. `only` restricts it to one item.
fn greedy(
    candidates: &[Candidate],
    segments: &[Vec<Segment>],
    limits: &Limits,
    keep: f64,
    weights: Weights,
    only: Option<usize>,
) -> Taken {
    let score = |item: usize, segment: &Segment| {
        let part = |each: f64, limit: f64| if limit.is_finite() { each / limit } else { 0.0 };
        let used = weights[0] * part(candidates[item].volume, limits.cargo)
            + weights[1] * part(segment.spend, limits.budget)
            + weights[2] * part(segment.bid, limits.collateral);
        (segment.bid * keep - segment.ask) / used
    };
    // The next segment of each item, best score last. A later segment enters when its turn comes.
    let mut open: std::collections::BinaryHeap<Open> = (0..candidates.len())
        .filter(|item| only.is_none_or(|only| only == *item))
        .filter_map(|item| {
            let first = segments[item].first()?;
            Some(Open {
                score: score(item, first),
                item,
                index: 0,
            })
        })
        .collect();
    let mut room = Room::new(limits);
    let mut taken: Taken = segments.iter().map(|it| vec![0; it.len()]).collect();
    while let Some(Open { item, index, .. }) = open.pop() {
        let segment = &segments[item][index];
        let volume = candidates[item].volume;
        let count = room.fits(volume, segment);
        room.take(count, volume, segment);
        taken[item][index] += count;
        let whole = count == segment.units;
        if (whole || segment.spend > 0.0)
            && let Some(next) = next_segment(&segments[item], index, whole)
        {
            open.push(Open {
                score: score(item, &segments[item][next]),
                item,
                index: next,
            });
        }
    }
    taken
}

struct Open {
    score: f64,
    item: usize,
    index: usize,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.score
            .total_cmp(&other.score)
            .then(other.item.cmp(&self.item))
    }
}

/// The profit of carrying the units `taken` of each segment of one item.
fn profit_of(segments: &[Segment], taken: &[u64], keep: f64) -> f64 {
    let pairs = segments.iter().zip(taken);
    pairs
        .map(|(segment, &count)| count as f64 * (segment.bid * keep - segment.ask))
        .sum()
}

/// Every way to set profit against the limits that exist.
fn weightings(limits: &Limits) -> Vec<Weights> {
    let budget = limits.budget.is_finite();
    let collateral = limits.collateral.is_finite();
    let mut all = Vec::new();
    for bits in 1..8u8 {
        let on = |bit: u8| f64::from(bits >> bit & 1);
        if (on(1) > 0.0 && !budget) || (on(2) > 0.0 && !collateral) {
            continue;
        }
        all.push([on(0), on(1), on(2)]);
    }
    all
}

/// Fills the hold with the candidates, of whose units only those that return at least `least` on
/// their ask, as a share, are given to it (ADR 0035). `None` when nothing is profitable or fits.
pub fn fill(candidates: &[Candidate], limits: &Limits, tax: f64, least: f64) -> Option<Fill> {
    let keep = 1.0 - tax;
    let mut usable: Vec<Vec<bool>> = candidates
        .iter()
        .map(|c| vec![true; c.bids.len()])
        .collect();
    loop {
        let segments: Vec<Vec<Segment>> = candidates
            .iter()
            .zip(&usable)
            .map(|(candidate, usable)| segments(candidate, usable, keep, least))
            .collect();
        let taken = best_units(candidates, &segments, limits, keep)?;
        // A bid is refused a sale below its minimum. It is left out and everything is tried again,
        // since what it freed may go to other items.
        let mut dropped = false;
        for item in 0..candidates.len() {
            for (index, count) in per_bid(&segments[item], &taken[item]) {
                if count < candidates[item].bids[index].least() {
                    usable[item][index] = false;
                    dropped = true;
                }
            }
        }
        if !dropped {
            let shares: Vec<Share> = (0..candidates.len())
                .map(|item| share(&candidates[item], &segments[item], &taken[item]))
                .collect();
            let profit = shares
                .iter()
                .map(|share| share.sale * keep - share.cost)
                .sum();
            return Some(Fill { shares, profit });
        }
    }
}

/// The most profitable of the greedy fills under every weighting and of each single item alone.
fn best_units(
    candidates: &[Candidate],
    segments: &[Vec<Segment>],
    limits: &Limits,
    keep: f64,
) -> Option<Taken> {
    let mut best: Option<(f64, Taken)> = None;
    let mut offer = |taken: Taken| {
        let profit: f64 = taken
            .iter()
            .zip(segments)
            .map(|(taken, segments)| profit_of(segments, taken, keep))
            .sum();
        if profit > 0.0 && best.as_ref().is_none_or(|(other, _)| profit > *other) {
            best = Some((profit, taken));
        }
    };
    for weights in weightings(limits) {
        offer(greedy(candidates, segments, limits, keep, weights, None));
    }
    // A single item can beat the mix when its units are large. Only the best one is tried, with
    // its profit alone as the measure.
    let alone = (0..candidates.len())
        .filter(|item| !segments[*item].is_empty())
        .map(|item| {
            let mut room = Room::new(limits);
            let mut taken = vec![0; segments[item].len()];
            let mut at = Some(0);
            while let Some(index) = at {
                let segment = &segments[item][index];
                let count = room.fits(candidates[item].volume, segment);
                room.take(count, candidates[item].volume, segment);
                taken[index] = count;
                let whole = count == segment.units;
                at = (whole || segment.spend > 0.0)
                    .then(|| next_segment(&segments[item], index, whole))
                    .flatten();
            }
            (profit_of(&segments[item], &taken, keep), item, taken)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    if let Some((_, item, taken)) = alone {
        let mut only: Taken = segments.iter().map(|it| vec![0; it.len()]).collect();
        only[item] = taken;
        offer(only);
    }
    best.map(|(_, units)| units)
}

/// The units that go to each bid, by its index.
fn per_bid(segments: &[Segment], taken: &[u64]) -> Vec<(usize, u64)> {
    let mut found: Vec<(usize, u64)> = Vec::new();
    for (segment, &count) in segments.iter().zip(taken) {
        if count == 0 {
            continue;
        }
        match found.last_mut() {
            Some((index, total)) if *index == segment.bid_index => *total += count,
            _ => found.push((segment.bid_index, count)),
        }
    }
    found
}

fn share(candidate: &Candidate, segments: &[Segment], taken: &[u64]) -> Share {
    let mut share = Share {
        units: taken.iter().sum(),
        ..Share::default()
    };
    for (segment, &count) in segments.iter().zip(taken) {
        if count == 0 {
            continue;
        }
        share.cost += count as f64 * segment.ask;
        share.sale += count as f64 * segment.bid;
        share.highest_ask = segment.ask;
        share.lowest_bid = segment.bid;
        let bid = &candidate.bids[segment.bid_index];
        share.parts.push(Part {
            ask: segment.ask_index,
            sold: Sold {
                order_id: bid.order_id,
                units: count,
                price: bid.price,
            },
        });
    }
    share.bids = per_bid(segments, taken)
        .into_iter()
        .map(|(index, count)| Sold {
            order_id: candidate.bids[index].order_id,
            units: count,
            price: candidate.bids[index].price,
        })
        .collect();
    share
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    pub(crate) const OPEN: Limits = Limits {
        cargo: 1e12,
        budget: f64::INFINITY,
        collateral: f64::INFINITY,
    };

    fn item(volume: f64, asks: &[(f64, u64)], bids: &[(f64, u64, u64)]) -> Candidate {
        Candidate {
            type_id: 1,
            volume,
            asks: asks
                .iter()
                .map(|&(price, units)| Ask::paid(price, units))
                .collect(),
            bids: bids
                .iter()
                .enumerate()
                .map(|(index, &(price, units, min_units))| Bid {
                    order_id: index as i64,
                    price,
                    units,
                    min_units,
                })
                .collect(),
        }
    }

    fn sold(share: &Share) -> Vec<(i64, u64)> {
        share
            .bids
            .iter()
            .map(|sold| (sold.order_id, sold.units))
            .collect()
    }

    fn cargo(cargo: f64) -> Limits {
        Limits { cargo, ..OPEN }
    }

    #[test]
    fn both_books_are_walked_until_the_margin_is_gone() {
        let one = item(
            1.0,
            &[(10.0, 5), (12.0, 5), (19.0, 9)],
            &[(20.0, 7, 1), (18.0, 9, 1)],
        );
        let fill = fill(&[one], &OPEN, 0.0, 0.0).unwrap();
        // 5 at 10 to 20, 2 at 12 to 20, 3 at 12 to 18. 19 to 18 loses.
        assert_eq!(fill.shares[0].units, 10);
        assert_eq!(fill.profit, 50.0 + 16.0 + 18.0);
        assert_eq!(sold(&fill.shares[0]), [(0, 7), (1, 3)]);
        assert_eq!(
            (fill.shares[0].highest_ask, fill.shares[0].lowest_bid),
            (12.0, 18.0)
        );
    }

    #[test]
    fn the_parts_say_which_ask_sold_into_which_bid() {
        // An ask at no cost, as a contract's units are, before a sell order (ADR 0030).
        let one = item(1.0, &[(0.0, 3), (10.0, 5)], &[(20.0, 4, 1), (12.0, 9, 1)]);
        let fill = fill(&[one], &OPEN, 0.0, 0.0).unwrap();
        let parts: Vec<(usize, i64, u64)> = fill.shares[0]
            .parts
            .iter()
            .map(|part| (part.ask, part.sold.order_id, part.sold.units))
            .collect();
        assert_eq!(parts, [(0, 0, 3), (1, 0, 1), (1, 1, 4)]);
        assert_eq!(sold(&fill.shares[0]), [(0, 4), (1, 4)]);
        assert_eq!(fill.profit, 60.0 + 10.0 + 8.0);
    }

    #[test]
    fn tax_is_taken_from_the_sale() {
        let one = item(1.0, &[(90.0, 1)], &[(100.0, 1, 1)]);
        assert_eq!(
            fill(std::slice::from_ref(&one), &OPEN, 0.05, 0.0)
                .unwrap()
                .profit,
            5.0
        );
        assert_eq!(
            fill(&[one], &OPEN, 0.1, 0.0),
            None,
            "no profit is not a deal"
        );
    }

    #[test]
    fn the_hold_goes_to_what_earns_most_per_m3() {
        let dense = item(1.0, &[(10.0, 6)], &[(20.0, 6, 1)]);
        let bulky = item(5.0, &[(10.0, 9)], &[(40.0, 9, 1)]);
        let fill = fill(&[bulky, dense], &cargo(16.0), 0.0, 0.0).unwrap();
        assert_eq!((fill.shares[0].units, fill.shares[1].units), (2, 6));
    }

    #[test]
    fn a_large_single_item_beats_a_mix_that_leaves_no_room_for_it() {
        // By m³ the small one is better, and taking it leaves too little room for the large one.
        let small = item(1.0, &[(1.0, 1)], &[(12.0, 1, 1)]);
        let large = item(10.0, &[(1.0, 1)], &[(101.0, 1, 1)]);
        let fill = fill(&[small, large], &cargo(10.0), 0.0, 0.0).unwrap();
        assert_eq!(fill.profit, 100.0);
    }

    #[test]
    fn the_budget_and_the_collateral_limit_the_units() {
        let one = item(1.0, &[(10.0, 100)], &[(30.0, 100, 1)]);
        let of = |limits| {
            fill(std::slice::from_ref(&one), &limits, 0.0, 0.0)
                .unwrap()
                .shares[0]
                .units
        };
        assert_eq!(
            of(Limits {
                budget: 95.0,
                ..OPEN
            }),
            9
        );
        assert_eq!(
            of(Limits {
                collateral: 95.0,
                ..OPEN
            }),
            3
        );
        assert_eq!(of(cargo(7.5)), 7);
    }

    #[test]
    fn an_ask_that_is_not_paid_spends_nothing_of_the_budget_and_counts_in_the_profit_and_collateral()
     {
        // A character's 5 units at 12 before 100 sell orders at 10 (ADR 0037).
        let mut one = item(1.0, &[(12.0, 5), (10.0, 100)], &[(30.0, 100, 1)]);
        one.asks[0].paid = false;
        let of = |limits| {
            let fill = fill(std::slice::from_ref(&one), &limits, 0.0, 0.0).unwrap();
            (fill.shares[0].units, fill.profit)
        };
        // A budget of 95 buys 9 of the sell orders; the 5 not paid come as well, and earn 18 each.
        let budget = Limits {
            budget: 95.0,
            ..OPEN
        };
        assert_eq!(of(budget), (14, 5.0 * 18.0 + 9.0 * 20.0));
        // A budget of nothing still carries them.
        let none = Limits {
            budget: 0.0,
            ..OPEN
        };
        assert_eq!(of(none), (5, 90.0));
        // The collateral counts them as any other unit.
        let collateral = Limits {
            collateral: 95.0,
            ..OPEN
        };
        assert_eq!(of(collateral), (3, 54.0));
    }

    #[test]
    fn an_ask_that_is_not_paid_is_taken_after_sell_orders_the_budget_stopped() {
        // 50 sell orders at 10, then a character's 5 at 12 (ADR 0037), all wanted at 30: a budget
        // of 100 buys 10 of the sell orders, and the 5 not paid come after them.
        let mut one = item(1.0, &[(10.0, 50), (12.0, 5)], &[(30.0, 100, 1)]);
        one.asks[1].paid = false;
        let limits = Limits {
            budget: 100.0,
            ..OPEN
        };
        let fill = fill(std::slice::from_ref(&one), &limits, 0.0, 0.0).unwrap();
        assert_eq!((fill.shares[0].units, fill.profit), (15, 290.0));
        let parts: Vec<(usize, u64)> = (fill.shares[0].parts.iter())
            .map(|part| (part.ask, part.sold.units))
            .collect();
        assert_eq!(parts, [(0, 10), (1, 5)]);
        assert_eq!(fill.shares[0].cost, 160.0);
        // A paid ask after them is not taken: the budget is spent.
        one.asks.push(Ask::paid(13.0, 5));
        let fill = fill_of(&one, &limits);
        assert_eq!(fill.shares[0].units, 15);
        // Where the hold stopped the sell orders, the asset does not fit either.
        let small = Limits {
            cargo: 10.0,
            ..limits
        };
        assert_eq!(fill_of(&one, &small).shares[0].units, 10);
    }

    fn fill_of(one: &Candidate, limits: &Limits) -> Fill {
        fill(std::slice::from_ref(one), limits, 0.0, 0.0).unwrap()
    }

    #[test]
    fn items_of_no_volume_are_limited_by_depth_and_isk_only() {
        let free = item(0.0, &[(10.0, 50)], &[(30.0, 40, 1)]);
        let heavy = item(1.0, &[(10.0, 5)], &[(30.0, 5, 1)]);
        let filled = fill(&[free.clone(), heavy], &cargo(5.0), 0.0, 0.0).unwrap();
        assert_eq!((filled.shares[0].units, filled.shares[1].units), (40, 5));
        let limits = Limits {
            budget: 100.0,
            ..cargo(5.0)
        };
        assert_eq!(
            fill(&[free], &limits, 0.0, 0.0).unwrap().shares[0].units,
            10
        );
    }

    #[test]
    fn a_fraction_that_rounds_badly_still_fits() {
        let one = item(0.1, &[(1.0, 9)], &[(2.0, 9, 1)]);
        assert_eq!(
            fill(&[one], &cargo(0.3), 0.0, 0.0).unwrap().shares[0].units,
            3
        );
    }

    #[test]
    fn a_bid_whose_minimum_cannot_be_met_is_left_out() {
        // 100 is bid for no fewer than 50, and the hold takes 10.
        let one = item(1.0, &[(10.0, 100)], &[(100.0, 80, 50), (20.0, 80, 1)]);
        let filled = fill(std::slice::from_ref(&one), &cargo(10.0), 0.0, 0.0).unwrap();
        assert_eq!(sold(&filled.shares[0]), [(1, 10)]);
        let filled = fill(&[one], &cargo(60.0), 0.0, 0.0).unwrap();
        assert_eq!(sold(&filled.shares[0]), [(0, 60)]);
    }

    #[test]
    fn the_last_units_of_an_order_are_taken_below_its_minimum() {
        let one = item(1.0, &[(10.0, 100)], &[(20.0, 5, 50)]);
        assert_eq!(fill(&[one], &OPEN, 0.0, 0.0).unwrap().shares[0].units, 5);
    }

    #[test]
    fn what_a_refused_bid_frees_goes_to_other_items() {
        let picky = item(1.0, &[(10.0, 100)], &[(100.0, 80, 50)]);
        let plain = item(1.0, &[(10.0, 100)], &[(15.0, 80, 1)]);
        let fill = fill(&[picky, plain], &cargo(10.0), 0.0, 0.0).unwrap();
        assert_eq!((fill.shares[0].units, fill.shares[1].units), (0, 10));
    }

    #[test]
    fn a_tight_budget_goes_to_what_earns_most_per_isk() {
        // By m³ the dear one is first and takes the whole budget. Two cheap ones together beat it,
        // and neither does alone.
        let dear = item(1.0, &[(100.0, 9)], &[(130.0, 9, 1)]);
        let cheap = item(10.0, &[(10.0, 5)], &[(15.0, 5, 1)]);
        let limits = Limits {
            budget: 100.0,
            ..cargo(1000.0)
        };
        let fill = fill(&[dear, cheap.clone(), cheap], &limits, 0.0, 0.0).unwrap();
        assert_eq!(fill.profit, 50.0);
        assert_eq!(fill.shares[0].units, 0);
    }

    #[test]
    fn a_unit_that_returns_less_than_the_least_is_not_carried_and_the_better_ones_are() {
        // Worked by hand: 54,030,000 x (1 - 0.03375) = 52,206,487.50. Less 52,000,000 that is
        // 206,487.50 a unit, 0.397% of the ask; less 50,000,000 it is 2,206,487.50, 4.41%.
        let tax = crate::deals::sales_tax(5);
        let one = item(
            1.0,
            &[(50_000_000.0, 1), (52_000_000.0, 2)],
            &[(54_030_000.0, 3, 1)],
        );
        let carried = |least: f64| {
            let fill = fill(std::slice::from_ref(&one), &OPEN, tax, least).unwrap();
            (fill.shares[0].units, fill.profit)
        };
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let (units, profit) = carried(0.01);
        assert_eq!(units, 1, "the thin units are left out at 1%");
        assert!(close(profit, 2_206_487.5), "{profit}");
        let (units, profit) = carried(0.003);
        assert_eq!(units, 3, "and kept at 0.3%");
        assert!(close(profit, 2_206_487.5 + 2.0 * 206_487.5), "{profit}");
        assert_eq!(carried(0.0), carried(0.003), "none is the fill as it was");
        assert_eq!(carried(0.00397).0, 3);
        assert_eq!(carried(0.00398).0, 1);
        // Above every unit's return, nothing is carried.
        assert_eq!(fill(&[one], &OPEN, tax, 0.05), None);
        // A unit that returns exactly the least is kept: 10 less 8 is a quarter of 8.
        let exact = item(1.0, &[(8.0, 2), (9.0, 1)], &[(10.0, 3, 1)]);
        let units = |least| fill(std::slice::from_ref(&exact), &OPEN, 0.0, least).unwrap();
        assert_eq!(units(0.25).shares[0].units, 2);
        assert_eq!(units(0.0).shares[0].units, 3);
        // An ask at no cost, as a contract's units are, returns anything (ADR 0035).
        let given = item(1.0, &[(0.0, 2), (9.0, 1)], &[(10.0, 3, 1)]);
        let filled = fill(&[given], &OPEN, 0.0, 5.0).unwrap();
        assert_eq!((filled.shares[0].units, filled.profit), (2, 20.0));
    }

    #[test]
    fn nothing_to_carry_is_none() {
        assert_eq!(fill(&[], &OPEN, 0.0, 0.0), None);
        let too_big = item(10.0, &[(1.0, 1)], &[(9.0, 1, 1)]);
        assert_eq!(fill(&[too_big], &cargo(5.0), 0.0, 0.0), None);
    }

    fn random_case(rng: &mut StdRng) -> (Vec<Candidate>, Limits) {
        let items = rng.gen_range(1..=3);
        let candidates = (0..items)
            .map(|_| {
                let mut asks: Vec<(f64, u64)> = (0..rng.gen_range(1..=3))
                    .map(|_| (f64::from(rng.gen_range(1..40)), rng.gen_range(1..=4)))
                    .collect();
                let mut bids: Vec<(f64, u64, u64)> = (0..rng.gen_range(1..=3))
                    .map(|_| {
                        let min = if rng.gen_bool(0.3) {
                            rng.gen_range(2..=4)
                        } else {
                            1
                        };
                        (f64::from(rng.gen_range(1..60)), rng.gen_range(1..=4), min)
                    })
                    .collect();
                asks.sort_by(|a, b| a.0.total_cmp(&b.0));
                bids.sort_by(|a, b| b.0.total_cmp(&a.0));
                let volume = [0.0, 0.5, 1.0, 2.0, 5.0][rng.gen_range(0..5)];
                item(volume, &asks, &bids)
            })
            .collect();
        let maybe = |rng: &mut StdRng, high: i32| {
            if rng.gen_bool(0.5) {
                f64::INFINITY
            } else {
                f64::from(rng.gen_range(10..high))
            }
        };
        let limits = Limits {
            cargo: f64::from(rng.gen_range(1..20)),
            budget: maybe(rng, 200),
            collateral: maybe(rng, 300),
        };
        (candidates, limits)
    }

    /// The most profit any number of each item makes, with every bid taken whatever its minimum,
    /// of the units that return at least `least` on their ask, worked out here by division and not
    /// by the fill's test. It is the best possible only without minimums: under a collateral limit,
    /// leaving out a high bid can make room for more units at a lower one.
    fn exhaustive(candidates: &[Candidate], limits: &Limits, keep: f64, least: f64) -> f64 {
        let free: Vec<Vec<bool>> = candidates
            .iter()
            .map(|c| vec![true; c.bids.len()])
            .collect();
        let all: Vec<Vec<Segment>> = candidates
            .iter()
            .zip(&free)
            .map(|(c, usable)| {
                let mut all = segments(c, usable, keep, 0.0);
                all.retain(|it| (it.bid * keep - it.ask) / it.ask >= least);
                all
            })
            .collect();
        fn walk(
            item: usize,
            room: Room,
            candidates: &[Candidate],
            all: &[Vec<Segment>],
            keep: f64,
        ) -> f64 {
            if item == all.len() {
                return 0.0;
            }
            let mut best = walk(item + 1, room, candidates, all, keep);
            let (mut room, mut profit) = (room, 0.0);
            for segment in &all[item] {
                for _ in 0..segment.units {
                    if room.fits(candidates[item].volume, segment) == 0 {
                        return best;
                    }
                    room.take(1, candidates[item].volume, segment);
                    profit += segment.bid * keep - segment.ask;
                    best = best.max(profit + walk(item + 1, room, candidates, all, keep));
                }
            }
            best
        }
        walk(0, Room::new(limits), candidates, &all, keep)
    }

    #[test]
    fn random_fills_keep_every_limit_and_are_compared_with_exhaustive_search() {
        let mut rng = StdRng::seed_from_u64(1);
        let (mut sum, mut best_sum, mut worst, mut exact, mut cases) = (0.0, 0.0, 1.0f64, 0, 0);
        let mut held_back = 0;
        for _ in 0..4000 {
            let (candidates, limits) = random_case(&mut rng);
            let keep = 0.95;
            // A least return per unit in half the cases (ADR 0035).
            let least = [0.0, 0.0, 0.0, 0.1, 0.5, 1.0][rng.gen_range(0..6)];
            let most = exhaustive(&candidates, &limits, keep, least);
            held_back += usize::from(most < exhaustive(&candidates, &limits, keep, 0.0));
            let Some(fill) = fill(&candidates, &limits, 1.0 - keep, least) else {
                let minimums = candidates
                    .iter()
                    .flat_map(|c| &c.bids)
                    .any(|bid| bid.least() > 1);
                assert!(
                    most < 1e-9 || minimums,
                    "missed {most} in {candidates:?} {limits:?}"
                );
                continue;
            };
            let total = |of: fn(&Share) -> f64| fill.shares.iter().map(of).sum::<f64>();
            let volume: f64 = fill
                .shares
                .iter()
                .zip(&candidates)
                .map(|(share, candidate)| share.units as f64 * candidate.volume)
                .sum();
            assert!(volume <= limits.cargo + 1e-6);
            assert!(total(|share| share.cost) <= limits.budget + 1e-6);
            assert!(total(|share| share.sale) <= limits.collateral + 1e-6);
            for (share, candidate) in fill.shares.iter().zip(&candidates) {
                let asked: u64 = candidate.asks.iter().map(|ask| ask.units).sum();
                assert!(share.units <= asked);
                assert_eq!(
                    share.bids.iter().map(|bid| bid.units).sum::<u64>(),
                    share.units
                );
                for Sold {
                    order_id: id,
                    units: count,
                    ..
                } in &share.bids
                {
                    let bid = candidate
                        .bids
                        .iter()
                        .find(|bid| bid.order_id == *id)
                        .unwrap();
                    assert!((bid.least()..=bid.units).contains(count), "{bid:?} {count}");
                }
                // Every unit carried returns at least the least on its own ask.
                for part in &share.parts {
                    let ask = candidate.asks[part.ask].price;
                    let earns = (part.sold.price * keep - ask) / ask;
                    assert!(earns >= least, "{earns} below {least} in {candidate:?}");
                }
            }
            if candidates
                .iter()
                .flat_map(|c| &c.bids)
                .all(|bid| bid.least() <= 1)
            {
                assert!(fill.profit <= most + 1e-6, "better than possible");
                let single = (0..candidates.len())
                    .map(|index| exhaustive(&candidates[index..=index], &limits, keep, least))
                    .fold(0.0, f64::max);
                assert!(fill.profit >= single - 1e-6, "below the best single item");
                cases += 1;
                sum += fill.profit;
                best_sum += most;
                worst = worst.min(fill.profit / most);
                exact += usize::from(fill.profit >= most - 1e-6);
            }
        }
        println!(
            "{cases} cases: {exact} exact, {:.4} of the best profit overall, {worst:.3} at worst, \
             {held_back} where the least return held units back",
            sum / best_sum
        );
        assert!(held_back > 300, "the least return is too easy: {held_back}");
        assert!(
            sum / best_sum > 0.95,
            "the gap has grown: {}",
            sum / best_sum
        );
    }
}
