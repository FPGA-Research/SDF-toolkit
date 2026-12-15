use crate::enums::{DelayMode, EdgeType, EntryType};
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
    pub(super) fn of(entry_type: EntryType, pins: Vec<Pin>) -> Self {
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

    pub(super) fn of_ports(entry_type: EntryType, ports: impl IntoIterator<Item = PortSpec>) -> Self {
        Self::of(entry_type, ports.into_iter().map(Pin::Port).collect())
    }

    pub(super) fn of_timing_ports(entry_type: EntryType, ports: impl IntoIterator<Item = TimingPortSpec>) -> Self {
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
