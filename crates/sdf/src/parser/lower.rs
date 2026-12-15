use super::{ParseOptions, SdfStandard};
use crate::entries::{
    BidirectSkew, Cond, ConstraintPath, DelayCond, Entry, Label, NetDelay, PathConstraint, PathPulse, PortSpec,
    PulseKind, Retain, TimingPortSpec, WaveformEdge,
};
use crate::enums::{DelayMode, EdgeType, EntryType, TimeUnit};
use crate::error::ModelError;
use crate::file::{Cells, Header, SdfFile};
use crate::number::{Number, format_whole};
use crate::values::{DelayValues, Delval, Timescale, Values};
use itertools::Itertools;
use std::str::FromStr;

#[derive(Debug, derive_more::From)]
pub(crate) enum Failure {
    Violation {
        at: usize,
        problem: String,
        switch: String,
    },
    Include {
        at: usize,
        path: String,
    },
    Mismatch {
        at: usize,
        version: String,
        declared: SdfStandard,
        asked: SdfStandard,
    },
    #[from]
    Model(ModelError),
    Value(String),
}

impl Failure {
    pub(crate) fn outside_standard(options: &ParseOptions, at: usize, construct: &str, standard: SdfStandard) -> Self {
        Self::Violation {
            at,
            problem: format!("{construct} is not part of {}", options.rules().full_name()),
            switch: standard.switch(),
        }
    }
}

fn require(options: &ParseOptions, at: usize, construct: &str, standard: SdfStandard) -> Result<(), Failure> {
    if options.rules() == standard {
        Ok(())
    } else {
        Err(Failure::outside_standard(options, at, construct, standard))
    }
}

pub(crate) type Times = [Values; 4];

pub(crate) type PulseBody<'a> = (Option<(&'a str, &'a str)>, Values, Option<Values>);

pub(crate) enum Item {
    Header(Header),
    Cell(CellBlock),
}

pub(crate) struct CellBlock {
    pub celltype: String,
    pub instance: String,
    pub entries: Vec<Entry>,
}

pub(crate) fn assemble(items: Vec<Item>) -> SdfFile {
    let mut header = Header::default();
    let mut cells = Cells::new();
    for item in items {
        match item {
            Item::Header(later) => header = header.merged(later),
            Item::Cell(block) => cells
                .entry(block.celltype)
                .or_default()
                .entry(block.instance)
                .or_default()
                .extend(block.entries),
        }
    }
    SdfFile { header, cells }
}

pub(crate) fn include<T>(at: usize, path: String) -> Result<T, Failure> {
    Err(Failure::Include { at, path })
}

pub(crate) fn qstring(options: &ParseOptions, at: usize, quoted: &str) -> Result<String, Failure> {
    let text = &quoted[1..quoted.len() - 1];
    if text.contains('"') {
        let construct = "an escaped double quote \\\" in a QSTRING";
        require(options, at, construct, SdfStandard::Ieee1497)?;
    }
    Ok(text.to_owned())
}

pub(crate) fn number(text: &str) -> Number {
    Number::from_str(text).unwrap_or_else(|error| panic!("FLOAT text {text:?} is not a decimal: {error}"))
}

pub(crate) fn edge(text: &str) -> EdgeType {
    EdgeType::from_str(&text.to_lowercase()).unwrap_or_else(|_| panic!("{text:?} is not an edge identifier"))
}

pub(crate) fn triple_text(values: &Values) -> String {
    values
        .corners()
        .map(|v| v.map(format_whole).unwrap_or_default())
        .join(":")
}

pub(crate) fn sdf_version(options: &ParseOptions, at: usize, version: String) -> Result<Header, Failure> {
    if let (Some(asked), Some(declared)) = (options.standard, SdfStandard::declared_by(&version))
        && asked != declared
    {
        return Err(Failure::Mismatch {
            at,
            version,
            declared,
            asked,
        });
    }
    Ok(Header {
        sdfversion: Some(version),
        ..Header::default()
    })
}

pub(crate) fn timescale(options: &ParseOptions, number: &str, at: usize, unit: &str) -> Result<Header, Failure> {
    let timescale = Timescale::from_str(&format!("{number}{unit}"))?;
    if !matches!(timescale.unit, TimeUnit::Us | TimeUnit::Ns | TimeUnit::Ps) {
        require(
            options,
            at,
            &format!("TIMESCALE unit {}", timescale.unit),
            SdfStandard::Ieee1497,
        )?;
    }
    Ok(Header {
        timescale: Some(timescale),
        ..Header::default()
    })
}

pub(crate) fn joined_timescale(options: &ParseOptions, at: usize, text: &str) -> Result<Header, Failure> {
    let unit = text.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    let digits = text.len() - unit.len();
    timescale(options, &text[..digits], at + digits, unit)
}

pub(crate) fn delay_values(delvals: Vec<Delval>) -> Result<DelayValues, Failure> {
    Ok(DelayValues::padded(delvals)?)
}

const IEEE_RETAIN_MAX: usize = 3;

pub(crate) fn retain(options: &ParseOptions, at: usize, delvals: Vec<Delval>) -> Result<Retain, Failure> {
    let rules = options.rules();
    if rules == SdfStandard::Ieee1497 && delvals.len() > IEEE_RETAIN_MAX {
        return Err(Failure::Violation {
            at,
            problem: format!(
                "RETAIN takes 1 to {IEEE_RETAIN_MAX} delvals under {}, got {}",
                rules.full_name(),
                delvals.len()
            ),
            switch: rules.other().switch(),
        });
    }
    Ok(Retain {
        delay: delay_values(delvals)?,
    })
}

fn delay_meta(entry: &mut Entry) -> (&mut DelayMode, &mut Option<DelayCond>) {
    match entry {
        Entry::Iopath(e) => (&mut e.mode, &mut e.cond),
        Entry::Port(e) => (&mut e.mode, &mut e.cond),
        Entry::Interconnect(e) => (&mut e.mode, &mut e.cond),
        Entry::Device(e) => (&mut e.mode, &mut e.cond),
        Entry::NetDelay(e) => (&mut e.mode, &mut e.cond),
        _ => unreachable!("PlainDelay only builds delay entries"),
    }
}

pub(crate) fn netdelay(options: &ParseOptions, at: usize, net: &str, delay: DelayValues) -> Result<Entry, Failure> {
    require(options, at, "NETDELAY", SdfStandard::Ieee1497)?;
    Ok(Entry::NetDelay(NetDelay {
        mode: DelayMode::Absolute,
        delay,
        cond: None,
        net: net.to_owned(),
    }))
}

fn wrap_cond(
    options: &ParseOptions,
    at: usize,
    keyword: &str,
    cond: DelayCond,
    mut items: Vec<Entry>,
) -> Result<Vec<Entry>, Failure> {
    if !options.loose_cond && !matches!(items.as_slice(), [only] if only.entry_type() == EntryType::Iopath) {
        let wrapped = items
            .iter()
            .map(|item| item.entry_type().as_ref().to_uppercase())
            .join(" ");
        return Err(Failure::Violation {
            at,
            problem: format!("{keyword} wraps {wrapped}, but OVI SDF 3.0 and IEEE 1497 both let it wrap one IOPATH"),
            switch: "--loose-cond (loose_cond=True)".to_owned(),
        });
    }
    for item in &mut items {
        *delay_meta(item).1 = Some(cond.clone());
    }
    Ok(items)
}

pub(crate) fn cond_delay(
    options: &ParseOptions,
    at: usize,
    name: Option<String>,
    equation: Equation,
    items: Vec<Entry>,
) -> Result<Vec<Entry>, Failure> {
    let cond = DelayCond::Cond(Cond {
        equation: equation.unwrapped(),
        name,
    });
    wrap_cond(options, at, "COND", cond, items)
}

pub(crate) fn condelse_delay(options: &ParseOptions, at: usize, items: Vec<Entry>) -> Result<Vec<Entry>, Failure> {
    wrap_cond(options, at, "CONDELSE", DelayCond::Else, items)
}

pub(crate) fn finalise(defs: Vec<Vec<Entry>>, mode: DelayMode) -> Vec<Entry> {
    defs.into_iter()
        .flatten()
        .map(|mut entry| {
            *delay_meta(&mut entry).0 = mode;
            entry
        })
        .collect()
}

pub(crate) enum EqPart<'a> {
    Token(&'a str),
    Group(String),
}

pub(crate) enum Equation {
    Text(String),
    Group(String),
}

impl Equation {
    pub(crate) fn of(parts: Vec<EqPart<'_>>) -> Self {
        match <[EqPart; 1]>::try_from(parts) {
            Ok([EqPart::Group(inner)]) => Self::Group(inner),
            Ok([EqPart::Token(token)]) => Self::Text(token.to_owned()),
            Err(parts) => Self::Text(
                parts
                    .iter()
                    .map(|part| match part {
                        EqPart::Token(token) => (*token).to_owned(),
                        EqPart::Group(inner) => format!("({inner})"),
                    })
                    .join(" "),
            ),
        }
    }

    pub(crate) fn text(self) -> String {
        match self {
            Self::Text(text) => text,
            Self::Group(inner) => format!("({inner})"),
        }
    }

    fn unwrapped(self) -> String {
        match self {
            Self::Text(text) | Self::Group(text) => text,
        }
    }
}

pub(crate) fn cond(name: Option<String>, equation: Equation) -> Cond {
    Cond {
        equation: equation.text(),
        name,
    }
}

pub(crate) fn timing_port(port: PortSpec, cond: Option<Cond>) -> TimingPortSpec {
    TimingPortSpec {
        port: port.port,
        edge: port.edge,
        cond,
    }
}

/// The entry its constructor accepted, or the rule it broke.
pub(crate) fn checked<E: Into<Entry>>(entry: Result<E, ModelError>) -> Result<Entry, Failure> {
    Ok(entry?.into())
}

pub(crate) fn path_pulse(kind: PulseKind, (path, reject, error): PulseBody<'_>) -> Result<Entry, Failure> {
    let path = path.map(|(source, sink)| (source.to_owned(), sink.to_owned()));
    checked(PathPulse::new(kind, path, reject, error))
}

pub(crate) fn labels(defs: Vec<(String, DelayValues)>, mode: DelayMode) -> Vec<Entry> {
    defs.into_iter()
        .map(|(name, delay)| Entry::Label(Label { name, mode, delay }))
        .collect()
}

pub(crate) fn label(options: &ParseOptions, at: usize, blocks: Vec<Vec<Entry>>) -> Result<Vec<Entry>, Failure> {
    require(options, at, "LABEL", SdfStandard::Ieee1497)?;
    Ok(blocks.into_iter().flatten().collect())
}

pub(crate) fn bidirectskew(
    options: &ParseOptions,
    at: usize,
    (first, second): (TimingPortSpec, TimingPortSpec),
    (first_limit, second_limit): (Values, Values),
) -> Result<Entry, Failure> {
    require(options, at, "BIDIRECTSKEW", SdfStandard::Ieee1497)?;
    Ok(Entry::BidirectSkew(BidirectSkew::new(
        first,
        second,
        first_limit,
        second_limit,
    )?))
}

pub(crate) fn path_constraint(
    name: Option<String>,
    specs: Vec<PortSpec>,
    rise: Values,
    fall: Values,
) -> Result<Entry, Failure> {
    let mut ports = Vec::with_capacity(specs.len());
    for spec in specs {
        if let Some(edge) = spec.edge {
            return Err(Failure::Value(format!(
                "PATHCONSTRAINT port ({edge} {}) takes no edge",
                spec.port
            )));
        }
        ports.push(spec.port);
    }
    Ok(Entry::PathConstraint(PathConstraint::new(ports, rise, fall, name)?))
}

pub(crate) fn constraint_path(start: &str, end: &str) -> ConstraintPath {
    ConstraintPath {
        start: start.to_owned(),
        end: end.to_owned(),
    }
}

pub(crate) fn wave_edge(edge: EdgeType, first: Number, second: Option<Number>) -> Result<WaveformEdge, Failure> {
    Ok(WaveformEdge::new(edge, std::iter::once(first).chain(second).collect())?)
}
