use super::{ArcKey, Cond, TimingPortSpec, entry_kind};
use crate::enums::EntryType;
use crate::error::ModelError;
use crate::values::{Values, require_non_negative};

entry_kind!(LimitCheckKind { Setup => Setup, Hold => Hold, Recovery => Recovery, Removal => Removal });

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LimitCheck {
    pub kind: LimitCheckKind,
    pub data: TimingPortSpec,
    pub reference: TimingPortSpec,
    pub limit: Values,
}

entry_kind!(CondPairKind { SetupHold => Setuphold, Recrem => Recrem });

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

entry_kind!(OnePortKind { Width => Width, Period => Period });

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
