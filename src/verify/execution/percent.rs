//! Percentages that are compared exactly.

use std::fmt;
use std::str::FromStr;

use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// From 0 to 100, with up to two decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Percent {
    hundredths: u32,
}

impl Percent {
    /// What is missing to 100.
    pub fn complement(self) -> Self {
        Self {
            hundredths: 10_000 - self.hundredths,
        }
    }

    /// Whether `part` of `total` is at least this share. A share of nothing is
    /// not defined, so it is never enough.
    pub fn is_met(self, part: usize, total: usize) -> bool {
        let (part, total) = (part as u128, total as u128);
        total > 0 && part * 10_000 >= u128::from(self.hundredths) * total
    }
}

impl FromStr for Percent {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let (whole, decimals) = text.split_once('.').unwrap_or((text, "0"));
        let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let hundredths = (is_number(whole) && is_number(decimals) && decimals.len() <= 2)
            .then(|| format!("{whole}{decimals:0<2}").parse().ok())
            .flatten();
        hundredths
            .filter(|hundredths| *hundredths <= 10_000)
            .map(|hundredths| Self { hundredths })
            .ok_or_else(|| {
                format!("invalid percentage `{text}`, expected 0 to 100 with up to two decimals")
            })
    }
}

impl fmt::Display for Percent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", f64::from(self.hundredths) / 100.0)
    }
}

impl Serialize for Percent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(f64::from(self.hundredths) / 100.0)
    }
}

/// A number in TOML, with or without decimals.
impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Number;

        impl Visitor<'_> for Number {
            type Value = Percent;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number from 0 to 100")
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Percent, E> {
                value.to_string().parse().map_err(E::custom)
            }

            fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<Percent, E> {
                value.to_string().parse().map_err(E::custom)
            }
        }

        deserializer.deserialize_any(Number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn percent(text: &str) -> Percent {
        text.parse().unwrap()
    }

    #[test]
    fn a_share_is_compared_before_rounding() {
        assert!(percent("66.66").is_met(2, 3));
        assert!(!percent("66.67").is_met(2, 3));
        // not so with floating-point numbers
        assert!(percent("1.1").is_met(11, 1000));
        assert!(percent("100").is_met(3, 3));
        assert!(!percent("100").is_met(99_999, 100_000));
    }

    #[test]
    fn nothing_is_never_enough() {
        assert!(!percent("0").is_met(0, 0));
        assert!(percent("0").is_met(0, 1));
    }

    #[test]
    fn only_numbers_in_the_range_are_percentages() {
        for text in [
            "", "-1", "100.01", "101", "1.234", "1e1", "NaN", "50%", ".5", "5.",
        ] {
            assert!(text.parse::<Percent>().is_err(), "{text}");
        }
        for text in ["0", "7.5", "99.99", "100"] {
            assert_eq!(percent(text).to_string(), text);
        }
    }
}
