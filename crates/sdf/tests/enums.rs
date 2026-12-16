use rstest::rstest;
use sdf::{EdgeType, EntryType, TimeUnit};
use std::str::FromStr;

#[rstest]
#[case("IOPATH", EntryType::Iopath)]
#[case("Port", EntryType::Port)]
#[case("pathpulsepercent", EntryType::Pathpulsepercent)]
fn entry_type_lookup_ignores_case(#[case] text: &str, #[case] expected: EntryType) {
    assert_eq!(EntryType::from_str(text).unwrap(), expected);
}

#[rstest]
#[case("POSEDGE")]
#[case("NS")]
fn other_enums_are_case_sensitive(#[case] text: &str) {
    assert!(EdgeType::from_str(text).is_err());
    assert!(TimeUnit::from_str(text).is_err());
}

#[rstest]
#[case(EdgeType::E0Z, "0z")]
#[case(EdgeType::Posedge, "posedge")]
fn edge_type_writes_sdf_spelling(#[case] edge: EdgeType, #[case] text: &str) {
    assert_eq!(edge.to_string(), text);
}
