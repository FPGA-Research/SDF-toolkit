use super::ParseOptions;
use super::SdfStandard;
use super::lower::Failure;
use super::terminal::{self, Scanned, TermSet, Terminal};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tok<'a> {
    LPar,
    RPar,
    Colon,
    Asterisk,
    Dot,
    Slash,
    QString(&'a str),
    Kw(Terminal, &'a str),
    Op(Terminal, &'a str),
    Word(&'a str),
    NumWord(&'a str),
    UNum(&'a str),
    Num(&'a str),
    EdgeNum(&'a str),
    EdgeNumWord(&'a str),
    EdgeWord(&'a str),
    EqNum(&'a str),
    Scalar(&'a str),
    Invalid,
    End,
}

impl Tok<'_> {
    const fn is_atom(self) -> bool {
        matches!(
            self,
            Self::EqNum(_)
                | Self::Scalar(_)
                | Self::Kw(..)
                | Self::Word(_)
                | Self::NumWord(_)
                | Self::UNum(_)
                | Self::Num(_)
                | Self::EdgeNum(_)
                | Self::EdgeNumWord(_)
                | Self::EdgeWord(_)
                | Self::Dot
                | Self::Slash
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Normal,
    AfterTimescale,
    Operand(usize),
    Operator(usize),
}

#[derive(Clone, Copy, Debug, Default)]
struct Frame<'a> {
    first: Option<Tok<'a>>,
    second: Option<Tok<'a>>,
}

impl<'a> Frame<'a> {
    fn record(&mut self, tok: Tok<'a>) {
        if self.first.is_none() {
            self.first = Some(tok);
        } else if self.second.is_none() {
            self.second = Some(tok);
        }
    }

    fn head(self) -> Option<Terminal> {
        match self.first {
            Some(Tok::Kw(keyword, _)) => Some(keyword),
            _ => None,
        }
    }
}

const TIMING_CHECKS: TermSet = TermSet::of(&[
    Terminal::Setup,
    Terminal::Hold,
    Terminal::Setuphold,
    Terminal::Recovery,
    Terminal::Removal,
    Terminal::Recrem,
    Terminal::Skew,
    Terminal::Bidirectskew,
    Terminal::Width,
    Terminal::Period,
    Terminal::Nochange,
]);

#[derive(Debug, Default)]
pub(crate) struct Overrides(HashMap<usize, Scanned>);

impl Overrides {
    pub(crate) fn insert(&mut self, scanned: Scanned) -> bool {
        self.0.insert(scanned.start, scanned).is_none()
    }

    pub(crate) fn contains(&self, at: usize) -> bool {
        self.0.contains_key(&at)
    }
}

pub(crate) type Spanned<'a> = (usize, Tok<'a>, usize);

pub(crate) struct Lexer<'a> {
    text: &'a str,
    options: &'a ParseOptions,
    overrides: &'a Overrides,
    pos: usize,
    mode: Mode,
    after_lpar: bool,
    escaped_quote_at: Option<usize>,
    entered_equation: bool,
    ended: bool,
    frames: Vec<Frame<'a>>,
    closed: Option<TermSet>,
    pub(crate) last_start: Option<usize>,
    pub(crate) last_context: Option<TermSet>,
}

fn word<'a>(lexeme: &'a str) -> Tok<'a> {
    let float = terminal::float_len(lexeme);
    if float == lexeme.len() {
        return match lexeme {
            "01" | "10" => Tok::EdgeNum(lexeme),
            _ => Tok::UNum(lexeme),
        };
    }
    if let Some(keyword) = Terminal::keyword(lexeme) {
        return Tok::Kw(keyword, lexeme);
    }
    match lexeme {
        "." => Tok::Dot,
        "/" => Tok::Slash,
        "0z" | "1z" => Tok::EdgeNumWord(lexeme),
        "z1" | "z0" => Tok::EdgeWord(lexeme),
        _ if float > 0 => Tok::NumWord(lexeme),
        _ => Tok::Word(lexeme),
    }
}

fn number(lexeme: &str) -> Tok<'_> {
    if terminal::string_len(lexeme) == lexeme.len() {
        word(lexeme)
    } else {
        Tok::Num(lexeme)
    }
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(text: &'a str, options: &'a ParseOptions, overrides: &'a Overrides) -> Self {
        Self {
            text,
            options,
            overrides,
            pos: 0,
            mode: Mode::Normal,
            after_lpar: false,
            escaped_quote_at: None,
            entered_equation: false,
            ended: false,
            frames: Vec::new(),
            closed: None,
            last_start: None,
            last_context: None,
        }
    }

    fn token_at(&self, start: usize) -> (Tok<'a>, usize) {
        let rest = &self.text[start..];
        if let Some(scanned) = self.overrides.0.get(&start) {
            return (self.relexed(*scanned), scanned.len);
        }
        let lexed = match self.mode {
            Mode::Normal => None,
            Mode::AfterTimescale => Some(terminal::float_len(rest))
                .filter(|len| *len > 0)
                .map(|len| (number(&rest[..len]), len)),
            Mode::Operand(_) => Self::operand(rest),
            Mode::Operator(_) => Self::operator(rest),
        };
        lexed.unwrap_or_else(|| Self::normal(rest))
    }

    fn relexed(&self, scanned: Scanned) -> Tok<'a> {
        let lexeme = &self.text[scanned.start..scanned.start + scanned.len];
        match scanned.terminal {
            Terminal::Lpar => Tok::LPar,
            Terminal::Rpar => Tok::RPar,
            Terminal::Colon => Tok::Colon,
            Terminal::Asterisk => Tok::Asterisk,
            Terminal::Dot => Tok::Dot,
            Terminal::Slash if matches!(self.mode, Mode::Operator(_)) => Tok::Op(Terminal::Slash, lexeme),
            Terminal::Slash => Tok::Slash,
            Terminal::Qstring => Tok::QString(lexeme),
            Terminal::String | Terminal::EdgeTransition => word(lexeme),
            Terminal::Float => number(lexeme),
            Terminal::Eqnumber => Tok::EqNum(lexeme),
            Terminal::ScalarConstant => Tok::Scalar(lexeme),
            other if TermSet::BINARY.contains(other) || TermSet::UNARY.contains(other) => Tok::Op(other, lexeme),
            other => Tok::Kw(other, lexeme),
        }
    }

    fn normal(rest: &'a str) -> (Tok<'a>, usize) {
        match rest.as_bytes()[0] {
            b'(' => return (Tok::LPar, 1),
            b')' => return (Tok::RPar, 1),
            b':' => return (Tok::Colon, 1),
            b'*' => return (Tok::Asterisk, 1),
            b'"' => {
                let len = terminal::qstring_len(rest);
                return if len > 0 {
                    (Tok::QString(&rest[..len]), len)
                } else {
                    (Tok::Invalid, 1)
                };
            }
            _ => {}
        }
        let string = terminal::string_len(rest);
        let float = terminal::float_len(rest);
        if float > string {
            (Tok::Num(&rest[..float]), float)
        } else if string > 0 {
            (word(&rest[..string]), string)
        } else {
            Self::operator_in(rest, TermSet::BINARY | TermSet::UNARY).unwrap_or((Tok::Invalid, 1))
        }
    }

    fn operator_in(rest: &'a str, set: TermSet) -> Option<(Tok<'a>, usize)> {
        Terminal::ALL
            .iter()
            .copied()
            .filter(|t| set.contains(*t))
            .find_map(|t| Some(t.match_len(rest)).filter(|len| *len > 0).map(|len| (t, len)))
            .map(|(t, len)| match t {
                Terminal::Asterisk => (Tok::Asterisk, len),
                _ => (Tok::Op(t, &rest[..len]), len),
            })
    }

    fn operand(rest: &'a str) -> Option<(Tok<'a>, usize)> {
        match rest.as_bytes()[0] {
            b'(' => return Some((Tok::LPar, 1)),
            b'"' => return None,
            _ => {}
        }
        let scalar = terminal::scalar_constant_len(rest);
        if scalar > 0 {
            return Some((Tok::Scalar(&rest[..scalar]), scalar));
        }
        let eqnumber = terminal::eqnumber_len(rest);
        if eqnumber > 0 {
            return Some((Tok::EqNum(&rest[..eqnumber]), eqnumber));
        }
        let string = terminal::string_len(rest);
        if string > 0 {
            return Some((word(&rest[..string]), string));
        }
        Self::operator_in(rest, TermSet::UNARY)
    }

    fn operator(rest: &'a str) -> Option<(Tok<'a>, usize)> {
        match rest.as_bytes()[0] {
            b'(' => return Some((Tok::LPar, 1)),
            b')' => return Some((Tok::RPar, 1)),
            _ => {}
        }
        let string = terminal::string_len(rest);
        match &rest[..string] {
            "" => Self::operator_in(rest, TermSet::BINARY.without(Terminal::Slash)),
            "/" => Some((Tok::Op(Terminal::Slash, "/"), 1)),
            lexeme => Some((word(lexeme), string)),
        }
    }

    fn context(&self) -> Option<TermSet> {
        match self.mode {
            Mode::Normal => self.closed,
            Mode::AfterTimescale => Some(TermSet::of(&[Terminal::Float])),
            Mode::Operand(_) if self.entered_equation => Some(TermSet::OPERAND.with(Terminal::Qstring)),
            Mode::Operand(_) => Some(TermSet::OPERAND),
            Mode::Operator(_) => Some(TermSet::OPERATOR),
        }
    }

    fn enclosing_head(&self, depth: usize) -> Option<Terminal> {
        self.frames.iter().rev().nth(depth).and_then(|frame| frame.head())
    }

    fn takes_condition(&self) -> bool {
        match self.enclosing_head(1) {
            Some(head) if TIMING_CHECKS.contains(head) => true,
            Some(Terminal::Absolute | Terminal::Increment) => self.enclosing_head(2) == Some(Terminal::Delay),
            _ => false,
        }
    }

    fn closing(&self, frame: Frame<'a>) -> TermSet {
        let rvalue = TermSet::of(&[Terminal::Float, Terminal::Lpar, Terminal::Rpar]);
        let port_edge = rvalue.with(Terminal::String);
        match frame.first {
            Some(Tok::Kw(Terminal::Delayfile, _)) => TermSet::EMPTY,
            Some(Tok::Kw(Terminal::Celltype, _)) => TermSet::of(&[Terminal::Lpar]),
            Some(Tok::Kw(Terminal::Ccond | Terminal::Exception, _)) => TermSet::of(&[Terminal::Rpar]),
            Some(Tok::Kw(Terminal::Retain, _)) => TermSet::of(&[Terminal::Float, Terminal::Lpar]),
            Some(Tok::Kw(Terminal::Name, _)) => TermSet::of(&[Terminal::Lpar, Terminal::String]),
            Some(Tok::Kw(Terminal::Posedge | Terminal::Negedge, _))
                if self.enclosing_head(0) != Some(Terminal::Waveform) =>
            {
                port_edge
            }
            Some(Tok::Kw(Terminal::Cond, _))
                if self.enclosing_head(0).is_some_and(|head| TIMING_CHECKS.contains(head)) =>
            {
                TermSet::of(&[Terminal::Float, Terminal::Lpar, Terminal::String])
            }
            Some(
                Tok::Kw(..)
                | Tok::Word(_)
                | Tok::NumWord(_)
                | Tok::EdgeNumWord(_)
                | Tok::EdgeWord(_)
                | Tok::Dot
                | Tok::Slash,
            ) if matches!(self.enclosing_head(0), Some(Terminal::Sum | Terminal::Diff)) => {
                TermSet::of(&[Terminal::Float, Terminal::Lpar])
            }
            Some(Tok::Kw(..)) => TermSet::of(&[Terminal::Lpar, Terminal::Rpar]),
            Some(Tok::EdgeNum(_) | Tok::EdgeNumWord(_) | Tok::EdgeWord(_))
                if frame.second.is_some_and(Tok::is_atom) =>
            {
                port_edge
            }
            None | Some(Tok::LPar | Tok::Colon | Tok::Num(_) | Tok::UNum(_) | Tok::EdgeNum(_)) => rvalue,
            Some(_) => TermSet::of(&[Terminal::Lpar, Terminal::Rpar]),
        }
    }

    fn track(&mut self, tok: Tok<'a>) {
        self.closed = None;
        match tok {
            Tok::LPar => {
                if let Some(frame) = self.frames.last_mut() {
                    frame.record(tok);
                }
                self.frames.push(Frame::default());
            }
            Tok::RPar => {
                if let Some(frame) = self.frames.pop() {
                    self.closed = Some(self.closing(frame));
                }
            }
            _ => {
                if let Some(frame) = self.frames.last_mut() {
                    frame.record(tok);
                }
            }
        }
    }

    fn advance_mode(&mut self, tok: Tok<'a>) {
        self.track(tok);
        let entering = self.mode == Mode::Normal
            && self.after_lpar
            && matches!(tok, Tok::Kw(Terminal::Cond | Terminal::Scond | Terminal::Ccond, _))
            && self.takes_condition();
        self.entered_equation = entering;
        self.mode = match (self.mode, tok) {
            (Mode::Normal, _) if entering => Mode::Operand(0),
            (Mode::Normal, Tok::Kw(Terminal::Timescale, _)) => Mode::AfterTimescale,
            (Mode::Normal | Mode::AfterTimescale, _) => Mode::Normal,
            (Mode::Operand(depth), Tok::QString(_) | Tok::Op(..)) => Mode::Operand(depth),
            (Mode::Operand(depth), Tok::LPar) => Mode::Operand(depth + 1),
            (Mode::Operand(depth), t) if t.is_atom() => Mode::Operator(depth),
            (Mode::Operator(depth), Tok::Op(..) | Tok::Asterisk) => Mode::Operand(depth),
            (Mode::Operator(depth), Tok::RPar) if depth > 0 => Mode::Operator(depth - 1),
            _ => Mode::Normal,
        };
        self.after_lpar = tok == Tok::LPar;
    }

    fn escaped_quote(lexeme: &str) -> bool {
        let inner = &lexeme[1..lexeme.len() - 1];
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' && chars.next() == Some('"') {
                return true;
            }
        }
        false
    }

    fn escaped_quote_violation(&self, at: usize) -> Failure {
        Failure::outside_standard(
            self.options,
            at,
            "an escaped double quote \\\" in a QSTRING",
            SdfStandard::Ieee1497,
        )
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Result<Spanned<'a>, Failure>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(at) = self.escaped_quote_at.take() {
            self.pos = self.text.len();
            return Some(Err(self.escaped_quote_violation(at)));
        }
        let start = terminal::skip_ignored(self.text, self.pos);
        if start == self.text.len() {
            self.pos = start;
            if self.ended {
                return None;
            }
            self.ended = true;
            return Some(Ok((start, Tok::End, start)));
        }
        self.last_context = self.context();
        let (tok, len) = self.token_at(start);
        self.pos = start + len;
        self.last_start = Some(start);
        if let Tok::QString(lexeme) = tok
            && self.options.rules() != SdfStandard::Ieee1497
            && Self::escaped_quote(lexeme)
        {
            self.escaped_quote_at = Some(start);
        }
        self.advance_mode(tok);
        Some(Ok((start, tok, start + len)))
    }
}
