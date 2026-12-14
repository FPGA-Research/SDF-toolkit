use std::ops::BitOr;

enum Pattern {
    Text(&'static str),
    Matcher(fn(&str) -> usize),
}

macro_rules! terminals {
    ($($variant:ident = $name:literal => $pattern:expr,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum Terminal {
            $($variant,)*
        }

        impl Terminal {
            pub(crate) const ALL: &[Self] = &[$(Self::$variant,)*];

            pub(crate) const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            const fn pattern(self) -> Pattern {
                match self {
                    $(Self::$variant => $pattern,)*
                }
            }
        }
    };
}

terminals! {
    ScalarConstant = "SCALARCONSTANT" => Pattern::Matcher(scalar_constant_len),
    Eqnumber = "EQNUMBER" => Pattern::Matcher(eqnumber_len),
    Condelse = "CONDELSE" => Pattern::Matcher(condelse_len),
    Cond = "COND" => Pattern::Matcher(cond_len),
    Float = "FLOAT" => Pattern::Matcher(float_len),
    BlockComment = "BLOCK_COMMENT" => Pattern::Matcher(block_comment_len),
    Comment = "COMMENT" => Pattern::Matcher(comment_len),
    String = "STRING" => Pattern::Matcher(string_len),
    Qstring = "QSTRING" => Pattern::Matcher(qstring_len),
    Ws = "WS" => Pattern::Matcher(ws_len),
    Pathpulsepercent = "PATHPULSEPERCENT" => Pattern::Text("PATHPULSEPERCENT"),
    Periodconstraint = "PERIODCONSTRAINT" => Pattern::Text("PERIODCONSTRAINT"),
    Pathconstraint = "PATHCONSTRAINT" => Pattern::Text("PATHCONSTRAINT"),
    Skewconstraint = "SKEWCONSTRAINT" => Pattern::Text("SKEWCONSTRAINT"),
    Bidirectskew = "BIDIRECTSKEW" => Pattern::Text("BIDIRECTSKEW"),
    Interconnect = "INTERCONNECT" => Pattern::Text("INTERCONNECT"),
    Temperature = "TEMPERATURE" => Pattern::Text("TEMPERATURE"),
    Timingcheck = "TIMINGCHECK" => Pattern::Text("TIMINGCHECK"),
    Sdfversion = "SDFVERSION" => Pattern::Text("SDFVERSION"),
    Delayfile = "DELAYFILE" => Pattern::Text("DELAYFILE"),
    Departure = "DEPARTURE" => Pattern::Text("DEPARTURE"),
    Exception = "EXCEPTION" => Pattern::Text("EXCEPTION"),
    Increment = "INCREMENT" => Pattern::Text("INCREMENT"),
    Pathpulse = "PATHPULSE" => Pattern::Text("PATHPULSE"),
    Setuphold = "SETUPHOLD" => Pattern::Text("SETUPHOLD"),
    Timescale = "TIMESCALE" => Pattern::Text("TIMESCALE"),
    Timingenv = "TIMINGENV" => Pattern::Text("TIMINGENV"),
    Absolute = "ABSOLUTE" => Pattern::Text("ABSOLUTE"),
    Celltype = "CELLTYPE" => Pattern::Text("CELLTYPE"),
    Instance = "INSTANCE" => Pattern::Text("INSTANCE"),
    Netdelay = "NETDELAY" => Pattern::Text("NETDELAY"),
    Nochange = "NOCHANGE" => Pattern::Text("NOCHANGE"),
    Recovery = "RECOVERY" => Pattern::Text("RECOVERY"),
    Waveform = "WAVEFORM" => Pattern::Text("WAVEFORM"),
    Arrival = "ARRIVAL" => Pattern::Text("ARRIVAL"),
    Divider = "DIVIDER" => Pattern::Text("DIVIDER"),
    Include = "INCLUDE" => Pattern::Text("INCLUDE"),
    Negedge = "NEGEDGE" => Pattern::Text("negedge"),
    Posedge = "POSEDGE" => Pattern::Text("posedge"),
    Process = "PROCESS" => Pattern::Text("PROCESS"),
    Program = "PROGRAM" => Pattern::Text("PROGRAM"),
    Removal = "REMOVAL" => Pattern::Text("REMOVAL"),
    Version = "VERSION" => Pattern::Text("VERSION"),
    Voltage = "VOLTAGE" => Pattern::Text("VOLTAGE"),
    Design = "DESIGN" => Pattern::Text("DESIGN"),
    Device = "DEVICE" => Pattern::Text("DEVICE"),
    Iopath = "IOPATH" => Pattern::Text("IOPATH"),
    Period = "PERIOD" => Pattern::Text("PERIOD"),
    Recrem = "RECREM" => Pattern::Text("RECREM"),
    Retain = "RETAIN" => Pattern::Text("RETAIN"),
    Vendor = "VENDOR" => Pattern::Text("VENDOR"),
    Ccond = "CCOND" => Pattern::Text("CCOND"),
    Delay = "DELAY" => Pattern::Text("DELAY"),
    Label = "LABEL" => Pattern::Text("LABEL"),
    Scond = "SCOND" => Pattern::Text("SCOND"),
    Setup = "SETUP" => Pattern::Text("SETUP"),
    Slack = "SLACK" => Pattern::Text("SLACK"),
    Width = "WIDTH" => Pattern::Text("WIDTH"),
    Cell = "CELL" => Pattern::Text("CELL"),
    Date = "DATE" => Pattern::Text("DATE"),
    Diff = "DIFF" => Pattern::Text("DIFF"),
    Hold = "HOLD" => Pattern::Text("HOLD"),
    Name = "NAME" => Pattern::Text("NAME"),
    Port = "PORT" => Pattern::Text("PORT"),
    Skew = "SKEW" => Pattern::Text("SKEW"),
    Caseequal = "CASEEQUAL" => Pattern::Text("==="),
    Casenequal = "CASENEQUAL" => Pattern::Text("!=="),
    Sum = "SUM" => Pattern::Text("SUM"),
    EdgeTransition = "EDGE_TRANSITION" => Pattern::Matcher(edge_transition_len),
    Xnor = "XNOR" => Pattern::Matcher(xnor_len),
    Equal = "EQUAL" => Pattern::Text("=="),
    Gte = "GTE" => Pattern::Text(">="),
    Leftshift = "LEFTSHIFT" => Pattern::Text("<<"),
    LogicAnd = "LOGIC_AND" => Pattern::Text("&&"),
    LogicOr = "LOGIC_OR" => Pattern::Text("||"),
    Lte = "LTE" => Pattern::Text("<="),
    Nand = "NAND" => Pattern::Text("~&"),
    Nequal = "NEQUAL" => Pattern::Text("!="),
    Nor = "NOR" => Pattern::Text("~|"),
    Rightshift = "RIGHTSHIFT" => Pattern::Text(">>"),
    Asterisk = "ASTERISK" => Pattern::Text("*"),
    BitAnd = "BIT_AND" => Pattern::Text("&"),
    BitNot = "BIT_NOT" => Pattern::Text("~"),
    BitOr = "BIT_OR" => Pattern::Text("|"),
    Colon = "COLON" => Pattern::Text(":"),
    Dot = "DOT" => Pattern::Text("."),
    Gt = "GT" => Pattern::Text(">"),
    LogicNot = "LOGIC_NOT" => Pattern::Text("!"),
    Lpar = "LPAR" => Pattern::Text("("),
    Lt = "LT" => Pattern::Text("<"),
    Minus = "MINUS" => Pattern::Text("-"),
    Modulo = "MODULO" => Pattern::Text("%"),
    Plus = "PLUS" => Pattern::Text("+"),
    Rpar = "RPAR" => Pattern::Text(")"),
    Slash = "SLASH" => Pattern::Text("/"),
    Xor = "XOR" => Pattern::Text("^"),
}

impl Terminal {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|t| t.name() == name)
    }

    pub(crate) fn keyword(lexeme: &str) -> Option<Self> {
        Some(match lexeme {
            "PATHPULSEPERCENT" => Self::Pathpulsepercent,
            "PERIODCONSTRAINT" => Self::Periodconstraint,
            "PATHCONSTRAINT" => Self::Pathconstraint,
            "SKEWCONSTRAINT" => Self::Skewconstraint,
            "BIDIRECTSKEW" => Self::Bidirectskew,
            "INTERCONNECT" => Self::Interconnect,
            "TEMPERATURE" => Self::Temperature,
            "TIMINGCHECK" => Self::Timingcheck,
            "SDFVERSION" => Self::Sdfversion,
            "DELAYFILE" => Self::Delayfile,
            "DEPARTURE" => Self::Departure,
            "EXCEPTION" => Self::Exception,
            "INCREMENT" => Self::Increment,
            "PATHPULSE" => Self::Pathpulse,
            "SETUPHOLD" => Self::Setuphold,
            "TIMESCALE" => Self::Timescale,
            "TIMINGENV" => Self::Timingenv,
            "ABSOLUTE" => Self::Absolute,
            "CELLTYPE" => Self::Celltype,
            "INSTANCE" => Self::Instance,
            "NETDELAY" => Self::Netdelay,
            "NOCHANGE" => Self::Nochange,
            "RECOVERY" => Self::Recovery,
            "WAVEFORM" => Self::Waveform,
            "ARRIVAL" => Self::Arrival,
            "DIVIDER" => Self::Divider,
            "INCLUDE" => Self::Include,
            "negedge" => Self::Negedge,
            "posedge" => Self::Posedge,
            "PROCESS" => Self::Process,
            "PROGRAM" => Self::Program,
            "REMOVAL" => Self::Removal,
            "VERSION" => Self::Version,
            "VOLTAGE" => Self::Voltage,
            "DESIGN" => Self::Design,
            "DEVICE" => Self::Device,
            "IOPATH" => Self::Iopath,
            "PERIOD" => Self::Period,
            "RECREM" => Self::Recrem,
            "RETAIN" => Self::Retain,
            "VENDOR" => Self::Vendor,
            "CCOND" => Self::Ccond,
            "DELAY" => Self::Delay,
            "LABEL" => Self::Label,
            "SCOND" => Self::Scond,
            "SETUP" => Self::Setup,
            "SLACK" => Self::Slack,
            "WIDTH" => Self::Width,
            "CELL" => Self::Cell,
            "DATE" => Self::Date,
            "DIFF" => Self::Diff,
            "HOLD" => Self::Hold,
            "NAME" => Self::Name,
            "PORT" => Self::Port,
            "SKEW" => Self::Skew,
            "SUM" => Self::Sum,
            "COND" => Self::Cond,
            "CONDELSE" => Self::Condelse,
            _ => return None,
        })
    }

    pub(crate) fn match_len(self, rest: &str) -> usize {
        match self.pattern() {
            Pattern::Text(text) if rest.starts_with(text) => text.len(),
            Pattern::Text(_) => 0,
            Pattern::Matcher(matcher) => matcher(rest),
        }
    }

    pub(crate) fn is_keyword(self) -> bool {
        match self.pattern() {
            Pattern::Text(text) => Self::keyword(text) == Some(self),
            Pattern::Matcher(_) => matches!(self, Self::Cond | Self::Condelse),
        }
    }

    fn embeds_in_string(self) -> bool {
        matches!(self.pattern(), Pattern::Text(text) if string_len(text) == text.len())
    }

    const fn bit(self) -> u128 {
        1 << self as u32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TermSet(u128);

impl TermSet {
    pub(crate) const EMPTY: Self = Self(0);
    pub(crate) const IGNORED: Self = Self::of(&[Terminal::Ws, Terminal::Comment, Terminal::BlockComment]);
    pub(crate) const UNARY: Self = Self::of(&[
        Terminal::Plus,
        Terminal::Minus,
        Terminal::LogicNot,
        Terminal::BitNot,
        Terminal::BitAnd,
        Terminal::Nand,
        Terminal::BitOr,
        Terminal::Nor,
        Terminal::Xor,
        Terminal::Xnor,
    ]);
    pub(crate) const BINARY: Self = Self::of(&[
        Terminal::Plus,
        Terminal::Minus,
        Terminal::Asterisk,
        Terminal::Slash,
        Terminal::Modulo,
        Terminal::LogicAnd,
        Terminal::BitAnd,
        Terminal::LogicOr,
        Terminal::BitOr,
        Terminal::Xor,
        Terminal::Xnor,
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
    pub(crate) const OPERAND: Self = Self(
        Self::UNARY.0
            | Self::of(&[
                Terminal::Eqnumber,
                Terminal::ScalarConstant,
                Terminal::String,
                Terminal::Lpar,
            ])
            .0,
    );
    pub(crate) const OPERATOR: Self =
        Self(Self::BINARY.0 | Self::of(&[Terminal::String, Terminal::Lpar, Terminal::Rpar]).0);

    pub(crate) const fn of(terminals: &[Terminal]) -> Self {
        let mut bits = 0;
        let mut index = 0;
        while index < terminals.len() {
            bits |= terminals[index].bit();
            index += 1;
        }
        Self(bits)
    }

    pub(crate) fn all() -> Self {
        Self::of(Terminal::ALL)
    }

    pub(crate) const fn contains(self, terminal: Terminal) -> bool {
        self.0 & terminal.bit() != 0
    }

    pub(crate) const fn with(self, terminal: Terminal) -> Self {
        Self(self.0 | terminal.bit())
    }

    pub(crate) const fn without(self, terminal: Terminal) -> Self {
        Self(self.0 & !terminal.bit())
    }

    pub(crate) const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn names(self) -> impl Iterator<Item = &'static str> {
        Terminal::ALL
            .iter()
            .copied()
            .filter(move |t| self.contains(*t))
            .map(Terminal::name)
    }
}

impl BitOr for TermSet {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scanned {
    pub terminal: Terminal,
    pub start: usize,
    pub len: usize,
}

pub(crate) fn scan(text: &str, mut pos: usize, allowed: TermSet) -> Option<Scanned> {
    let set = allowed | TermSet::IGNORED;
    let string_allowed = set.contains(Terminal::String);
    loop {
        let rest = &text[pos..];
        if rest.is_empty() {
            return None;
        }
        let (terminal, len) = Terminal::ALL
            .iter()
            .copied()
            .filter(|t| set.contains(*t) && !(string_allowed && t.embeds_in_string()))
            .find_map(|t| Some(t.match_len(rest)).filter(|len| *len > 0).map(|len| (t, len)))?;
        if TermSet::IGNORED.contains(terminal) {
            pos += len;
            continue;
        }
        let retyped = match terminal {
            Terminal::String => Terminal::ALL
                .iter()
                .copied()
                .find(|t| set.contains(*t) && t.embeds_in_string() && t.match_len(rest) == len)
                .unwrap_or(terminal),
            _ => terminal,
        };
        return Some(Scanned {
            terminal: retyped,
            start: pos,
            len,
        });
    }
}

pub(crate) fn python_isspace(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

const fn is_string_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'/' | b'.' | b'[' | b']' | b'$')
}

fn digits(b: &[u8], from: usize) -> usize {
    b[from..].iter().take_while(|c| c.is_ascii_digit()).count()
}

fn bit_range_len(b: &[u8]) -> usize {
    let first = digits(b, 1);
    if first == 0 || b.get(1 + first) != Some(&b':') {
        return 0;
    }
    let second = digits(b, 2 + first);
    if second == 0 || b.get(2 + first + second) != Some(&b']') {
        return 0;
    }
    3 + first + second
}

pub(crate) fn string_len(rest: &str) -> usize {
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'[' {
            let range = bit_range_len(&b[i..]);
            if range > 0 {
                i += range;
                continue;
            }
        }
        if is_string_byte(b[i]) {
            i += 1;
            continue;
        }
        if b[i] == b'\\' {
            match rest[i + 1..].chars().next() {
                Some(c) if !python_isspace(c) => {
                    i += 1 + c.len_utf8();
                    continue;
                }
                _ => break,
            }
        }
        break;
    }
    i
}

fn exponent_len(b: &[u8], at: usize) -> usize {
    if !matches!(b.get(at), Some(b'e' | b'E')) {
        return 0;
    }
    let sign = usize::from(matches!(b.get(at + 1), Some(b'+' | b'-')));
    let count = digits(b, at + 1 + sign);
    if count == 0 { 0 } else { 1 + sign + count }
}

const fn sign_len(b: &[u8]) -> usize {
    match b.first() {
        Some(b'+' | b'-') => 1,
        _ => 0,
    }
}

pub(crate) fn float_len(rest: &str) -> usize {
    let b = rest.as_bytes();
    let mut i = sign_len(b);
    let integer = digits(b, i);
    if integer > 0 {
        i += integer;
        if b.get(i) == Some(&b'.') {
            i += 1 + digits(b, i + 1);
        }
    } else if b.get(i) == Some(&b'.') && digits(b, i + 1) > 0 {
        i += 1 + digits(b, i + 1);
    } else {
        return 0;
    }
    i + exponent_len(b, i)
}

pub(crate) fn eqnumber_len(rest: &str) -> usize {
    let b = rest.as_bytes();
    let mut i = sign_len(b);
    let integer = digits(b, i);
    if integer == 0 {
        return 0;
    }
    i += integer;
    if b.get(i) == Some(&b'.') && digits(b, i + 1) > 0 {
        i += 1 + digits(b, i + 1);
    }
    i + exponent_len(b, i)
}

pub(crate) fn scalar_constant_len(rest: &str) -> usize {
    let b = rest.as_bytes();
    let tail = |at: usize| {
        b.get(at) == Some(&b'\'')
            && matches!(b.get(at + 1), Some(b'b' | b'B'))
            && matches!(b.get(at + 2), Some(b'0' | b'1'))
    };
    if matches!(b.first(), Some(b'0' | b'1')) && tail(1) {
        4
    } else if tail(0) {
        3
    } else {
        0
    }
}

fn bounded_word_len(rest: &str, word: &str) -> usize {
    match rest.strip_prefix(word) {
        Some(after) if !after.chars().next().is_some_and(is_word_char) => word.len(),
        _ => 0,
    }
}

fn cond_len(rest: &str) -> usize {
    bounded_word_len(rest, "COND")
}

fn condelse_len(rest: &str) -> usize {
    bounded_word_len(rest, "CONDELSE")
}

fn block_comment_len(rest: &str) -> usize {
    match rest.strip_prefix("/*").and_then(|body| body.find("*/")) {
        Some(end) => end + 4,
        None => 0,
    }
}

fn comment_len(rest: &str) -> usize {
    match rest.strip_prefix("//") {
        Some(body) => 2 + body.find('\n').unwrap_or(body.len()),
        None => 0,
    }
}

pub(crate) fn qstring_len(rest: &str) -> usize {
    let Some(body) = rest.strip_prefix('"') else {
        return 0;
    };
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return i + 2,
            '\\' if chars.next().is_none() => return 0,
            _ => {}
        }
    }
    0
}

fn ws_len(rest: &str) -> usize {
    rest.bytes()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\x0c' | b'\r' | b'\n'))
        .count()
}

fn edge_transition_len(rest: &str) -> usize {
    let edges = ["01", "10", "0z", "z1", "1z", "z0"];
    if edges.iter().any(|e| rest.starts_with(e)) {
        2
    } else {
        0
    }
}

fn xnor_len(rest: &str) -> usize {
    if rest.starts_with("~^") || rest.starts_with("^~") {
        2
    } else {
        0
    }
}

pub(crate) fn skip_ignored(text: &str, mut pos: usize) -> usize {
    loop {
        let rest = &text[pos..];
        let len = [ws_len(rest), block_comment_len(rest), comment_len(rest)]
            .into_iter()
            .max()
            .unwrap_or(0);
        if len == 0 {
            return pos;
        }
        pos += len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("a[3:0]x y", 7)]
    #[case("u\\(1\\) ", 6)]
    #[case("a\\ b", 1)]
    #[case("1ns)", 3)]
    #[case("-1", 0)]
    fn string_follows_the_lark_pattern(#[case] text: &str, #[case] len: usize) {
        assert_eq!(string_len(text), len);
    }

    #[rstest]
    #[case("1ns", 1, 1)]
    #[case("1.", 2, 1)]
    #[case(".5", 2, 0)]
    #[case("-1.5e-3x", 7, 7)]
    #[case("1e", 1, 1)]
    #[case("+.5", 3, 0)]
    fn numbers_follow_the_lark_patterns(#[case] text: &str, #[case] float: usize, #[case] eqnumber: usize) {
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
    fn scan_picks_the_first_terminal_in_lark_order(
        #[case] text: &str,
        #[case] allowed: TermSet,
        #[case] terminal: Terminal,
        #[case] len: usize,
    ) {
        let scanned = scan(text, 0, allowed).unwrap();
        assert_eq!((scanned.terminal, scanned.len), (terminal, len));
    }
}
