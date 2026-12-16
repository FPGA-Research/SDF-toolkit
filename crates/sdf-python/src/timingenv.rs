use crate::decimal::{PyNumber, to_number};
use crate::delays::PyPortSpec;
use crate::enums::Member;
use crate::errors::model_error;
use crate::values::PyValues;
use pyo3::prelude::*;
use sdf::{
    ConstraintPath, EdgeEnv, EdgeEnvKind, EdgeType, PathConstraint, PathSetConstraint, PathSetKind, PeriodConstraint,
    SkewConstraint, Slack, Waveform, WaveformEdge,
};

entry! {
    /// A ``PATHCONSTRAINT`` over a path through two or more *ports*.
    ///
    /// An empty ``(NAME)`` reads as the name ``""``.  Fewer than two ports
    /// raise SDFModelError.
    struct PyPathConstraint(PathConstraint) as "PathConstraint" in "sdf_toolkit.core.timingenv", Pathconstraint;
    { ports: Vec<String>, rise: PyValues, fall: PyValues, name: Option<String> = None }
    => PathConstraint::new(ports, rise, fall, name)
}

model! {
    /// One path of a ``SUM`` or ``DIFF``, from the port *start* to *end*.
    struct PyConstraintPath(ConstraintPath) as "ConstraintPath" in "sdf_toolkit.core.timingenv";
    fields(p) { start: &p.start, end: &p.end }
    impl ToPy;
    {
        #[new]
        #[pyo3(signature = (*, start, end))]
        fn new(start: String, end: String) -> Self {
            Self(ConstraintPath { start, end })
        }
    }
}

macro_rules! path_set {
    ($(#[doc = $doc:literal])* struct $class:ident as $name:literal, $kind:ident;) => {
        entry! {
            $(#[doc = $doc])*
            struct $class(PathSetConstraint) as $name in "sdf_toolkit.core.timingenv", $kind, pins;
            { paths: Vec<PyConstraintPath>, rise: PyValues, fall: Option<PyValues> = None }
            => PathSetConstraint::new(PathSetKind::$kind, paths, rise, fall)
        }
    };
}

path_set! {
    /// A ``SUM``: the delays along *paths* add up to less than the limit.
    ///
    /// *rise* bounds them for a rising transition at the path ends and *fall*
    /// for a falling one; with *fall* None, *rise* bounds both (OVI SDF 3.0
    /// p.3-38).  Fewer than two paths raise SDFModelError.
    struct PySumConstraint as "SumConstraint", Sum;
}

path_set! {
    /// A ``DIFF``: the delays along two paths differ by less than the limit.
    ///
    /// *rise* and *fall* read as in ``SumConstraint``.  Other than two
    /// paths, or a negative limit, raise SDFModelError.
    struct PyDiffConstraint as "DiffConstraint", Diff;
}

entry! {
    /// A ``PERIODCONSTRAINT`` on the clock tree from *port*.
    ///
    /// *exception* names the instances the constraint leaves out; an empty
    /// ``(INSTANCE)`` reads as ``""``.  A negative limit raises SDFModelError.
    struct PyPeriodConstraint(PeriodConstraint) as "PeriodConstraint" in "sdf_toolkit.core.timingenv",
        Periodconstraint, pins;
    { port: String, limit: PyValues, exception: Vec<String> = Vec::new() }
    text_signature "(*, port, limit, exception=())"
    => PeriodConstraint::new(port, limit, exception)
}

entry! {
    /// A ``SKEWCONSTRAINT``: the largest skew across the net from *port*.
    ///
    /// A negative limit raises SDFModelError.
    struct PySkewConstraint(SkewConstraint) as "SkewConstraint" in "sdf_toolkit.core.timingenv", Skewconstraint, pins;
    { port: PyPortSpec, limit: PyValues }
    => SkewConstraint::new(port, limit)
}

macro_rules! edge_env {
    ($class:ident, $name:literal, $kind:ident, $doc:literal) => {
        entry! {
            #[doc = $doc]
            #[doc = ""]
            #[doc = "The times are relative to the *reference* edge, or to time 0 without"]
            #[doc = "one (OVI SDF 3.0 p.3-40).  A *reference* without an edge raises"]
            #[doc = "SDFModelError."]
            struct $class(EdgeEnv) as $name in "sdf_toolkit.core.timingenv", $kind, pins;
            {
                port: String,
                earliest_rise: PyValues,
                latest_rise: PyValues,
                earliest_fall: PyValues,
                latest_fall: PyValues,
                reference: Option<PyPortSpec> = None,
            }
            => EdgeEnv::new(EdgeEnvKind::$kind, port, [earliest_rise, latest_rise, earliest_fall, latest_fall], reference)
        }
    };
}

edge_env!(
    PyArrival,
    "Arrival",
    Arrival,
    "An ``ARRIVAL`` time at a primary input or internal port."
);
edge_env!(
    PyDeparture,
    "Departure",
    Departure,
    "A ``DEPARTURE`` time at a primary output or internal port."
);

entry! {
    /// A ``SLACK`` at *port*, with the clock *period* it was found at.
    ///
    /// The four slacks come in the order OVI SDF 3.0 p.3-43 gives.  A
    /// negative *period* raises SDFModelError.
    struct PySlack(Slack) as "Slack" in "sdf_toolkit.core.timingenv", Slack, pins;
    {
        port: String,
        rise_setup: PyValues,
        fall_setup: PyValues,
        rise_hold: PyValues,
        fall_hold: PyValues,
        period: Option<PyNumber> = None,
    }
    => Slack::new(port, [rise_setup, fall_setup, rise_hold, fall_hold], period)
}

model! {
    /// One edge of a ``WAVEFORM`` with its one or two offsets in the period.
    ///
    /// One offset places the edge; two bound the region it falls in, start
    /// first.  An edge other than posedge or negedge, or another offset
    /// count, raises SDFModelError.
    struct PyWaveformEdge(WaveformEdge) as "WaveformEdge" in "sdf_toolkit.core.timingenv", positional;
    fields(e) { edge: &e.edge, offsets: &e.offsets }
    impl ToPy;
    {
        #[new]
        fn new(edge: Member<EdgeType>, offsets: Vec<Bound<'_, PyAny>>) -> PyResult<Self> {
            let offsets = offsets.iter().map(to_number).collect::<PyResult<_>>()?;
            WaveformEdge::new(edge.0, offsets).map(Self).map_err(model_error)
        }
    }
}

entry! {
    /// A ``WAVEFORM`` of *period* driven at *port*.
    ///
    /// The edges must be whole posedge and negedge pairs that alternate, with
    /// offsets that strictly increase through the edge list and stay within
    /// the period (OVI SDF 3.0 p.3-44); otherwise SDFModelError is raised.
    struct PyWaveform(Waveform) as "Waveform" in "sdf_toolkit.core.timingenv", Waveform, pins;
    { port: String, period: PyNumber, edges: Vec<PyWaveformEdge> }
    => Waveform::new(port, period, edges)
}
