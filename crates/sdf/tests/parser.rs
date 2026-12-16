use rstest::rstest;
use sdf::{CellTypeCase, ParseError, ParseOptions, SdfStandard, emit_sdf, parse_sdf};
use std::path::PathBuf;

const IEEE: ParseOptions = ParseOptions {
    standard: None,
    loose_cond: false,
};
const OVI: ParseOptions = ParseOptions {
    standard: Some(SdfStandard::Ovi30),
    loose_cond: false,
};

fn cell(body: &str) -> String {
    format!("(DELAYFILE (CELL (CELLTYPE \"c\") (INSTANCE u) {body}))")
}

fn emitted(text: &str) -> String {
    emit_sdf(&parse_sdf(text, &IEEE).unwrap(), CellTypeCase::AsWritten)
}

#[rstest]
#[case("THIS IS NOT VALID SDF", 1, 1, &["LPAR"])]
#[case("", 1, 1, &["LPAR"])]
#[case("(DELAYFILE\n  (DESIGN 3)", 2, 11, &["QSTRING", "RPAR"])]
#[case("(DELAYFILE (DESIGN)", 1, 19, &["LPAR", "RPAR"])]
#[case("(DELAYFILE) (", 1, 13, &["<END-OF-FILE>"])]
#[case("(DELAYFILE (CELL (CELLTYPE \"T\") (INSTANCEu1)))", 1, 34, &["INSTANCE"])]
#[case("(DELAYFILE (CELL (CELLTYPE \"T\") (INSTANCE u1/)))", 1, 45, &["RPAR"])]
fn syntax_error_names_position_and_expected_terminals(
    #[case] text: &str,
    #[case] line: usize,
    #[case] column: usize,
    #[case] expected: &[&str],
) {
    let Err(ParseError::Syntax(error)) = parse_sdf(text, &IEEE) else {
        panic!("{text:?} parses without a syntax error");
    };
    assert_eq!((error.line, error.column), (line, column));
    assert_eq!(error.expected.iter().map(String::as_str).collect::<Vec<_>>(), expected);
}

#[test]
fn syntax_error_message_shows_the_line_and_a_caret() {
    let error = parse_sdf("(DELAYFILE\n  (DESIGN 3)", &IEEE).unwrap_err();
    assert_eq!(
        error.to_string(),
        "SDF parsing failed at 2:11 - found '3', expected one of ['QSTRING', 'RPAR']\n  |\n2 |   (DESIGN 3)\n  |           ^"
    );
}

#[rstest]
fn golden_files_round_trip(#[files("../../tests/data/*.sdf")] path: PathBuf) {
    let text = std::fs::read_to_string(&path).unwrap();
    let golden = path.parent().unwrap().join("golden").join(path.file_name().unwrap());
    let file = parse_sdf(&text, &IEEE).unwrap();
    assert_eq!(
        emit_sdf(&file, CellTypeCase::AsWritten),
        std::fs::read_to_string(golden).unwrap()
    );
}

#[test]
fn negative_zero_keeps_its_sign() {
    let text = cell("(DELAY (ABSOLUTE (IOPATH a b (-0.0:-0.0:-0.0))))");
    assert!(emitted(&text).contains("(IOPATH a b (-0.0:-0.0:-0.0))"));
}

#[rstest]
#[case("(DELAYFILE (SDFVERSION \"3.0\") (DIVIDER /) (VOLTAGE 1.1::1.3) (TIMESCALE 100 ps))".to_owned(), "(TIMESCALE 100ps)")]
#[case(
    cell("(DELAY (ABSOLUTE (IOPATH (posedge CK) Q (RETAIN (1)) (1:2:3) ((4) (5)))))"),
    "(IOPATH (posedge CK) Q (RETAIN (1.0:1.0:1.0)) (1.0:2.0:3.0)((4.0:4.0:4.0) (5.0:5.0:5.0)))"
)]
#[case(
    cell("(DELAY (INCREMENT (COND \"en\" a==1'b1 (IOPATH a b (1))) (CONDELSE (IOPATH a b (2)))))"),
    "(COND \"en\" (a == 1'b1)"
)]
#[case(
    cell("(DELAY (ABSOLUTE (INTERCONNECT a/b c.d (2)) (DEVICE (3))))"),
    "(INTERCONNECT a/b c.d (2.0:2.0:2.0))"
)]
#[case(
    cell("(DELAY (PATHPULSEPERCENT a b (25) (35)))"),
    "(PATHPULSEPERCENT a b (25.0:25.0:25.0) (35.0:35.0:35.0))"
)]
#[case(
    cell("(TIMINGCHECK (SETUPHOLD d (posedge ck) (1) (2) (SCOND en) (CCOND !en)))"),
    "(SETUPHOLD d (posedge ck) (1.0:1.0:1.0) (2.0:2.0:2.0) (SCOND en) (CCOND ! en))"
)]
#[case(
    cell("(TIMINGCHECK (WIDTH (COND rst (negedge ck)) (3)))"),
    "(WIDTH (COND rst (negedge ck)) (3.0:3.0:3.0))"
)]
#[case(
    cell("(TIMINGENV (WAVEFORM clk 10 (posedge 0 1) (negedge 5)))"),
    "(WAVEFORM clk 10.0 (posedge 0.0 1.0) (negedge 5.0))"
)]
#[case(cell("(TIMINGENV (SUM (a b) (c d) (1)))"), "(SUM (a b) (c d) (1.0:1.0:1.0))")]
#[case(cell("(LABEL (ABSOLUTE (COND (1)) (SCOND (2))))"), "(SCOND (2.0:2.0:2.0))")]
#[case(
    cell("(DELAY (ABSOLUTE (IOPATH/* c */a/* c */b (1/* c */))))"),
    "(IOPATH a b (1.0:1.0:1.0))"
)]
#[case(cell("(DELAY (ABSOLUTE (COND a +1'b1 (IOPATH a b (1)))))"), "(COND (a + 1'b1)")]
#[case(cell("(DELAY (ABSOLUTE (COND a/ b (IOPATH a b (1)))))"), "(COND (a / b)")]
#[case(cell("(DELAY (ABSOLUTE (COND 1a (IOPATH a b (1)))))"), "(COND (1a)")]
fn construct_parses_and_emits(#[case] text: String, #[case] line: &str) {
    let out = emitted(&text);
    assert!(
        out.lines().any(|emitted_line| emitted_line.trim() == line),
        "{line} is not in\n{out}"
    );
}

#[rstest]
#[case(
    IEEE,
    cell("(DELAY (ABSOLUTE (IOPATH a b (RETAIN (1) (2) (3) (4)) (1))))"),
    "At 1:76, RETAIN takes 1 to 3 delvals under IEEE 1497 (SDF 4.0), got 4. Pass --standard ovi-3.0 (standard=SDFStandard.OVI_3_0) to read it."
)]
#[case(
    OVI,
    "(DELAYFILE (DESIGN \"a\\\"b\"))".to_owned(),
    "At 1:20, an escaped double quote \\\" in a QSTRING is not part of OVI SDF 3.0. Pass --standard ieee-1497 (standard=SDFStandard.IEEE_1497) to read it."
)]
#[case(
    IEEE,
    cell("(DELAY (ABSOLUTE (COND a (IOPATH a b (1)) (PORT c (1)))))"),
    "At 1:64, COND wraps IOPATH PORT, but OVI SDF 3.0 and IEEE 1497 both let it wrap one IOPATH. Pass --loose-cond (loose_cond=True) to read it."
)]
#[case(
    OVI,
    "(DELAYFILE (TIMESCALE 1 fs))".to_owned(),
    "At 1:25, TIMESCALE unit fs is not part of OVI SDF 3.0. Pass --standard ieee-1497 (standard=SDFStandard.IEEE_1497) to read it."
)]
#[case(
    OVI,
    cell("(TIMINGCHECK (BIDIRECTSKEW a b (1) (2)))"),
    "At 1:60, BIDIRECTSKEW is not part of OVI SDF 3.0. Pass --standard ieee-1497 (standard=SDFStandard.IEEE_1497) to read it."
)]
fn standard_violation_names_its_switch(#[case] options: ParseOptions, #[case] text: String, #[case] message: &str) {
    let Err(ParseError::StandardViolation(error)) = parse_sdf(&text, &options) else {
        panic!("{text:?} parses without a standard violation");
    };
    assert_eq!(error.message, message);
}

#[test]
fn loose_cond_reads_a_cond_over_many_entries() {
    let options = ParseOptions {
        standard: None,
        loose_cond: true,
    };
    let text = cell("(DELAY (ABSOLUTE (COND a (IOPATH a b (1)) (PORT c (1)))))");
    assert!(parse_sdf(&text, &options).is_ok());
}

#[rstest]
#[case(
    IEEE,
    "(DELAYFILE\n  (INCLUDE \"other.sdf\"))".to_owned(),
    ParseError::UnsupportedConstruct(sdf::PositionedError {
        line: 2,
        column: 12,
        message: "INCLUDE \"other.sdf\" at 2:12 is not supported: OVI dropped INCLUDE after SDF 1.0. Paste the included file in its place.".to_owned(),
    })
)]
#[case(
    OVI,
    "(DELAYFILE (SDFVERSION \"4.0\"))".to_owned(),
    ParseError::StandardMismatch("SDFVERSION \"4.0\" at 1:24 names IEEE 1497 (SDF 4.0), but the parse asked for OVI SDF 3.0. Pass --standard ieee-1497 (standard=SDFStandard.IEEE_1497), or name no standard to apply the IEEE 1497 rules without this check.".to_owned())
)]
#[case(
    IEEE,
    "(DELAYFILE (TIMESCALE 1e-3ns))".to_owned(),
    ParseError::Model(sdf::ModelError("Invalid SDF timescale '1e-3ns'".to_owned()))
)]
#[case(
    IEEE,
    cell("(DELAY (ABSOLUTE (IOPATH a b (1) (2) (3) (4) (5) (6) (7) (8) (9) (10) (11) (12) (13))))"),
    ParseError::Model(sdf::ModelError("An SDF delay takes (1, 2, 3, 6, 12) rvalues, got 13. Build it with DelayValues.padded to fill a 4- to 11-rvalue list with trailing empty rvalues.".to_owned()))
)]
#[case(
    IEEE,
    cell("(TIMINGENV (PATHCONSTRAINT a (01 c) (1) (2)))"),
    ParseError::Value("PATHCONSTRAINT port (01 c) takes no edge".to_owned())
)]
fn rule_error_keeps_class_and_message(#[case] options: ParseOptions, #[case] text: String, #[case] error: ParseError) {
    assert_eq!(parse_sdf(&text, &options).unwrap_err(), error);
}
