use rstest::rstest;
use sdf::Divider;
use sdf::identifiers::{sdf_escape, sdf_unescape, split_path};

#[rstest]
#[case(r"u_inv\[0\]/A", "u_inv[0]/A")]
#[case("plain", "plain")]
fn unescape_drops_each_backslash(#[case] name: &str, #[case] expected: &str) {
    assert_eq!(sdf_unescape(name).unwrap(), expected);
}

#[rstest]
fn unescape_rejects_a_trailing_backslash() {
    assert_eq!(
        sdf_unescape("x\\").unwrap_err().0,
        "SDF name 'x\\' ends in a backslash that escapes nothing"
    );
}

#[rstest]
#[case("g[0].u_inv", r"g\[0\]\.u_inv")]
#[case("a_b9", "a_b9")]
#[case("é", r"\é")]
fn escape_marks_every_special_character(#[case] name: &str, #[case] expected: &str) {
    assert_eq!(sdf_escape(name), expected);
}

#[rstest]
#[case(r"top/u\/x/A", Divider::Slash, vec!["top", r"u\/x", "A"])]
#[case("a.b", Divider::Dot, vec!["a", "b"])]
#[case("", Divider::Dot, vec![""])]
fn split_path_keeps_escaped_dividers(#[case] path: &str, #[case] divider: Divider, #[case] expected: Vec<&str>) {
    assert_eq!(split_path(path, divider), expected);
}
