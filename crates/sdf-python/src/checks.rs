use crate::delays::{PyCond, PyTimingPortSpec};
use crate::errors::model_error;
use crate::values::PyValues;
use pyo3::prelude::*;
use sdf::{
    BidirectSkew, CondPairCheck, CondPairKind, LimitCheck, LimitCheckKind, NoChange, OnePortCheck, OnePortKind, Skew,
};

macro_rules! limit_check {
    ($class:ident, $name:literal, $kind:ident, $doc:literal) => {
        model! {
            #[doc = $doc]
            struct $class(LimitCheck) as $name in "sdf_toolkit.core.checks";
            fields(c) { data: &c.data, reference: &c.reference, limit: &c.limit }
            entry($kind, pins);
            {
                #[new]
                #[pyo3(signature = (*, data, reference, limit))]
                fn new(data: PyTimingPortSpec, reference: PyTimingPortSpec, limit: PyValues) -> Self {
                    Self(LimitCheck {
                        kind: LimitCheckKind::$kind,
                        data: data.0,
                        reference: reference.0,
                        limit: limit.0,
                    })
                }
            }
        }
    };
}

limit_check!(PySetup, "Setup", Setup, "A ``SETUP`` check.");
limit_check!(PyHold, "Hold", Hold, "A ``HOLD`` check.");
limit_check!(PyRecovery, "Recovery", Recovery, "A ``RECOVERY`` check.");
limit_check!(PyRemoval, "Removal", Removal, "A ``REMOVAL`` check.");

macro_rules! cond_pair_check {
    ($class:ident, $name:literal, $kind:ident, $entry_type:ident, $first:ident, $second:ident, $doc:literal) => {
        model! {
            #[doc = $doc]
            #[doc = ""]
            #[doc = "``scond`` conditions the stamp event and ``ccond`` the check event"]
            #[doc = "(IEEE 1497).  A port ``COND`` beside either raises SDFModelError."]
            struct $class(CondPairCheck) as $name in "sdf_toolkit.core.checks";
            fields(c) {
                data: &c.data,
                reference: &c.reference,
                scond: &c.scond,
                ccond: &c.ccond,
                $first: &c.first,
                $second: &c.second,
            }
            entry($entry_type, pins);
            {
                #[new]
                #[pyo3(signature = (*, data, reference, scond = None, ccond = None, $first, $second))]
                fn new(
                    data: PyTimingPortSpec,
                    reference: PyTimingPortSpec,
                    scond: Option<PyCond>,
                    ccond: Option<PyCond>,
                    $first: PyValues,
                    $second: PyValues,
                ) -> PyResult<Self> {
                    CondPairCheck::new(
                        CondPairKind::$kind,
                        data.0,
                        reference.0,
                        $first.0,
                        $second.0,
                        scond.map(|c| c.0),
                        ccond.map(|c| c.0),
                    )
                    .map(Self)
                    .map_err(model_error)
                }
            }
        }
    };
}

cond_pair_check!(
    PySetupHold,
    "SetupHold",
    SetupHold,
    Setuphold,
    setup,
    hold,
    "A ``SETUPHOLD`` check with its setup and hold limits."
);
cond_pair_check!(
    PyRecrem,
    "Recrem",
    Recrem,
    Recrem,
    recovery,
    removal,
    "A ``RECREM`` check with its recovery and removal limits."
);

model! {
    /// A ``SKEW`` check: *limit* is the largest delay from *stamp* to *check*.
    ///
    /// OVI SDF 3.0 p.3-33 makes the first port the stamp event and the second
    /// the check event.
    struct PySkew(Skew) as "Skew" in "sdf_toolkit.core.checks";
    fields(c) { stamp: &c.stamp, check: &c.check, limit: &c.limit }
    entry(Skew, pins);
    {
        #[new]
        #[pyo3(signature = (*, stamp, check, limit))]
        fn new(stamp: PyTimingPortSpec, check: PyTimingPortSpec, limit: PyValues) -> Self {
            Self(Skew {
                stamp: stamp.0,
                check: check.0,
                limit: limit.0,
            })
        }
    }
}

model! {
    /// A ``BIDIRECTSKEW`` check: a ``SKEW`` that either port may start.
    ///
    /// *first_limit* bounds the skew when *first* transitions first, and
    /// *second_limit* when *second* does (P1497 Draft 0.10 5.5.11).  A
    /// negative limit raises SDFModelError.
    struct PyBidirectSkew(BidirectSkew) as "BidirectSkew" in "sdf_toolkit.core.checks";
    fields(c) { first: &c.first, second: &c.second, first_limit: &c.first_limit, second_limit: &c.second_limit }
    entry(Bidirectskew, pins);
    {
        #[new]
        #[pyo3(signature = (*, first, second, first_limit, second_limit))]
        fn new(
            first: PyTimingPortSpec,
            second: PyTimingPortSpec,
            first_limit: PyValues,
            second_limit: PyValues,
        ) -> PyResult<Self> {
            BidirectSkew::new(first.0, second.0, first_limit.0, second_limit.0)
                .map(Self)
                .map_err(model_error)
        }
    }
}

model! {
    /// A ``NOCHANGE`` check: *data* holds stable around a pulse on *control*.
    ///
    /// The window opens *setup* before the *control* edge and closes *hold*
    /// after the opposite edge (OVI SDF 3.0 p.3-35).  A *control* port
    /// without an edge raises SDFModelError.
    struct PyNoChange(NoChange) as "NoChange" in "sdf_toolkit.core.checks";
    fields(c) { control: &c.control, data: &c.data, setup: &c.setup, hold: &c.hold }
    entry(Nochange, pins);
    {
        #[new]
        #[pyo3(signature = (*, control, data, setup, hold))]
        fn new(control: PyTimingPortSpec, data: PyTimingPortSpec, setup: PyValues, hold: PyValues) -> PyResult<Self> {
            NoChange::new(control.0, data.0, setup.0, hold.0)
                .map(Self)
                .map_err(model_error)
        }
    }
}

macro_rules! one_port_check {
    ($class:ident, $name:literal, $kind:ident, $doc:literal) => {
        model! {
            #[doc = $doc]
            struct $class(OnePortCheck) as $name in "sdf_toolkit.core.checks";
            fields(c) { port: &c.port, limit: &c.limit }
            entry($kind, pins);
            {
                #[new]
                #[pyo3(signature = (*, port, limit))]
                fn new(port: PyTimingPortSpec, limit: PyValues) -> PyResult<Self> {
                    OnePortCheck::new(OnePortKind::$kind, port.0, limit.0)
                        .map(Self)
                        .map_err(model_error)
                }
            }
        }
    };
}

one_port_check!(
    PyWidth,
    "Width",
    Width,
    "A ``WIDTH`` check; a negative limit raises SDFModelError."
);
one_port_check!(
    PyPeriod,
    "Period",
    Period,
    "A ``PERIOD`` check; a negative limit raises SDFModelError."
);
