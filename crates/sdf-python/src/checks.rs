use crate::delays::{PyCond, PyTimingPortSpec};
use crate::values::PyValues;
use sdf::{
    BidirectSkew, CondPairCheck, CondPairKind, LimitCheck, LimitCheckKind, NoChange, OnePortCheck, OnePortKind, Skew,
};

macro_rules! limit_check {
    ($class:ident, $name:literal, $kind:ident, $doc:literal) => {
        entry! {
            #[doc = $doc]
            struct $class(LimitCheck) as $name in "sdf_toolkit.core.checks", $kind, pins;
            { data: PyTimingPortSpec, reference: PyTimingPortSpec, limit: PyValues }
            => Ok(LimitCheck { kind: LimitCheckKind::$kind, data, reference, limit })
        }
    };
}

limit_check!(PySetup, "Setup", Setup, "A ``SETUP`` check.");
limit_check!(PyHold, "Hold", Hold, "A ``HOLD`` check.");
limit_check!(PyRecovery, "Recovery", Recovery, "A ``RECOVERY`` check.");
limit_check!(PyRemoval, "Removal", Removal, "A ``REMOVAL`` check.");

macro_rules! cond_pair_check {
    ($class:ident, $name:literal, $kind:ident, $entry_type:ident, $first:ident, $second:ident, $doc:literal) => {
        entry! {
            #[doc = $doc]
            #[doc = ""]
            #[doc = "``scond`` conditions the stamp event and ``ccond`` the check event"]
            #[doc = "(IEEE 1497).  A port ``COND`` beside either raises SDFModelError."]
            struct $class(CondPairCheck) as $name in "sdf_toolkit.core.checks", $entry_type, pins;
            {
                data: PyTimingPortSpec,
                reference: PyTimingPortSpec,
                scond: Option<PyCond> = None,
                ccond: Option<PyCond> = None,
                $first: PyValues as first,
                $second: PyValues as second,
            }
            => CondPairCheck::new(CondPairKind::$kind, data, reference, $first, $second, scond, ccond)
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

entry! {
    /// A ``SKEW`` check: *limit* is the largest delay from *stamp* to *check*.
    ///
    /// OVI SDF 3.0 p.3-33 makes the first port the stamp event and the second
    /// the check event.
    struct PySkew(Skew) as "Skew" in "sdf_toolkit.core.checks", Skew, pins;
    { stamp: PyTimingPortSpec, check: PyTimingPortSpec, limit: PyValues }
    => Ok(Skew { stamp, check, limit })
}

entry! {
    /// A ``BIDIRECTSKEW`` check: a ``SKEW`` that either port may start.
    ///
    /// *first_limit* bounds the skew when *first* transitions first, and
    /// *second_limit* when *second* does (P1497 Draft 0.10 5.5.11).  A
    /// negative limit raises SDFModelError.
    struct PyBidirectSkew(BidirectSkew) as "BidirectSkew" in "sdf_toolkit.core.checks", Bidirectskew, pins;
    { first: PyTimingPortSpec, second: PyTimingPortSpec, first_limit: PyValues, second_limit: PyValues }
    => BidirectSkew::new(first, second, first_limit, second_limit)
}

entry! {
    /// A ``NOCHANGE`` check: *data* holds stable around a pulse on *control*.
    ///
    /// The window opens *setup* before the *control* edge and closes *hold*
    /// after the opposite edge (OVI SDF 3.0 p.3-35).  A *control* port
    /// without an edge raises SDFModelError.
    struct PyNoChange(NoChange) as "NoChange" in "sdf_toolkit.core.checks", Nochange, pins;
    { control: PyTimingPortSpec, data: PyTimingPortSpec, setup: PyValues, hold: PyValues }
    => NoChange::new(control, data, setup, hold)
}

macro_rules! one_port_check {
    ($class:ident, $name:literal, $kind:ident, $doc:literal) => {
        entry! {
            #[doc = $doc]
            struct $class(OnePortCheck) as $name in "sdf_toolkit.core.checks", $kind, pins;
            { port: PyTimingPortSpec, limit: PyValues }
            => OnePortCheck::new(OnePortKind::$kind, port, limit)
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
