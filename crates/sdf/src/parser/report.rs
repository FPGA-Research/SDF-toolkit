use super::lexer::{Overrides, Tok};
use super::lower::Failure;
use super::terminal::{self, Scanned, TermSet, Terminal};
use super::{ParseError, PositionedError, SyntaxError};
use crate::repr::python_repr;

type LalrpopError<'a> = lalrpop_util::ParseError<usize, Tok<'a>, Failure>;

pub(crate) enum Diagnosis {
    Relex(Scanned),
    Fail(ParseError),
}

enum Found {
    Token(Scanned),
    Char(char),
    End,
}

const CONTEXT_SPAN: usize = 40;
const TAB_SIZE: usize = 8;

pub(crate) struct LexerState {
    pub last_start: Option<usize>,
    pub last_context: Option<TermSet>,
}

pub(crate) fn diagnose(text: &str, overrides: &Overrides, lexer: &LexerState, error: LalrpopError<'_>) -> Diagnosis {
    let end_of_input =
        |expected: TermSet| Diagnosis::Fail(syntax(text, lexer.last_start.unwrap_or(0), &Found::End, expected));
    match error {
        LalrpopError::User {
            error: Failure::Unclosed,
        } => end_of_input(TermSet::of(&[Terminal::Lpar, Terminal::Rpar])),
        LalrpopError::User { error } => Diagnosis::Fail(failure(text, error)),
        LalrpopError::UnrecognizedToken {
            token: (_, Tok::End, _),
            expected,
        } => end_of_input(expected_terminals(&expected)),
        LalrpopError::UnrecognizedToken {
            token: (start, _, end),
            expected,
        } => {
            let parser_expected = expected_terminals(&expected);
            at_token(
                text,
                overrides,
                (start, end),
                lexer.last_context.unwrap_or(parser_expected),
                parser_expected,
            )
        }
        other => unreachable!("the SDF lexer ends every input with END, so lalrpop cannot report {other:?}"),
    }
}

fn at_token(
    text: &str,
    overrides: &Overrides,
    (start, end): (usize, usize),
    lexed_in: TermSet,
    parser_expected: TermSet,
) -> Diagnosis {
    match terminal::scan(text, start, lexed_in) {
        Some(scanned) if scanned.len == end - start || overrides.contains(scanned.start) => {
            Diagnosis::Fail(syntax(text, start, &Found::Token(scanned), parser_expected))
        }
        Some(scanned) => Diagnosis::Relex(scanned),
        None => {
            let found = terminal::scan(text, start, TermSet::all()).map_or_else(
                || Found::Char(text[start..].chars().next().expect("a token starts before the end")),
                Found::Token,
            );
            Diagnosis::Fail(syntax(text, start, &found, lexed_in))
        }
    }
}

fn expected_terminals(expected: &[String]) -> TermSet {
    let names: Vec<&str> = expected.iter().map(|name| name.trim_matches('"')).collect();
    let has = |name: &str| names.contains(&name);
    let identifier = has("Word");
    let mut set = TermSet::EMPTY;
    for name in &names {
        set = match *name {
            "Word" => set.with(Terminal::String),
            "Num" => set.with(Terminal::Float),
            "OP_SLASH" => set.with(Terminal::Slash),
            "END" => set,
            "UNum" | "NumWord" | "EdgeNum" | "EdgeNumWord" | "EdgeWord" => set,
            "DOT" | "SLASH" if identifier => set,
            other => match Terminal::from_name(other) {
                Some(keyword) if identifier && keyword.is_keyword() => set,
                Some(terminal) => set.with(terminal),
                None => unreachable!("grammar terminal {other} is not in the terminal table"),
            },
        };
    }
    if identifier && !has("UNum") {
        set = set.with(Terminal::Float);
    }
    if has("EdgeWord") && !identifier {
        set = set.with(Terminal::EdgeTransition);
    }
    if set.contains(Terminal::Eqnumber) {
        set = set | TermSet::OPERAND;
    }
    let binary_only = TermSet::of(&[
        Terminal::Modulo,
        Terminal::LogicAnd,
        Terminal::LogicOr,
        Terminal::Equal,
        Terminal::Nequal,
        Terminal::Caseequal,
        Terminal::Casenequal,
        Terminal::Leftshift,
        Terminal::Rightshift,
        Terminal::Gt,
        Terminal::Lt,
        Terminal::Gte,
        Terminal::Lte,
    ]);
    if set.intersects(binary_only) {
        set = set | TermSet::OPERATOR;
    }
    set
}

fn line_column(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = 1 + before.bytes().filter(|b| *b == b'\n').count();
    (line, 1 + before[line_start..].chars().count())
}

fn expanded_len(text: &str) -> usize {
    let mut len = 0;
    let mut column = 0;
    for c in text.chars() {
        match c {
            '\t' => {
                let width = TAB_SIZE - column % TAB_SIZE;
                len += width;
                column += width;
            }
            '\n' | '\r' => {
                len += 1;
                column = 0;
            }
            _ => {
                len += 1;
                column += 1;
            }
        }
    }
    len
}

fn context(text: &str, at: usize) -> String {
    let window_start = text[..at]
        .char_indices()
        .rev()
        .nth(CONTEXT_SPAN - 1)
        .map_or(0, |(i, _)| i);
    let before = text[window_start..at].rsplit('\n').next().unwrap_or_default();
    let window_end = text[at..]
        .char_indices()
        .nth(CONTEXT_SPAN)
        .map_or(text.len(), |(i, _)| at + i);
    let after = text[at..window_end].split('\n').next().unwrap_or_default();
    format!("{before}{after}\n{}^\n", " ".repeat(expanded_len(before)))
}

fn syntax(text: &str, at: usize, found: &Found, expected: TermSet) -> ParseError {
    let names: Vec<String> = if expected.is_empty() {
        vec!["<END-OF-FILE>".to_owned()]
    } else {
        let mut names: Vec<String> = expected.names().map(str::to_owned).collect();
        names.sort();
        names
    };
    let found = match found {
        Found::Token(scanned) => format!(
            "{} {}",
            scanned.terminal.name(),
            python_repr(&text[scanned.start..scanned.start + scanned.len])
        ),
        Found::Char(c) => python_repr(&c.to_string()),
        Found::End => "end of input".to_owned(),
    };
    let (line, column) = line_column(text, at);
    let listed = names
        .iter()
        .map(|name| python_repr(name))
        .collect::<Vec<_>>()
        .join(", ");
    let message = format!(
        "SDF parsing failed at {line}:{column} - found {found}, expected one of [{listed}]\n{}",
        context(text, at)
    );
    ParseError::Syntax(SyntaxError {
        line,
        column,
        expected: names.into_iter().collect(),
        message,
    })
}

fn failure(text: &str, failure: Failure) -> ParseError {
    let positioned = |at: usize, message: &dyn Fn(usize, usize) -> String| {
        let (line, column) = line_column(text, at);
        PositionedError {
            line,
            column,
            message: message(line, column),
        }
    };
    match failure {
        Failure::Violation { at, problem, switch } => ParseError::StandardViolation(positioned(at, &|line, column| {
            format!("At {line}:{column}, {problem}. Pass {switch} to read it.")
        })),
        Failure::Include { at, path } => ParseError::UnsupportedConstruct(positioned(at, &|line, column| {
            format!(
                "INCLUDE {path} at {line}:{column} is not supported: OVI dropped INCLUDE after SDF 1.0. Paste the \
                 included file in its place."
            )
        })),
        Failure::Mismatch {
            at,
            version,
            declared,
            asked,
        } => {
            let (line, column) = line_column(text, at);
            ParseError::StandardMismatch(format!(
                "SDFVERSION \"{version}\" at {line}:{column} names {}, but the parse asked for {}. Pass {}, or name no \
                 standard to apply the IEEE 1497 rules without this check.",
                declared.full_name(),
                asked.full_name(),
                declared.switch()
            ))
        }
        Failure::Model(error) => ParseError::Model(error),
        Failure::Value(message) => ParseError::Value(message),
        Failure::Unclosed => unreachable!("an unclosed file is reported as a syntax error"),
    }
}
