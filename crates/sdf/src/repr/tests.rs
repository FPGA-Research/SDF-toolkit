use super::*;
use rstest::rstest;

#[rstest]
#[case("a", "'a'")]
#[case("it's", "\"it's\"")]
#[case("'\"", "'\\'\"'")]
#[case("a\\b\n", "'a\\\\b\\n'")]
#[case("\u{7f}\u{a0}é", "'\\x7f\\xa0é'")]
#[case("\u{378}\u{e0001}", "'\\u0378\\U000e0001'")]
fn repr_matches_python(#[case] text: &str, #[case] expected: &str) {
    assert_eq!(python_repr(text), expected);
}
