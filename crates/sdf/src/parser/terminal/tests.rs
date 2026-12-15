use super::*;
use rstest::rstest;

#[rstest]
#[case("a[3:0]x y", 7)]
#[case("u\\(1\\) ", 6)]
#[case("a\\ b", 1)]
#[case("1ns)", 3)]
#[case("-1", 0)]
fn string_len_covers_one_identifier(#[case] text: &str, #[case] len: usize) {
    assert_eq!(string_len(text), len);
}

#[rstest]
#[case("1ns", 1, 1)]
#[case("1.", 2, 1)]
#[case(".5", 2, 0)]
#[case("-1.5e-3x", 7, 7)]
#[case("1e", 1, 1)]
#[case("+.5", 3, 0)]
fn number_lengths_stop_at_the_number(#[case] text: &str, #[case] float: usize, #[case] eqnumber: usize) {
    assert_eq!((float_len(text), eqnumber_len(text)), (float, eqnumber));
}

#[rstest]
#[case("DELAY", TermSet::all(), Terminal::Delay, 5)]
#[case("DELAYX", TermSet::all(), Terminal::String, 6)]
#[case("IOPATHx", TermSet::of(&[Terminal::Iopath]), Terminal::Iopath, 6)]
#[case("1ns", TermSet::all(), Terminal::Eqnumber, 1)]
#[case("1ns", TermSet::of(&[Terminal::Float, Terminal::String]), Terminal::Float, 1)]
#[case("/", TermSet::OPERATOR, Terminal::Slash, 1)]
#[case("/b", TermSet::OPERATOR, Terminal::String, 2)]
#[case("&&", TermSet::OPERAND, Terminal::BitAnd, 1)]
#[case("  // c\n x", TermSet::of(&[Terminal::String]), Terminal::String, 1)]
fn scan_picks_the_first_allowed_terminal(
    #[case] text: &str,
    #[case] allowed: TermSet,
    #[case] terminal: Terminal,
    #[case] len: usize,
) {
    let scanned = scan(text, 0, allowed).unwrap();
    assert_eq!((scanned.terminal, scanned.len), (terminal, len));
}
