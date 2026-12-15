use super::lower::Failure;
use super::{ParseError, PositionedError, SyntaxError};
use crate::repr::python_repr;
use annotate_snippets::{AnnotationKind, Group, Level, Renderer, Snippet};
use itertools::Itertools;
use lalrpop_util::lexer::Token;
use std::collections::BTreeSet;

type LalrpopError<'a> = lalrpop_util::ParseError<usize, Token<'a>, Failure>;

pub(crate) fn diagnose(text: &str, error: LalrpopError<'_>) -> ParseError {
    match error {
        LalrpopError::User { error } => failure(text, error),
        LalrpopError::UnrecognizedEof { location, expected } => {
            let last = text.floor_char_boundary(location.saturating_sub(1));
            syntax(text, last, "end of input", terminal_names(&expected))
        }
        LalrpopError::UnrecognizedToken {
            token: (start, Token(_, found), _),
            expected,
        } => syntax(text, start, &python_repr(found), terminal_names(&expected)),
        LalrpopError::ExtraToken {
            token: (start, Token(_, found), _),
        } => syntax(text, start, &python_repr(found), terminal_names(&[])),
        LalrpopError::InvalidToken { location } => {
            unreachable!("the SDF lexer has a token for every character, also the one at byte {location}")
        }
    }
}

/// The public names of the tokens the grammar takes, those any identifier covers left out.
fn terminal_names(expected: &[String]) -> BTreeSet<String> {
    if expected.is_empty() {
        return BTreeSet::from(["<END-OF-FILE>".to_owned()]);
    }
    let texts: Vec<&str> = expected.iter().map(|name| name.trim_matches('"')).collect();
    let identifier = texts.contains(&"Word");
    let names = texts.into_iter().filter_map(|text| match text {
        "Word" => Some("STRING".to_owned()),
        "SignedNum" => Some("FLOAT".to_owned()),
        "UNum" | "ExpNum" | "EdgeNum" | "NumWord" | "EdgeNumWord" | "SignedScalar" => None,
        "EdgeWord" if !identifier => Some("EDGE_TRANSITION".to_owned()),
        "QSTRING" | "SCALARCONSTANT" => Some(text.to_owned()),
        word if word.starts_with(|c: char| c.is_ascii_alphabetic()) => (!identifier).then(|| word.to_uppercase()),
        "." | "/" if identifier => None,
        symbol => Some(symbol_name(symbol).to_owned()),
    });
    names.collect()
}

fn symbol_name(symbol: &str) -> &'static str {
    match symbol {
        "(" => "LPAR",
        ")" => "RPAR",
        ":" => "COLON",
        "*" => "ASTERISK",
        "." => "DOT",
        "/" => "SLASH",
        "+" => "PLUS",
        "-" => "MINUS",
        "%" => "MODULO",
        "!" => "LOGIC_NOT",
        "~" => "BIT_NOT",
        "&&" => "LOGIC_AND",
        "&" => "BIT_AND",
        "~&" => "NAND",
        "||" => "LOGIC_OR",
        "|" => "BIT_OR",
        "~|" => "NOR",
        "^" => "XOR",
        "~^" => "XNOR",
        "==" => "EQUAL",
        "!=" => "NEQUAL",
        "===" => "CASEEQUAL",
        "!==" => "CASENEQUAL",
        "<<" => "LEFTSHIFT",
        ">>" => "RIGHTSHIFT",
        ">" => "GT",
        ">=" => "GTE",
        "<" => "LT",
        "<=" => "LTE",
        _ => unreachable!("grammar symbol {symbol} has no name"),
    }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_column(text: &str, at: usize) -> (usize, usize) {
    let line = 1 + text[..at].matches('\n').count();
    (line, 1 + text[line_start(text, at)..at].chars().count())
}

/// The line that holds the byte *at*, with its number and a caret under that byte.
fn context(text: &str, at: usize, number: usize) -> String {
    let start = line_start(text, at);
    let line = text[start..].lines().next().unwrap_or_default();
    let caret = AnnotationKind::Primary.span(at - start..at - start);
    let snippet = Snippet::source(line).line_start(number).annotation(caret);
    Renderer::plain().render(&[Group::with_level(Level::ERROR).element(snippet)])
}

fn syntax(text: &str, at: usize, found: &str, expected: BTreeSet<String>) -> ParseError {
    let (line, column) = line_column(text, at);
    let listed = expected.iter().map(|name| python_repr(name)).join(", ");
    let message = format!(
        "SDF parsing failed at {line}:{column} - found {found}, expected one of [{listed}]\n{}",
        context(text, at, line)
    );
    ParseError::Syntax(SyntaxError {
        line,
        column,
        expected,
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
                "INCLUDE \"{path}\" at {line}:{column} is not supported: OVI dropped INCLUDE after SDF 1.0. Paste the \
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
    }
}
