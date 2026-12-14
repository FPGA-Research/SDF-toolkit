use crate::enums::{Corner, TimeUnit};
use crate::error::ModelError;
use crate::number::{Number, format_whole};
use crate::repr::python_repr;
use std::fmt;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TimescaleValue {
    One = 1,
    Ten = 10,
    Hundred = 100,
}

impl TimescaleValue {
    pub const fn get(self) -> u64 {
        self as u64
    }

    pub fn from_integer(value: i64) -> Result<Self, ModelError> {
        match value {
            1 => Ok(Self::One),
            10 => Ok(Self::Ten),
            100 => Ok(Self::Hundred),
            other => Err(ModelError(format!(
                "Invalid SDF timescale value {other}; use one of (1, 10, 100)"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timescale {
    pub value: TimescaleValue,
    pub unit: TimeUnit,
}

impl Timescale {
    pub const DEFAULT: Self = Self {
        value: TimescaleValue::One,
        unit: TimeUnit::Ns,
    };

    pub const fn femtoseconds(self) -> u64 {
        self.value.get() * self.unit.femtoseconds()
    }
}

impl FromStr for Timescale {
    type Err = ModelError;

    fn from_str(text: &str) -> Result<Self, ModelError> {
        let invalid = || ModelError(format!("Invalid SDF timescale {}", python_repr(text)));
        let trimmed = text.trim();
        let number_end = trimmed
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(trimmed.len());
        let (number, rest) = trimmed.split_at(number_end);
        let unit_text = rest.trim_start_matches(' ');
        let well_formed = number.starts_with(|c: char| c.is_ascii_digit())
            && number.matches('.').count() <= 1
            && !unit_text.is_empty()
            && unit_text.chars().all(|c| c.is_ascii_lowercase());
        if !well_formed {
            return Err(invalid());
        }
        let unit = TimeUnit::from_str(unit_text).map_err(|_| invalid())?;
        let decimal = bigdecimal::BigDecimal::from_str(number).map_err(|_| invalid())?;
        if !decimal.is_integer() {
            return Err(ModelError(format!(
                "Invalid SDF timescale value {number}; use one of 1, 10, 100"
            )));
        }
        let integer = decimal
            .with_scale(0)
            .to_string()
            .parse::<i64>()
            .map_err(|_| invalid())?;
        Ok(Self {
            value: TimescaleValue::from_integer(integer)?,
            unit,
        })
    }
}

impl fmt::Display for Timescale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value.get(), self.unit)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Values {
    pub min: Option<Number>,
    pub typ: Option<Number>,
    pub max: Option<Number>,
}

impl Values {
    pub fn uniform(value: Number) -> Self {
        Self {
            min: Some(value.clone()),
            typ: Some(value.clone()),
            max: Some(value),
        }
    }

    pub const fn at(&self, corner: Corner) -> Option<&Number> {
        match corner {
            Corner::Min => self.min.as_ref(),
            Corner::Typ => self.typ.as_ref(),
            Corner::Max => self.max.as_ref(),
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.min.is_none() && self.typ.is_none() && self.max.is_none()
    }

    pub fn corners(&self) -> [Option<&Number>; 3] {
        [self.min.as_ref(), self.typ.as_ref(), self.max.as_ref()]
    }
}

pub fn require_non_negative(owner: &dyn fmt::Display, field: &str, values: Option<&Values>) -> Result<(), ModelError> {
    let Some(values) = values else { return Ok(()) };
    let corners = values.corners();
    if corners.iter().flatten().all(|v| !v.is_negative()) {
        return Ok(());
    }
    let triple = corners.map(|v| v.map(format_whole).unwrap_or_default()).join(":");
    Err(ModelError(format!(
        "{owner} {field} ({triple}) is negative, but SDF types it as a value, which is zero or positive"
    )))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PulseLimits {
    pub reject: Values,
    pub error: Option<Values>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Delval {
    pub value: Values,
    pub limits: Option<PulseLimits>,
}

impl From<Values> for Delval {
    fn from(value: Values) -> Self {
        Self { value, limits: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RvalueCount {
    One = 1,
    Two = 2,
    Three = 3,
    Six = 6,
    Twelve = 12,
}

impl RvalueCount {
    const ALL: [Self; 5] = [Self::One, Self::Two, Self::Three, Self::Six, Self::Twelve];

    fn of(count: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|c| *c as usize == count)
    }

    fn padded(count: usize) -> Option<Self> {
        match count {
            4 | 5 => Some(Self::Six),
            7..=11 => Some(Self::Twelve),
            other => Self::of(other),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DelayValues {
    delvals: Vec<Delval>,
}

impl DelayValues {
    pub fn new(delvals: Vec<Delval>) -> Result<Self, ModelError> {
        match RvalueCount::of(delvals.len()) {
            Some(_) => Ok(Self { delvals }),
            None => Err(ModelError(format!(
                "An SDF delay takes (1, 2, 3, 6, 12) rvalues, got {}. Build it with DelayValues.padded to fill \
                 a 4- to 11-rvalue list with trailing empty rvalues.",
                delvals.len()
            ))),
        }
    }

    pub fn padded(mut delvals: Vec<Delval>) -> Result<Self, ModelError> {
        if let Some(count) = RvalueCount::padded(delvals.len()) {
            delvals.resize_with(count as usize, Delval::default);
        }
        Self::new(delvals)
    }

    pub fn of(rvalues: impl IntoIterator<Item = Values>) -> Result<Self, ModelError> {
        Self::padded(rvalues.into_iter().map(Delval::from).collect())
    }

    pub fn delvals(&self) -> &[Delval] {
        &self.delvals
    }

    pub fn count(&self) -> RvalueCount {
        RvalueCount::of(self.delvals.len()).expect("constructor checked the rvalue count")
    }

    pub fn rvalues(&self) -> impl ExactSizeIterator<Item = &Values> {
        self.delvals.iter().map(|d| &d.value)
    }

    pub fn has_limits(&self) -> bool {
        self.delvals.iter().any(|d| d.limits.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn n(text: &str) -> Number {
        Number::from_str(text).unwrap()
    }

    #[rstest]
    #[case("1ns", TimescaleValue::One, TimeUnit::Ns)]
    #[case("10 ps", TimescaleValue::Ten, TimeUnit::Ps)]
    #[case("100.0ms", TimescaleValue::Hundred, TimeUnit::Ms)]
    #[case(" 1.0 fs ", TimescaleValue::One, TimeUnit::Fs)]
    fn timescale_parses_sdf_text(#[case] text: &str, #[case] value: TimescaleValue, #[case] unit: TimeUnit) {
        assert_eq!(Timescale::from_str(text).unwrap(), Timescale { value, unit });
    }

    #[rstest]
    #[case("1nsGARBAGE", "Invalid SDF timescale '1nsGARBAGE'")]
    #[case("ns", "Invalid SDF timescale 'ns'")]
    #[case("1n\\'s", "Invalid SDF timescale \"1n\\\\'s\"")]
    #[case("1.5ns", "Invalid SDF timescale value 1.5; use one of 1, 10, 100")]
    #[case("5ns", "Invalid SDF timescale value 5; use one of (1, 10, 100)")]
    fn timescale_rejects_bad_text(#[case] text: &str, #[case] message: &str) {
        assert_eq!(Timescale::from_str(text).unwrap_err().0, message);
    }

    #[rstest]
    #[case(1, 6)]
    #[case(4, 6)]
    #[case(5, 6)]
    #[case(7, 12)]
    #[case(11, 12)]
    #[case(12, 12)]
    fn padded_fills_to_a_legal_count(#[case] given: usize, #[case] expected: usize) {
        let delay = DelayValues::of((0..given).map(|_| Values::uniform(n("1")))).unwrap();
        let expected = if given == 1 { 1 } else { expected };
        assert_eq!(delay.delvals().len(), expected);
        assert!(
            delay.delvals()[given..]
                .iter()
                .all(|d| d.value.is_empty() && d.limits.is_none())
        );
    }

    #[rstest]
    #[case(0)]
    #[case(4)]
    #[case(13)]
    fn new_rejects_an_undefined_count(#[case] count: usize) {
        let error = DelayValues::new(vec![Delval::default(); count]).unwrap_err();
        assert!(
            error
                .0
                .starts_with(&format!("An SDF delay takes (1, 2, 3, 6, 12) rvalues, got {count}."))
        );
    }

    #[rstest]
    #[case(
        Some("-1"),
        None,
        Some("2"),
        "x limit (-1::2) is negative, but SDF types it as a value, which is zero or positive"
    )]
    #[case(
        None,
        Some("-1.50"),
        None,
        "x limit (:-1.5:) is negative, but SDF types it as a value, which is zero or positive"
    )]
    fn negative_value_names_the_triple(
        #[case] min: Option<&str>,
        #[case] typ: Option<&str>,
        #[case] max: Option<&str>,
        #[case] message: &str,
    ) {
        let values = Values {
            min: min.map(n),
            typ: typ.map(n),
            max: max.map(n),
        };
        assert_eq!(
            require_non_negative(&"x", "limit", Some(&values)).unwrap_err().0,
            message
        );
    }
}
