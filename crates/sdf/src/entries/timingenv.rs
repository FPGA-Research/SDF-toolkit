use super::{ArcKey, PortSpec, entry_kind};
use crate::enums::{EdgeType, EntryType};
use crate::error::ModelError;
use crate::number::{Number, decimal_str};
use crate::values::{Values, require_non_negative};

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

entry_kind!(PathSetKind { Sum => Sum, Diff => Diff });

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

entry_kind!(EdgeEnvKind { Arrival => Arrival, Departure => Departure });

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
