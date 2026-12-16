use super::{ArcKey, DelayCond, PortSpec, entry_kind};
use crate::enums::{DelayMode, EntryType};
use crate::error::ModelError;
use crate::values::{DelayValues, Values, require_non_negative};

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

entry_kind!(PulseKind { Time => Pathpulse, Percent => Pathpulsepercent });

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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Label {
    pub name: String,
    pub mode: DelayMode,
    pub delay: DelayValues,
}
