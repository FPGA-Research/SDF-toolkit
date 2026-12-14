use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::Sign;
use std::ops::Range;

pub type Number = BigDecimal;

const REPR_FIXED_POINTS: Range<i64> = -3..17;

pub fn format_number(value: &BigDecimal) -> String {
    let (coefficient, scale) = value.as_bigint_and_exponent();
    let negative = coefficient.sign() == Sign::Minus;
    let all_digits = coefficient.magnitude().to_string();
    let digits = all_digits.trim_end_matches('0');
    if digits.is_empty() {
        return "0.0".to_owned();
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

pub fn decimal_str(value: &BigDecimal) -> String {
    let (coefficient, scale) = value.as_bigint_and_exponent();
    let sign = if coefficient.sign() == Sign::Minus { "-" } else { "" };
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

pub fn format_whole(value: &BigDecimal) -> String {
    if value.is_integer() {
        value.with_scale(0).to_string()
    } else {
        format_number(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::str::FromStr;

    #[rstest]
    #[case("0.050", "0.05")]
    #[case("3", "3.0")]
    #[case("1E-5", "1e-05")]
    #[case("0.12345678901234567890", "0.1234567890123456789")]
    #[case("0.00", "0.0")]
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
        assert_eq!(format_number(&BigDecimal::from_str(text).unwrap()), expected);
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
    #[case("100", "100")]
    fn decimal_str_matches_python_str(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(decimal_str(&BigDecimal::from_str(text).unwrap()), expected);
    }

    #[rstest]
    #[case("1.000", "1")]
    #[case("1.800", "1.8")]
    #[case("-3", "-3")]
    fn format_whole_drops_a_zero_fraction(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(format_whole(&BigDecimal::from_str(text).unwrap()), expected);
    }
}
