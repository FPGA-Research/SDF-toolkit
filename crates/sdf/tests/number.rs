use rstest::rstest;
use sdf::Number;
use sdf::number::{decimal_str, format_number, format_whole};
use std::str::FromStr;

#[rstest]
#[case("-0.0", "0.0")]
#[case("0.30", "0.3")]
fn equality_follows_python_decimal(#[case] left: &str, #[case] right: &str) {
    assert_eq!(Number::from_str(left).unwrap(), Number::from_str(right).unwrap());
}

#[rstest]
#[case(Number::from(120_i32), "120")]
#[case(Number::from(-7_i64), "-7")]
#[case(Number::from(0_u32), "0")]
#[case(Number::from(u64::MAX), "18446744073709551615")]
fn an_integer_converts_exactly(#[case] number: Number, #[case] expected: &str) {
    assert_eq!(decimal_str(&number), expected);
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
