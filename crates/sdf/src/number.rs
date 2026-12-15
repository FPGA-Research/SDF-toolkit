use bigdecimal::num_bigint::{BigInt, Sign};
use bigdecimal::{BigDecimal, RoundingMode, Zero};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::ops::Range;
use std::str::FromStr;

const CONTEXT_PRECISION: NonZeroU64 = NonZeroU64::new(28).expect("28 is not zero");

const ZERO_OPERAND_DIGITS: i64 = 29;

fn rescaled(value: &BigDecimal, scale: i64) -> BigDecimal {
    let (coefficient, current) = value.as_bigint_and_exponent();
    let shift = u32::try_from(scale - current).expect("rescaled only appends zeros");
    BigDecimal::new(coefficient * BigInt::from(10).pow(shift), scale)
}

fn round_to_context(value: BigDecimal) -> BigDecimal {
    if value.digits() <= CONTEXT_PRECISION.get() {
        return value;
    }
    let rounded = value.with_precision_round(CONTEXT_PRECISION, RoundingMode::HalfEven);
    if rounded.digits() > CONTEXT_PRECISION.get() {
        rounded.with_precision_round(CONTEXT_PRECISION, RoundingMode::HalfEven)
    } else {
        rounded
    }
}

#[derive(Clone, Debug)]
pub struct Number {
    value: BigDecimal,
    negative_zero: bool,
}

impl Number {
    pub fn zero() -> Self {
        Self::from(BigDecimal::zero())
    }

    pub const fn value(&self) -> &BigDecimal {
        &self.value
    }

    pub fn is_negative(&self) -> bool {
        self.value.sign() == Sign::Minus
    }

    pub fn is_sign_negative(&self) -> bool {
        self.negative_zero || self.is_negative()
    }

    fn rounded(exact: BigDecimal, zero_is_negative: bool) -> Self {
        let value = round_to_context(exact);
        Self {
            negative_zero: zero_is_negative && value.is_zero(),
            value,
        }
    }

    fn scale(&self) -> i64 {
        self.value.fractional_digit_count()
    }

    fn negated(&self) -> Self {
        Self {
            value: -&self.value,
            negative_zero: self.value.is_zero() && !self.negative_zero,
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        let scale = self.scale().max(other.scale());
        match (self.value.is_zero(), other.value.is_zero()) {
            (true, true) => Self::rounded(
                BigDecimal::new(BigInt::zero(), scale),
                self.negative_zero && other.negative_zero,
            ),
            (true, false) => Self::rounded(
                rescaled(&other.value, scale.min(other.scale() + ZERO_OPERAND_DIGITS)),
                false,
            ),
            (false, true) => Self::rounded(
                rescaled(&self.value, scale.min(self.scale() + ZERO_OPERAND_DIGITS)),
                false,
            ),
            (false, false) => Self::rounded(rescaled(&self.value, scale) + rescaled(&other.value, scale), false),
        }
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.negated())
    }

    pub fn mul(&self, other: &Self) -> Self {
        let (a, a_scale) = self.value.as_bigint_and_exponent();
        let (b, b_scale) = other.value.as_bigint_and_exponent();
        Self::rounded(
            BigDecimal::new(a * b, a_scale + b_scale),
            self.is_sign_negative() != other.is_sign_negative(),
        )
    }

    pub fn neg(&self) -> Self {
        Self::rounded(-&self.value, false)
    }

    pub fn abs(&self) -> Self {
        Self::rounded(self.value.abs(), false)
    }
}

impl From<BigDecimal> for Number {
    fn from(value: BigDecimal) -> Self {
        Self {
            value,
            negative_zero: false,
        }
    }
}

impl FromStr for Number {
    type Err = bigdecimal::ParseBigDecimalError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let value = BigDecimal::from_str(text)?;
        let negative_zero = value.sign() == Sign::NoSign && text.trim_start().starts_with('-');
        Ok(Self { value, negative_zero })
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for Number {}

impl Hash for Number {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        self.value.cmp(&other.value)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&decimal_str(self))
    }
}

const REPR_FIXED_POINTS: Range<i64> = -3..17;

pub fn format_number(number: &Number) -> String {
    let (coefficient, scale) = number.value.as_bigint_and_exponent();
    let negative = number.is_sign_negative();
    let all_digits = coefficient.magnitude().to_string();
    let digits = all_digits.trim_end_matches('0');
    if digits.is_empty() {
        return if negative { "-0.0" } else { "0.0" }.to_owned();
    }
    let digit_count = i64::try_from(digits.len()).expect("digit count fits i64");
    let stripped = i64::try_from(all_digits.len() - digits.len()).expect("digit count fits i64");
    let point = digit_count + stripped - scale;
    let text = if REPR_FIXED_POINTS.contains(&point) {
        if point <= 0 {
            format!(
                "0.{}{digits}",
                "0".repeat(usize::try_from(-point).expect("point is not positive"))
            )
        } else if point >= digit_count {
            format!(
                "{digits}{}.0",
                "0".repeat(usize::try_from(point - digit_count).expect("point past digits"))
            )
        } else {
            let split = usize::try_from(point).expect("point is positive");
            format!("{}.{}", &digits[..split], &digits[split..])
        }
    } else {
        let mantissa = if digits.len() == 1 {
            digits.to_owned()
        } else {
            format!("{}.{}", &digits[..1], &digits[1..])
        };
        let exponent = point - 1;
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.abs())
    };
    if negative { format!("-{text}") } else { text }
}

pub fn decimal_str(number: &Number) -> String {
    let (coefficient, scale) = number.value.as_bigint_and_exponent();
    let sign = if number.is_sign_negative() { "-" } else { "" };
    let digits = coefficient.magnitude().to_string();
    let digit_count = i64::try_from(digits.len()).expect("digit count fits i64");
    let exponent = -scale;
    let adjusted = exponent + digit_count - 1;
    let body = if exponent <= 0 && adjusted >= -6 {
        let point = digit_count + exponent;
        if exponent == 0 {
            digits
        } else if point > 0 {
            let split = usize::try_from(point).expect("point is positive");
            format!("{}.{}", &digits[..split], &digits[split..])
        } else {
            format!(
                "0.{}{digits}",
                "0".repeat(usize::try_from(-point).expect("point is not positive"))
            )
        }
    } else {
        let mantissa = if digits.len() == 1 {
            digits.clone()
        } else {
            format!("{}.{}", &digits[..1], &digits[1..])
        };
        let exponent_sign = if adjusted < 0 { '-' } else { '+' };
        format!("{mantissa}E{exponent_sign}{}", adjusted.abs())
    };
    format!("{sign}{body}")
}

pub fn format_whole(value: &Number) -> String {
    if value.value.is_integer() {
        value.value.with_scale(0).to_string()
    } else {
        format_number(value)
    }
}
