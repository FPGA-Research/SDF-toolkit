use crate::enums::{DelayMode, EdgeType, EntryType};
use crate::error::ModelError;
use crate::number::{Number, decimal_str};
use crate::values::{DelayValues, Values, require_non_negative};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cond {
    pub equation: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DelayCond {
    Cond(Cond),
    Else,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PortSpec {
    pub port: String,
    pub edge: Option<EdgeType>,
}

impl PortSpec {
    pub fn plain(port: impl Into<String>) -> Self {
        Self {
            port: port.into(),
            edge: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimingPortSpec {
    pub port: String,
    pub edge: Option<EdgeType>,
    pub cond: Option<Cond>,
}

impl TimingPortSpec {
    pub fn plain(port: impl Into<String>) -> Self {
        Self {
            port: port.into(),
            edge: None,
            cond: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pin {
    Port(PortSpec),
    Timing(TimingPortSpec),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArcKey {
    pub entry_type: EntryType,
    pub pins: Vec<Pin>,
    pub cond: Option<DelayCond>,
    pub mode: Option<DelayMode>,
    pub scond: Option<Cond>,
    pub ccond: Option<Cond>,
    pub name: Option<String>,
}

impl ArcKey {
    fn of(entry_type: EntryType, pins: Vec<Pin>) -> Self {
        Self {
            entry_type,
            pins,
            cond: None,
            mode: None,
            scond: None,
            ccond: None,
            name: None,
        }
    }

    pub fn between(entry_type: EntryType, source: &str, sink: &str) -> Self {
        Self::of_ports(entry_type, [PortSpec::plain(source), PortSpec::plain(sink)])
    }

    fn of_ports(entry_type: EntryType, ports: impl IntoIterator<Item = PortSpec>) -> Self {
        Self::of(entry_type, ports.into_iter().map(Pin::Port).collect())
    }

    fn of_timing_ports(entry_type: EntryType, ports: impl IntoIterator<Item = TimingPortSpec>) -> Self {
        Self::of(entry_type, ports.into_iter().map(Pin::Timing).collect())
    }
}

impl fmt::Display for ArcKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if let Some(mode) = self.mode {
            parts.push(mode.as_ref().to_uppercase());
        }
        parts.push(self.entry_type.as_ref().to_uppercase());
        if let Some(name) = &self.name {
            parts.push(format!("NAME(\"{name}\")"));
        }
        match &self.cond {
            Some(DelayCond::Cond(cond)) => parts.push(format!("COND({})", cond.equation)),
            Some(DelayCond::Else) => parts.push("CONDELSE".to_owned()),
            None => {}
        }
        for pin in &self.pins {
            let (port, edge, cond) = match pin {
                Pin::Port(p) => (&p.port, p.edge, None),
                Pin::Timing(p) => (&p.port, p.edge, p.cond.as_ref()),
            };
            let text = edge.map_or_else(|| port.clone(), |edge| format!("({edge} {port})"));
            parts.push(cond.map_or(text.clone(), |cond| format!("(COND {} {text})", cond.equation)));
        }
        if let Some(scond) = &self.scond {
            parts.push(format!("SCOND({})", scond.equation));
        }
        if let Some(ccond) = &self.ccond {
            parts.push(format!("CCOND({})", ccond.equation));
        }
        f.write_str(&parts.join(" "))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Retain {
    pub delay: DelayValues,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Iopath {
    pub mode: DelayMode,
    pub delay: DelayValues,
    pub cond: Option<DelayCond>,
    pub input: PortSpec,
    pub output: PortSpec,
    pub retain: Vec<Retain>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PortDelay {
    pub mode: DelayMode,
    pub delay: DelayValues,
    pub cond: Option<DelayCond>,
    pub port: PortSpec,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Interconnect {
    pub mode: DelayMode,
    pub delay: DelayValues,
    pub cond: Option<DelayCond>,
    pub source: PortSpec,
    pub load: PortSpec,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device {
    pub mode: DelayMode,
    pub delay: DelayValues,
    pub cond: Option<DelayCond>,
    pub output: Option<PortSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NetDelay {
    pub mode: DelayMode,
    pub delay: DelayValues,
    pub cond: Option<DelayCond>,
    pub net: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PulseKind {
    Time,
    Percent,
}

impl PulseKind {
    pub const fn entry_type(self) -> EntryType {
        match self {
            Self::Time => EntryType::Pathpulse,
            Self::Percent => EntryType::Pathpulsepercent,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PathPulse {
    pub kind: PulseKind,
    pub path: Option<(String, String)>,
    pub reject: Values,
    pub error: Option<Values>,
}

impl PathPulse {
    pub fn new(
        kind: PulseKind,
        path: Option<(String, String)>,
        reject: Values,
        error: Option<Values>,
    ) -> Result<Self, ModelError> {
        let entry = Self {
            kind,
            path,
            reject,
            error,
        };
        let key = entry.key();
        require_non_negative(&key, "reject limit", Some(&entry.reject))?;
        require_non_negative(&key, "error limit", entry.error.as_ref())?;
        Ok(entry)
    }

    pub fn key(&self) -> ArcKey {
        let ports = self
            .path
            .iter()
            .flat_map(|(a, b)| [PortSpec::plain(a), PortSpec::plain(b)]);
        ArcKey::of_ports(self.kind.entry_type(), ports)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LimitCheckKind {
    Setup,
    Hold,
    Recovery,
    Removal,
}

impl LimitCheckKind {
    pub const fn entry_type(self) -> EntryType {
        match self {
            Self::Setup => EntryType::Setup,
            Self::Hold => EntryType::Hold,
            Self::Recovery => EntryType::Recovery,
            Self::Removal => EntryType::Removal,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LimitCheck {
    pub kind: LimitCheckKind,
    pub data: TimingPortSpec,
    pub reference: TimingPortSpec,
    pub limit: Values,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CondPairKind {
    SetupHold,
    Recrem,
}

impl CondPairKind {
    pub const fn entry_type(self) -> EntryType {
        match self {
            Self::SetupHold => EntryType::Setuphold,
            Self::Recrem => EntryType::Recrem,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct CondPairCheck {
    pub kind: CondPairKind,
    pub data: TimingPortSpec,
    pub reference: TimingPortSpec,
    pub first: Values,
    pub second: Values,
    pub scond: Option<Cond>,
    pub ccond: Option<Cond>,
}

impl CondPairCheck {
    pub fn new(
        kind: CondPairKind,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        first: Values,
        second: Values,
        scond: Option<Cond>,
        ccond: Option<Cond>,
    ) -> Result<Self, ModelError> {
        let has_port_cond = data.cond.is_some() || reference.cond.is_some();
        if has_port_cond && (scond.is_some() || ccond.is_some()) {
            return Err(ModelError(format!(
                "{} with SCOND or CCOND takes plain ports, but {} or {} carries a COND. Move the condition into \
                 the SCOND or CCOND.",
                kind.entry_type().as_ref().to_uppercase(),
                data.port,
                reference.port
            )));
        }
        Ok(Self {
            kind,
            data,
            reference,
            first,
            second,
            scond,
            ccond,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Skew {
    pub stamp: TimingPortSpec,
    pub check: TimingPortSpec,
    pub limit: Values,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct BidirectSkew {
    pub first: TimingPortSpec,
    pub second: TimingPortSpec,
    pub first_limit: Values,
    pub second_limit: Values,
}

impl BidirectSkew {
    pub fn new(
        first: TimingPortSpec,
        second: TimingPortSpec,
        first_limit: Values,
        second_limit: Values,
    ) -> Result<Self, ModelError> {
        let key = ArcKey::of_timing_ports(EntryType::Bidirectskew, [first.clone(), second.clone()]);
        require_non_negative(&key, "first_limit", Some(&first_limit))?;
        require_non_negative(&key, "second_limit", Some(&second_limit))?;
        Ok(Self {
            first,
            second,
            first_limit,
            second_limit,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NoChange {
    pub control: TimingPortSpec,
    pub data: TimingPortSpec,
    pub setup: Values,
    pub hold: Values,
}

impl NoChange {
    pub fn new(control: TimingPortSpec, data: TimingPortSpec, setup: Values, hold: Values) -> Result<Self, ModelError> {
        if control.edge.is_none() {
            return Err(ModelError(format!(
                "NOCHANGE control port {port} needs an edge, such as (posedge {port})",
                port = control.port
            )));
        }
        Ok(Self {
            control,
            data,
            setup,
            hold,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OnePortKind {
    Width,
    Period,
}

impl OnePortKind {
    pub const fn entry_type(self) -> EntryType {
        match self {
            Self::Width => EntryType::Width,
            Self::Period => EntryType::Period,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct OnePortCheck {
    pub kind: OnePortKind,
    pub port: TimingPortSpec,
    pub limit: Values,
}

impl OnePortCheck {
    pub fn new(kind: OnePortKind, port: TimingPortSpec, limit: Values) -> Result<Self, ModelError> {
        let key = ArcKey::of_timing_ports(kind.entry_type(), [port.clone()]);
        require_non_negative(&key, "limit", Some(&limit))?;
        Ok(Self { kind, port, limit })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PathConstraint {
    pub ports: Vec<String>,
    pub rise: Values,
    pub fall: Values,
    pub name: Option<String>,
}

impl PathConstraint {
    pub fn new(ports: Vec<String>, rise: Values, fall: Values, name: Option<String>) -> Result<Self, ModelError> {
        if ports.len() < 2 {
            let listed = ports.iter().map(|p| format!("'{p}'")).collect::<Vec<_>>();
            let tuple = if listed.len() == 1 {
                format!("({},)", listed[0])
            } else {
                "()".to_owned()
            };
            return Err(ModelError(format!(
                "PATHCONSTRAINT needs at least two ports, got {tuple}"
            )));
        }
        Ok(Self {
            ports,
            rise,
            fall,
            name,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ConstraintPath {
    pub start: String,
    pub end: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathSetKind {
    Sum,
    Diff,
}

impl PathSetKind {
    pub const fn entry_type(self) -> EntryType {
        match self {
            Self::Sum => EntryType::Sum,
            Self::Diff => EntryType::Diff,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PathSetConstraint {
    pub kind: PathSetKind,
    pub paths: Vec<ConstraintPath>,
    pub rise: Values,
    pub fall: Option<Values>,
}

impl PathSetConstraint {
    pub fn new(
        kind: PathSetKind,
        paths: Vec<ConstraintPath>,
        rise: Values,
        fall: Option<Values>,
    ) -> Result<Self, ModelError> {
        let entry = Self {
            kind,
            paths,
            rise,
            fall,
        };
        match kind {
            PathSetKind::Sum if entry.paths.len() < 2 => Err(ModelError(format!(
                "SUM needs at least two paths, got {}",
                entry.paths.len()
            ))),
            PathSetKind::Sum => Ok(entry),
            PathSetKind::Diff if entry.paths.len() != 2 => Err(ModelError(format!(
                "DIFF takes exactly two paths, got {}",
                entry.paths.len()
            ))),
            PathSetKind::Diff => {
                let key = entry.key();
                require_non_negative(&key, "rise", Some(&entry.rise))?;
                require_non_negative(&key, "fall", entry.fall.as_ref())?;
                Ok(entry)
            }
        }
    }

    pub fn key(&self) -> ArcKey {
        let ports = self
            .paths
            .iter()
            .flat_map(|p| [PortSpec::plain(&p.start), PortSpec::plain(&p.end)]);
        ArcKey::of_ports(self.kind.entry_type(), ports)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PeriodConstraint {
    pub port: String,
    pub limit: Values,
    pub exception: Vec<String>,
}

impl PeriodConstraint {
    pub fn new(port: String, limit: Values, exception: Vec<String>) -> Result<Self, ModelError> {
        let key = ArcKey::of_ports(EntryType::Periodconstraint, [PortSpec::plain(&port)]);
        require_non_negative(&key, "limit", Some(&limit))?;
        Ok(Self { port, limit, exception })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SkewConstraint {
    pub port: PortSpec,
    pub limit: Values,
}

impl SkewConstraint {
    pub fn new(port: PortSpec, limit: Values) -> Result<Self, ModelError> {
        let key = ArcKey::of_ports(EntryType::Skewconstraint, [port.clone()]);
        require_non_negative(&key, "limit", Some(&limit))?;
        Ok(Self { port, limit })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeEnvKind {
    Arrival,
    Departure,
}

impl EdgeEnvKind {
    pub const fn entry_type(self) -> EntryType {
        match self {
            Self::Arrival => EntryType::Arrival,
            Self::Departure => EntryType::Departure,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct EdgeEnv {
    pub kind: EdgeEnvKind,
    pub port: String,
    pub earliest_rise: Values,
    pub latest_rise: Values,
    pub earliest_fall: Values,
    pub latest_fall: Values,
    pub reference: Option<PortSpec>,
}

impl EdgeEnv {
    pub fn new(
        kind: EdgeEnvKind,
        port: String,
        times: [Values; 4],
        reference: Option<PortSpec>,
    ) -> Result<Self, ModelError> {
        if let Some(reference) = reference.as_ref().filter(|r| r.edge.is_none()) {
            return Err(ModelError(format!(
                "{} reference {} needs an edge",
                kind.entry_type().as_ref().to_uppercase(),
                reference.port
            )));
        }
        let [earliest_rise, latest_rise, earliest_fall, latest_fall] = times;
        Ok(Self {
            kind,
            port,
            earliest_rise,
            latest_rise,
            earliest_fall,
            latest_fall,
            reference,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Slack {
    pub port: String,
    pub rise_setup: Values,
    pub fall_setup: Values,
    pub rise_hold: Values,
    pub fall_hold: Values,
    pub period: Option<Number>,
}

impl Slack {
    pub fn new(port: String, slacks: [Values; 4], period: Option<Number>) -> Result<Self, ModelError> {
        if let Some(period) = &period {
            let key = ArcKey::of_ports(EntryType::Slack, [PortSpec::plain(&port)]);
            require_non_negative(&key, "period", Some(&Values::uniform(period.clone())))?;
        }
        let [rise_setup, fall_setup, rise_hold, fall_hold] = slacks;
        Ok(Self {
            port,
            rise_setup,
            fall_setup,
            rise_hold,
            fall_hold,
            period,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WaveformEdge {
    pub edge: EdgeType,
    pub offsets: Vec<Number>,
}

impl WaveformEdge {
    pub fn new(edge: EdgeType, offsets: Vec<Number>) -> Result<Self, ModelError> {
        if !matches!(edge, EdgeType::Posedge | EdgeType::Negedge) {
            return Err(ModelError(format!("a WAVEFORM edge is posedge or negedge, got {edge}")));
        }
        if !(1..=2).contains(&offsets.len()) {
            return Err(ModelError(format!(
                "a WAVEFORM edge takes 1 or 2 offsets, got {}",
                offsets.len()
            )));
        }
        Ok(Self { edge, offsets })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Waveform {
    pub port: String,
    pub period: Number,
    pub edges: Vec<WaveformEdge>,
}

impl Waveform {
    pub fn new(port: String, period: Number, edges: Vec<WaveformEdge>) -> Result<Self, ModelError> {
        let alternates = edges.windows(2).all(|pair| pair[0].edge != pair[1].edge);
        if edges.is_empty() || edges.len() % 2 == 1 || !alternates {
            let listed = edges.iter().map(|e| e.edge.to_string()).collect::<Vec<_>>().join(" ");
            return Err(ModelError(format!(
                "WAVEFORM {port} edges must alternate in posedge and negedge pairs, got [{listed}]"
            )));
        }
        let offsets: Vec<&Number> = edges.iter().flat_map(|e| &e.offsets).collect();
        if offsets.windows(2).any(|pair| pair[1] <= pair[0]) {
            let listed = offsets
                .iter()
                .map(|o| format!("Decimal('{}')", decimal_str(o)))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(ModelError(format!(
                "WAVEFORM {port} offsets must increase through the edge list, got [{listed}]"
            )));
        }
        let last = *offsets.last().expect("every edge has an offset");
        if last > &period {
            return Err(ModelError(format!(
                "WAVEFORM {port} offset {} exceeds the period {}",
                decimal_str(last),
                decimal_str(&period)
            )));
        }
        Ok(Self { port, period, edges })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Label {
    pub name: String,
    pub mode: DelayMode,
    pub delay: DelayValues,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Iopath(Iopath),
    Port(PortDelay),
    Interconnect(Interconnect),
    Device(Device),
    NetDelay(NetDelay),
    PathPulse(PathPulse),
    LimitCheck(LimitCheck),
    CondPairCheck(CondPairCheck),
    Skew(Skew),
    BidirectSkew(BidirectSkew),
    NoChange(NoChange),
    OnePortCheck(OnePortCheck),
    PathConstraint(PathConstraint),
    PathSetConstraint(PathSetConstraint),
    PeriodConstraint(PeriodConstraint),
    SkewConstraint(SkewConstraint),
    EdgeEnv(EdgeEnv),
    Slack(Slack),
    Waveform(Waveform),
    Label(Label),
}

macro_rules! entry_from {
    ($($variant:ident($payload:ty)),* $(,)?) => {
        $(impl From<$payload> for Entry {
            fn from(entry: $payload) -> Self {
                Self::$variant(entry)
            }
        })*
    };
}

entry_from!(
    Iopath(Iopath),
    Port(PortDelay),
    Interconnect(Interconnect),
    Device(Device),
    NetDelay(NetDelay),
    PathPulse(PathPulse),
    LimitCheck(LimitCheck),
    CondPairCheck(CondPairCheck),
    Skew(Skew),
    BidirectSkew(BidirectSkew),
    NoChange(NoChange),
    OnePortCheck(OnePortCheck),
    PathConstraint(PathConstraint),
    PathSetConstraint(PathSetConstraint),
    PeriodConstraint(PeriodConstraint),
    SkewConstraint(SkewConstraint),
    EdgeEnv(EdgeEnv),
    Slack(Slack),
    Waveform(Waveform),
    Label(Label),
);

impl Entry {
    pub const fn entry_type(&self) -> EntryType {
        match self {
            Self::Iopath(_) => EntryType::Iopath,
            Self::Port(_) => EntryType::Port,
            Self::Interconnect(_) => EntryType::Interconnect,
            Self::Device(_) => EntryType::Device,
            Self::NetDelay(_) => EntryType::Netdelay,
            Self::PathPulse(e) => e.kind.entry_type(),
            Self::LimitCheck(e) => e.kind.entry_type(),
            Self::CondPairCheck(e) => e.kind.entry_type(),
            Self::Skew(_) => EntryType::Skew,
            Self::BidirectSkew(_) => EntryType::Bidirectskew,
            Self::NoChange(_) => EntryType::Nochange,
            Self::OnePortCheck(e) => e.kind.entry_type(),
            Self::PathConstraint(_) => EntryType::Pathconstraint,
            Self::PathSetConstraint(e) => e.kind.entry_type(),
            Self::PeriodConstraint(_) => EntryType::Periodconstraint,
            Self::SkewConstraint(_) => EntryType::Skewconstraint,
            Self::EdgeEnv(e) => e.kind.entry_type(),
            Self::Slack(_) => EntryType::Slack,
            Self::Waveform(_) => EntryType::Waveform,
            Self::Label(_) => EntryType::Label,
        }
    }

    pub fn key(&self) -> ArcKey {
        let entry_type = self.entry_type();
        let delay_key = |mode: DelayMode, cond: &Option<DelayCond>, pins: Vec<PortSpec>| ArcKey {
            mode: Some(mode),
            cond: cond.clone(),
            ..ArcKey::of_ports(entry_type, pins)
        };
        let timing = |pins: Vec<&TimingPortSpec>| ArcKey::of_timing_ports(entry_type, pins.into_iter().cloned());
        let plain = |port: &str| ArcKey::of_ports(entry_type, [PortSpec::plain(port)]);
        match self {
            Self::Iopath(e) => delay_key(e.mode, &e.cond, vec![e.input.clone(), e.output.clone()]),
            Self::Port(e) => delay_key(e.mode, &e.cond, vec![e.port.clone()]),
            Self::Interconnect(e) => delay_key(e.mode, &e.cond, vec![e.source.clone(), e.load.clone()]),
            Self::Device(e) => delay_key(e.mode, &e.cond, e.output.iter().cloned().collect()),
            Self::NetDelay(e) => delay_key(e.mode, &e.cond, vec![PortSpec::plain(&e.net)]),
            Self::PathPulse(e) => e.key(),
            Self::LimitCheck(e) => timing(vec![&e.data, &e.reference]),
            Self::CondPairCheck(e) => ArcKey {
                scond: e.scond.clone(),
                ccond: e.ccond.clone(),
                ..timing(vec![&e.data, &e.reference])
            },
            Self::Skew(e) => timing(vec![&e.stamp, &e.check]),
            Self::BidirectSkew(e) => timing(vec![&e.first, &e.second]),
            Self::NoChange(e) => timing(vec![&e.control, &e.data]),
            Self::OnePortCheck(e) => timing(vec![&e.port]),
            Self::PathConstraint(e) => ArcKey {
                name: e.name.clone(),
                ..ArcKey::of_ports(entry_type, e.ports.iter().map(PortSpec::plain))
            },
            Self::PathSetConstraint(e) => e.key(),
            Self::PeriodConstraint(e) => plain(&e.port),
            Self::SkewConstraint(e) => ArcKey::of_ports(entry_type, [e.port.clone()]),
            Self::EdgeEnv(e) => ArcKey::of_ports(
                entry_type,
                e.reference.iter().cloned().chain([PortSpec::plain(&e.port)]),
            ),
            Self::Slack(e) => plain(&e.port),
            Self::Waveform(e) => plain(&e.port),
            Self::Label(e) => ArcKey {
                mode: Some(e.mode),
                name: Some(e.name.clone()),
                ..ArcKey::of(entry_type, vec![])
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::str::FromStr;

    fn n(text: &str) -> Number {
        Number::from_str(text).unwrap()
    }

    fn timing(port: &str, edge: Option<EdgeType>, cond: Option<&str>) -> TimingPortSpec {
        TimingPortSpec {
            port: port.to_owned(),
            edge,
            cond: cond.map(|equation| Cond {
                equation: equation.to_owned(),
                name: None,
            }),
        }
    }

    #[rstest]
    #[case(
        Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: DelayValues::of([Values::uniform(n("1"))]).unwrap(),
            cond: Some(DelayCond::Cond(Cond { equation: "A==1".into(), name: None })),
            input: PortSpec { port: "A".into(), edge: Some(EdgeType::Posedge) },
            output: PortSpec::plain("Y"),
            retain: vec![],
        }),
        "ABSOLUTE IOPATH COND(A==1) (posedge A) Y"
    )]
    #[case(
        Entry::CondPairCheck(CondPairCheck::new(
            CondPairKind::SetupHold, timing("D", None, None), timing("CK", Some(EdgeType::Posedge), None),
            Values::default(), Values::default(), Some(Cond { equation: "EN".into(), name: None }), None,
        ).unwrap()),
        "SETUPHOLD D (posedge CK) SCOND(EN)"
    )]
    #[case(
        Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Setup, data: timing("D", None, Some("EN")), reference: timing("CK", None, None),
            limit: Values::default(),
        }),
        "SETUP (COND EN D) CK"
    )]
    #[case(
        Entry::Label(Label { name: "tpd".into(), mode: DelayMode::Increment, delay: DelayValues::of([Values::default()]).unwrap() }),
        "INCREMENT LABEL NAME(\"tpd\")"
    )]
    fn arc_key_writes_an_sdf_like_form(#[case] entry: Entry, #[case] expected: &str) {
        assert_eq!(entry.key().to_string(), expected);
    }

    #[rstest]
    #[case(PathSetKind::Sum, 1, "SUM needs at least two paths, got 1")]
    #[case(PathSetKind::Diff, 3, "DIFF takes exactly two paths, got 3")]
    fn path_set_checks_the_path_count(#[case] kind: PathSetKind, #[case] count: usize, #[case] message: &str) {
        let paths = vec![
            ConstraintPath {
                start: "a".into(),
                end: "b".into()
            };
            count
        ];
        assert_eq!(
            PathSetConstraint::new(kind, paths, Values::default(), None)
                .unwrap_err()
                .0,
            message
        );
    }

    #[rstest]
    #[case(vec![], "PATHCONSTRAINT needs at least two ports, got ()")]
    #[case(vec!["a"], "PATHCONSTRAINT needs at least two ports, got ('a',)")]
    fn path_constraint_needs_two_ports(#[case] ports: Vec<&str>, #[case] message: &str) {
        let ports = ports.into_iter().map(str::to_owned).collect();
        assert_eq!(
            PathConstraint::new(ports, Values::default(), Values::default(), None)
                .unwrap_err()
                .0,
            message
        );
    }

    #[rstest]
    #[case(vec![(EdgeType::Posedge, vec!["0"]), (EdgeType::Negedge, vec!["5"])], "10", None)]
    #[case(vec![(EdgeType::Posedge, vec!["0"])], "10", Some("WAVEFORM clk edges must alternate in posedge and negedge pairs, got [posedge]"))]
    #[case(
        vec![(EdgeType::Posedge, vec!["5"]), (EdgeType::Negedge, vec!["5"])], "10",
        Some("WAVEFORM clk offsets must increase through the edge list, got [Decimal('5'), Decimal('5')]")
    )]
    #[case(vec![(EdgeType::Posedge, vec!["0"]), (EdgeType::Negedge, vec!["12"])], "10", Some("WAVEFORM clk offset 12 exceeds the period 10"))]
    fn waveform_checks_its_edges(
        #[case] edges: Vec<(EdgeType, Vec<&str>)>,
        #[case] period: &str,
        #[case] message: Option<&str>,
    ) {
        let edges = edges
            .into_iter()
            .map(|(edge, offsets)| WaveformEdge::new(edge, offsets.into_iter().map(n).collect()).unwrap())
            .collect();
        let result = Waveform::new("clk".into(), n(period), edges);
        assert_eq!(result.err().map(|e| e.0).as_deref(), message);
    }

    #[rstest]
    fn nochange_needs_a_control_edge() {
        let error = NoChange::new(
            timing("EN", None, None),
            timing("D", None, None),
            Values::default(),
            Values::default(),
        )
        .unwrap_err();
        assert_eq!(error.0, "NOCHANGE control port EN needs an edge, such as (posedge EN)");
    }

    #[rstest]
    #[case(
        PulseKind::Time,
        "PATHPULSE A Y reject limit (-1:-1:-1) is negative, but SDF types it as a value, which is zero or positive"
    )]
    #[case(
        PulseKind::Percent,
        "PATHPULSEPERCENT A Y reject limit (-1:-1:-1) is negative, but SDF types it as a value, which is zero or positive"
    )]
    fn pulse_limits_must_not_be_negative(#[case] kind: PulseKind, #[case] message: &str) {
        let error = PathPulse::new(kind, Some(("A".into(), "Y".into())), Values::uniform(n("-1")), None).unwrap_err();
        assert_eq!(error.0, message);
    }
}
