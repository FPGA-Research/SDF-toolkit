use crate::enums::{Corner, EdgeSelect, TimeUnit, Transition};
use crate::error::{DelayArithmeticError, ModelError, UnalignableDelayError};
use crate::number::{Number, format_whole};
use crate::repr::python_repr;
use std::convert::Infallible;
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

    pub fn try_map<E>(&self, mut f: impl FnMut(&Number) -> Result<Number, E>) -> Result<Self, E> {
        let mut apply = |value: &Option<Number>| value.as_ref().map(&mut f).transpose();
        Ok(Self {
            min: apply(&self.min)?,
            typ: apply(&self.typ)?,
            max: apply(&self.max)?,
        })
    }

    pub fn map(&self, f: impl Fn(&Number) -> Number) -> Self {
        let Ok(mapped) = self.try_map(|n| Ok::<_, Infallible>(f(n)));
        mapped
    }

    fn zip_with(&self, other: &Self, f: impl Fn(&Number, &Number) -> Number) -> Self {
        let apply = |a: &Option<Number>, b: &Option<Number>| a.as_ref().zip(b.as_ref()).map(|(a, b)| f(a, b));
        Self {
            min: apply(&self.min, &other.min),
            typ: apply(&self.typ, &other.typ),
            max: apply(&self.max, &other.max),
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        self.zip_with(other, Number::add)
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.zip_with(other, Number::sub)
    }

    pub fn neg(&self) -> Self {
        self.map(Number::neg)
    }

    pub fn scale(&self, factor: &Number) -> Self {
        self.map(|v| v.mul(factor))
    }

    pub fn approx_eq(&self, other: &Self, tolerance: &Number) -> bool {
        self.corners().into_iter().zip(other.corners()).all(|pair| match pair {
            (None, None) => true,
            (Some(a), Some(b)) => a.sub(b).abs() <= *tolerance,
            _ => false,
        })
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

impl PulseLimits {
    pub fn try_map<E>(&self, mut f: impl FnMut(&Number) -> Result<Number, E>) -> Result<Self, E> {
        Ok(Self {
            reject: self.reject.try_map(&mut f)?,
            error: self.error.as_ref().map(|e| e.try_map(&mut f)).transpose()?,
        })
    }

    pub fn approx_eq(&self, other: &Self, tolerance: &Number) -> bool {
        let errors_match = match (&self.error, &other.error) {
            (None, None) => true,
            (Some(a), Some(b)) => a.approx_eq(b, tolerance),
            _ => false,
        };
        errors_match && self.reject.approx_eq(&other.reject, tolerance)
    }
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

    fn padded_len(count: usize) -> usize {
        Self::padded(count).map_or(count, |c| c as usize)
    }
}

const fn two_value_index(transition: Transition) -> usize {
    match transition {
        Transition::T10 | Transition::T1Z | Transition::TZ0 => 1,
        _ => 0,
    }
}

const fn three_value_index(transition: Transition) -> usize {
    match transition {
        Transition::T10 | Transition::TZ0 => 1,
        Transition::T0Z | Transition::T1Z => 2,
        _ => 0,
    }
}

const SIX_TRANSITIONS: [Transition; 6] = [
    Transition::T01,
    Transition::T10,
    Transition::T0Z,
    Transition::TZ1,
    Transition::T1Z,
    Transition::TZ0,
];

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

    pub fn from_parts(rvalues: Vec<Values>, limits: Option<Vec<Option<PulseLimits>>>) -> Result<Self, ModelError> {
        let Some(limits) = limits.filter(|_| RvalueCount::of(rvalues.len()).is_some()) else {
            return Self::new(rvalues.into_iter().map(Delval::from).collect());
        };
        if limits.len() != rvalues.len() {
            return Err(ModelError(format!(
                "Pulse limits have {} positions for {} rvalues; give one per rvalue",
                limits.len(),
                rvalues.len()
            )));
        }
        if limits.iter().all(Option::is_none) {
            return Err(ModelError(
                "Pulse limits hold no limit; pass limits=None instead".to_owned(),
            ));
        }
        Self::new(
            rvalues
                .into_iter()
                .zip(limits)
                .map(|(value, limits)| Delval { value, limits })
                .collect(),
        )
    }

    pub fn padded_parts(
        mut rvalues: Vec<Values>,
        limits: Option<Vec<Option<PulseLimits>>>,
    ) -> Result<Self, ModelError> {
        let fill = RvalueCount::padded_len(rvalues.len()) - rvalues.len();
        rvalues.resize_with(rvalues.len() + fill, Values::default);
        let limits = limits.map(|mut limits| {
            limits.resize_with(limits.len() + fill, || None);
            limits
        });
        Self::from_parts(rvalues, limits)
    }

    pub fn limits(&self) -> Option<impl ExactSizeIterator<Item = Option<&PulseLimits>>> {
        self.has_limits()
            .then(|| self.delvals.iter().map(|d| d.limits.as_ref()))
    }

    pub fn for_transition(&self, transition: Transition) -> Result<&Values, ModelError> {
        let index = transition as usize;
        let count = self.count();
        if count == RvalueCount::Twelve {
            return Ok(&self.delvals[index].value);
        }
        if index >= SIX_TRANSITIONS.len() {
            return Err(ModelError(format!(
                "Transition {transition} needs 12 rvalues; this delay has {}",
                count as usize
            )));
        }
        let position = match count {
            RvalueCount::One => 0,
            RvalueCount::Two => two_value_index(transition),
            RvalueCount::Three => three_value_index(transition),
            RvalueCount::Six | RvalueCount::Twelve => index,
        };
        Ok(&self.delvals[position].value)
    }

    fn six_value_form(&self) -> Vec<&Values> {
        SIX_TRANSITIONS
            .iter()
            .map(|t| {
                self.for_transition(*t)
                    .expect("every delay times the six 0, 1 and Z transitions")
            })
            .collect()
    }

    pub fn scalar(&self, corner: Corner, edge: EdgeSelect) -> Option<&Number> {
        let rise_or_fall = |transition| {
            self.for_transition(transition)
                .expect("every delay times the 01 and 10 transitions")
                .at(corner)
        };
        let mut present = match edge {
            EdgeSelect::Rise => vec![rise_or_fall(Transition::T01)],
            EdgeSelect::Fall => vec![rise_or_fall(Transition::T10)],
            EdgeSelect::Worst | EdgeSelect::Best => self.rvalues().map(|v| v.at(corner)).collect(),
        }
        .into_iter()
        .flatten();
        let first = present.next()?;
        Some(present.fold(first, |kept, v| {
            let replaces = match edge {
                EdgeSelect::Best => v < kept,
                _ => v > kept,
            };
            if replaces { v } else { kept }
        }))
    }

    pub fn aligned<'a>(&'a self, other: &'a Self) -> Result<(Vec<&'a Values>, Vec<&'a Values>), UnalignableDelayError> {
        let mine: Vec<&Values> = self.rvalues().collect();
        let theirs: Vec<&Values> = other.rvalues().collect();
        let (m, t) = (mine.len(), theirs.len());
        if m == t {
            return Ok((mine, theirs));
        }
        if (m == 12) != (t == 12) {
            return Err(UnalignableDelayError(format!(
                "Cannot align a {m}-rvalue delay with a {t}-rvalue delay; only the 12-value form gives the X transitions"
            )));
        }
        if m == 1 {
            return Ok((vec![mine[0]; t], theirs));
        }
        if t == 1 {
            return Ok((mine, vec![theirs[0]; m]));
        }
        Ok((self.six_value_form(), other.six_value_form()))
    }

    fn combine(
        &self,
        other: &Self,
        operation: &str,
        f: impl Fn(&Values, &Values) -> Values,
    ) -> Result<Self, DelayArithmeticError> {
        if self.has_limits() || other.has_limits() {
            return Err(DelayArithmeticError::PulseLimits(ModelError(format!(
                "Cannot {operation} delays that carry pulse limits, since the limits of the result are not \
                 defined. Drop the limits first with delay.replace(limits=None)."
            ))));
        }
        let (mine, theirs) = self.aligned(other)?;
        let delvals = mine
            .into_iter()
            .zip(theirs)
            .map(|(a, b)| Delval::from(f(a, b)))
            .collect();
        Ok(Self::new(delvals).expect("aligned delays keep a legal rvalue count"))
    }

    pub fn add(&self, other: &Self) -> Result<Self, DelayArithmeticError> {
        self.combine(other, "add", Values::add)
    }

    pub fn sub(&self, other: &Self) -> Result<Self, DelayArithmeticError> {
        self.combine(other, "subtract", Values::sub)
    }

    pub fn try_map<E>(&self, mut f: impl FnMut(&Number) -> Result<Number, E>) -> Result<Self, E> {
        let values: Vec<Values> = self.rvalues().map(|v| v.try_map(&mut f)).collect::<Result<_, E>>()?;
        let limits: Vec<Option<PulseLimits>> = self
            .delvals
            .iter()
            .map(|d| d.limits.as_ref().map(|l| l.try_map(&mut f)).transpose())
            .collect::<Result<_, E>>()?;
        let delvals = values
            .into_iter()
            .zip(limits)
            .map(|(value, limits)| Delval { value, limits })
            .collect();
        Ok(Self { delvals })
    }

    pub fn scale(&self, factor: &Number) -> Self {
        let Ok(scaled) = self.try_map(|n| Ok::<_, Infallible>(n.mul(factor)));
        scaled
    }

    pub fn approx_eq(&self, other: &Self, tolerance: &Number) -> bool {
        let limits_match = match (self.has_limits(), other.has_limits()) {
            (false, false) => true,
            (true, true) => {
                self.delvals.len() == other.delvals.len()
                    && self
                        .delvals
                        .iter()
                        .zip(&other.delvals)
                        .all(|(a, b)| match (&a.limits, &b.limits) {
                            (None, None) => true,
                            (Some(a), Some(b)) => a.approx_eq(b, tolerance),
                            _ => false,
                        })
            }
            _ => false,
        };
        limits_match
            && self.delvals.len() == other.delvals.len()
            && self
                .rvalues()
                .zip(other.rvalues())
                .all(|(a, b)| a.approx_eq(b, tolerance))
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

    fn delay(maxima: &[&str]) -> DelayValues {
        DelayValues::of(maxima.iter().map(|m| Values::uniform(n(m)))).unwrap()
    }

    #[rstest]
    #[case(&["1", "2"], &["10", "20"], &["11", "22"])]
    #[case(&["1"], &["10", "20", "30"], &["11", "21", "31"])]
    #[case(&["10", "20"], &["1"], &["11", "21"])]
    #[case(&["1", "2"], &["10", "20", "30"], &["11", "22", "31", "11", "32", "22"])]
    fn add_aligns_rvalue_forms(#[case] a: &[&str], #[case] b: &[&str], #[case] expected: &[&str]) {
        assert_eq!(delay(a).add(&delay(b)).unwrap(), delay(expected));
    }

    #[rstest]
    #[case(&["1"])]
    #[case(&["1", "2"])]
    fn only_twelve_aligns_with_twelve(#[case] short: &[&str]) {
        let twelve = delay(&["0"; 12]);
        assert!(matches!(
            delay(short).add(&twelve),
            Err(DelayArithmeticError::Unalignable(_))
        ));
    }

    #[rstest]
    #[case(EdgeSelect::Worst, "3.0")]
    #[case(EdgeSelect::Best, "1.0")]
    #[case(EdgeSelect::Rise, "1.0")]
    #[case(EdgeSelect::Fall, "3.0")]
    fn scalar_keeps_the_first_extreme(#[case] edge: EdgeSelect, #[case] expected: &str) {
        let delay = delay(&["1.0", "3.0", "1", "3", "3", "2"]);
        let found = delay.scalar(Corner::Max, edge).map(crate::number::decimal_str);
        assert_eq!(found.as_deref(), Some(expected));
    }

    #[rstest]
    #[case(Transition::T0X, 6)]
    #[case(Transition::TZX, 3)]
    fn x_transitions_need_twelve_rvalues(#[case] transition: Transition, #[case] count: usize) {
        let delay = delay(&vec!["1"; count]);
        assert_eq!(
            delay.for_transition(transition).unwrap_err().0,
            format!("Transition {transition} needs 12 rvalues; this delay has {count}")
        );
    }

    #[rstest]
    #[case(1, Some(vec![None]), "Pulse limits hold no limit; pass limits=None instead")]
    #[case(1, Some(vec![None, None]), "Pulse limits have 2 positions for 1 rvalues; give one per rvalue")]
    fn from_parts_checks_the_limits(
        #[case] count: usize,
        #[case] limits: Option<Vec<Option<PulseLimits>>>,
        #[case] message: &str,
    ) {
        let error = DelayValues::from_parts(vec![Values::default(); count], limits).unwrap_err();
        assert_eq!(error.0, message);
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
