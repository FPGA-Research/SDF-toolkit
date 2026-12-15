mod checks;
mod delays;
mod ports;
mod timingenv;

pub use checks::*;
pub use delays::*;
pub use ports::*;
pub use timingenv::*;

use crate::enums::{DelayMode, EntryType};

/// An enum that tells apart the entry types one struct stands for.
macro_rules! entry_kind {
    ($name:ident { $($variant:ident => $entry_type:ident),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant,)*
        }

        impl $name {
            pub const fn entry_type(self) -> EntryType {
                match self {
                    $(Self::$variant => EntryType::$entry_type,)*
                }
            }
        }
    };
}
use entry_kind;

macro_rules! entries {
    ($($variant:ident($payload:ty)),* $(,)?) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub enum Entry {
            $($variant($payload),)*
        }

        $(impl From<$payload> for Entry {
            fn from(entry: $payload) -> Self {
                Self::$variant(entry)
            }
        })*
    };
}

entries!(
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
