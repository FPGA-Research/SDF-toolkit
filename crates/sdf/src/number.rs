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

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("-0.0", "0.0")]
    #[case("0.30", "0.3")]
    fn equality_follows_python_decimal(#[case] left: &str, #[case] right: &str) {
        assert_eq!(Number::from_str(left).unwrap(), Number::from_str(right).unwrap());
    }

    #[rstest]
    #[case("0.050", "0.05")]
    #[case("3", "3.0")]
    #[case("1E-5", "1e-05")]
    #[case("0.12345678901234567890", "0.1234567890123456789")]
    #[case("0.00", "0.0")]
    #[case("-0.0", "-0.0")]
    #[case("-0.000", "-0.0")]
    #[case("-2.50", "-2.5")]
    #[case("0.001", "0.001")]
    #[case("0.0001", "0.0001")]
    #[case("0.00001", "1e-05")]
    #[case("1E16", "1e+16")]
    #[case("1234567890123456", "1234567890123456.0")]
    #[case("12345678901234567", "1.2345678901234567e+16")]
    #[case("118.382", "118.382")]
    #[case("100", "100.0")]
    fn format_number_matches_python_float_repr(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(format_number(&Number::from_str(text).unwrap()), expected);
    }

    #[rstest]
    #[case("0.30", "0.30")]
    #[case("1E-15", "1E-15")]
    #[case("1E+1", "1E+1")]
    #[case("0.0000001", "1E-7")]
    #[case("0.000001", "0.000001")]
    #[case("-12.5", "-12.5")]
    #[case("0", "0")]
    #[case("0.00", "0.00")]
    #[case("-0.0", "-0.0")]
    #[case("-0E+2", "-0E+2")]
    #[case("100", "100")]
    fn decimal_str_matches_python_str(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(decimal_str(&Number::from_str(text).unwrap()), expected);
    }

    fn n(text: &str) -> Number {
        Number::from_str(text).unwrap()
    }

    #[rstest]
    #[case("0.10", "0.2", "0.30")]
    #[case("-0", "-0", "-0")]
    #[case("-0", "0", "0")]
    #[case("1.0", "-1.00", "0.00")]
    #[case("1E+1", "1", "11")]
    #[case("1234567890123456789012345678", "0.5", "1234567890123456789012345678")]
    #[case("1234567890123456789012345677", "0.5", "1234567890123456789012345678")]
    #[case("9999999999999999999999999999", "1", "1.000000000000000000000000000E+28")]
    #[case("1", "1E-30", "1.000000000000000000000000000")]
    #[case("6.5333447E+25", "0E-16", "65333447000000000000000000.00")]
    #[case("0.0", "-0E-28", "0E-28")]
    #[case("-0E+1", "-2.3E+29", "-2.300000000000000000000000000E+29")]
    fn add_matches_python_default_context(#[case] a: &str, #[case] b: &str, #[case] expected: &str) {
        assert_eq!(decimal_str(&n(a).add(&n(b))), expected);
    }

    #[rstest]
    #[case("-0", "0", "-0")]
    #[case("0", "-0", "0")]
    #[case("-1", "-1", "0")]
    #[case("0.3", "0.1", "0.2")]
    fn sub_matches_python_default_context(#[case] a: &str, #[case] b: &str, #[case] expected: &str) {
        assert_eq!(decimal_str(&n(a).sub(&n(b))), expected);
    }

    #[rstest]
    #[case("-1", "0", "-0")]
    #[case("-0", "-3", "0")]
    #[case("1.5", "2", "3.0")]
    #[case("1.0", "1.0", "1.00")]
    #[case("1.0", "-0", "-0.0")]
    #[case("1E+1", "1.0", "10")]
    #[case("1.1111111111111111", "1.1111111111111111", "1.234567901234567876543209877")]
    fn mul_matches_python_default_context(#[case] a: &str, #[case] b: &str, #[case] expected: &str) {
        assert_eq!(decimal_str(&n(a).mul(&n(b))), expected);
    }

    #[rstest]
    #[case("0", "0", "0")]
    #[case("-0", "0", "0")]
    #[case("1.50", "-1.50", "1.50")]
    #[case(
        "12345678901234567890123456789",
        "-1.234567890123456789012345679E+28",
        "1.234567890123456789012345679E+28"
    )]
    fn neg_and_abs_match_python_default_context(#[case] text: &str, #[case] negated: &str, #[case] absolute: &str) {
        assert_eq!(decimal_str(&n(text).neg()), negated);
        assert_eq!(decimal_str(&n(text).abs()), absolute);
    }

    #[rstest]
    #[case("1.000", "1")]
    #[case("1.800", "1.8")]
    #[case("-3", "-3")]
    #[case("-0.0", "0")]
    fn format_whole_drops_a_zero_fraction(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(format_whole(&Number::from_str(text).unwrap()), expected);
    }
}
