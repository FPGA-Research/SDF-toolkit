use rstest::rstest;
use sdf::number::decimal_str;
use sdf::values::require_non_negative;
use sdf::{
    Corner, DelayArithmeticError, DelayValues, Delval, EdgeSelect, Number, PulseLimits, TimeUnit, Timescale,
    TimescaleValue, Transition, Values,
};
use std::str::FromStr;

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
    let found = delay.scalar(Corner::Max, edge).map(decimal_str);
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
