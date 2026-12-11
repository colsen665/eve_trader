//! Signs that a deal may not be what it looks like (ADR 0014). They are read from the selling side:
//! a single cheap sell order is an opportunity, and not a risk.

/// A bid this many times CCP's average price is flagged.
pub const PRICE_FACTOR: f64 = 3.0;

/// A buy order younger than this is flagged, in seconds.
pub const NEW_SECONDS: i64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags {
    /// A bid is far above the average price.
    pub price: bool,
    /// The type has a single buy order in the destination region.
    pub single: bool,
    /// A buy order is new.
    pub new: bool,
    /// Something is in a player structure.
    pub structure: bool,
}

impl Flags {
    pub fn any(self) -> bool {
        self != Self::default()
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            price: self.price || other.price,
            single: self.single || other.single,
            new: self.new || other.new,
            structure: self.structure || other.structure,
        }
    }

    /// A letter for each, such as `PS`.
    pub fn letters(self) -> String {
        [
            (self.price, 'P'),
            (self.single, '1'),
            (self.new, 'N'),
            (self.structure, 'S'),
        ]
        .into_iter()
        .filter_map(|(set, letter)| set.then_some(letter))
        .collect()
    }
}

/// What the letters mean, for the report and the help.
pub const LEGEND: &str = "P: a bid above 3 times the average price. 1: a single buy order in the region. \
                          N: a buy order under an hour old. S: a player structure. \
                          C: buys a public contract, which is no warning. \
                          A: carries a character's assets, which are not bought. The mark is no warning.";

/// Whether a price is far above the average, which is not known for every type.
pub fn is_far_above(price: f64, average: Option<f64>) -> bool {
    average.is_some_and(|average| average > 0.0 && price > average * PRICE_FACTOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_is_compared_with_a_known_average_only() {
        assert!(is_far_above(301.0, Some(100.0)));
        assert!(!is_far_above(300.0, Some(100.0)));
        assert!(!is_far_above(1e12, None));
        assert!(!is_far_above(1e12, Some(0.0)));
    }

    #[test]
    fn merged_flags_are_set_when_either_is() {
        let price = Flags {
            price: true,
            ..Flags::default()
        };
        let new = Flags {
            new: true,
            ..Flags::default()
        };
        assert_eq!(price.merge(new).letters(), "PN");
        assert!(price.any() && !Flags::default().any());
    }
}
