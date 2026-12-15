mod lexer;
mod lower;
mod report;
mod terminal;

lalrpop_util::lalrpop_mod!(
    #[allow(unused_imports)]
    grammar,
    "/parser/grammar.rs"
);

use crate::error::ModelError;
use crate::file::SdfFile;
use lexer::{Lexer, Overrides};
use std::collections::BTreeSet;

/// An SDF standard a parse can hold a file to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SdfStandard {
    Ovi30,
    Ieee1497,
}

const VERSION_STRINGS: [&str; 5] = ["1.0", "2.0", "2.1", "3.0", "4.0"];

impl SdfStandard {
    pub const fn full_name(self) -> &'static str {
        match self {
            Self::Ovi30 => "OVI SDF 3.0",
            Self::Ieee1497 => "IEEE 1497 (SDF 4.0)",
        }
    }

    pub const fn version(self) -> &'static str {
        match self {
            Self::Ovi30 => "3.0",
            Self::Ieee1497 => "4.0",
        }
    }

    pub const fn cli_name(self) -> &'static str {
        match self {
            Self::Ovi30 => "ovi-3.0",
            Self::Ieee1497 => "ieee-1497",
        }
    }

    pub const fn python_name(self) -> &'static str {
        match self {
            Self::Ovi30 => "OVI_3_0",
            Self::Ieee1497 => "IEEE_1497",
        }
    }

    pub const fn other(self) -> Self {
        match self {
            Self::Ovi30 => Self::Ieee1497,
            Self::Ieee1497 => Self::Ovi30,
        }
    }

    /// The standard an SDFVERSION string names, read from its first listed version substring.
    pub fn declared_by(sdfversion: &str) -> Option<Self> {
        let first = VERSION_STRINGS
            .iter()
            .filter_map(|version| sdfversion.find(version).map(|index| (index, *version)))
            .min()?;
        [Self::Ovi30, Self::Ieee1497]
            .into_iter()
            .find(|standard| standard.version() == first.1)
    }

    fn switch(self) -> String {
        format!(
            "--standard {} (standard=SDFStandard.{})",
            self.cli_name(),
            self.python_name()
        )
    }
}

/// The rules one parse holds the text to; no standard applies the IEEE 1497 rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParseOptions {
    pub standard: Option<SdfStandard>,
    pub loose_cond: bool,
}

impl ParseOptions {
    pub fn rules(&self) -> SdfStandard {
        self.standard.unwrap_or(SdfStandard::Ieee1497)
    }
}

/// A syntax error at a 1-based line and column, with the names of the terminals expected there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub line: usize,
    pub column: usize,
    pub expected: BTreeSet<String>,
    pub message: String,
}

/// An error a rule raises at the 1-based line and column of the token it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PositionedError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// Why a parse failed; each variant names the Python exception class it maps to.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// `SDFParseError`
    #[error("{}", .0.message)]
    Syntax(SyntaxError),
    /// `UnsupportedConstructError`
    #[error("{}", .0.message)]
    UnsupportedConstruct(PositionedError),
    /// `StandardViolationError`
    #[error("{}", .0.message)]
    StandardViolation(PositionedError),
    /// `StandardMismatchError`
    #[error("{0}")]
    StandardMismatch(String),
    /// `SDFModelError`
    #[error("{0}")]
    Model(ModelError),
    /// `ValueError`
    #[error("{0}")]
    Value(String),
}

/// Parse a whole SDF file.
pub fn parse_sdf(text: &str, options: &ParseOptions) -> Result<SdfFile, ParseError> {
    let parser = grammar::SdfFileParser::new();
    let mut overrides = Overrides::default();
    loop {
        let mut lexer = Lexer::new(text, options, &overrides);
        let error = match parser.parse(options, &mut lexer) {
            Ok(file) => return Ok(file),
            Err(error) => error,
        };
        let state = report::LexerState {
            last_start: lexer.last_start,
            last_context: lexer.last_context,
        };
        match report::diagnose(text, &overrides, &state, error) {
            report::Diagnosis::Relex(scanned) => {
                assert!(overrides.insert(scanned), "a relex repeats at byte {}", scanned.start);
            }
            report::Diagnosis::Fail(error) => return Err(error),
        }
    }
}
