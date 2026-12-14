use crate::decimal::{opt_number, to_number};
use crate::delays::PyPortSpec;
use crate::enums::Member;
use crate::errors::model_error;
use crate::model::{ToPy, new_object};
use crate::values::PyValues;
use pyo3::prelude::*;
use sdf::{
    ConstraintPath, EdgeEnv, EdgeEnvKind, EdgeType, PathConstraint, PathSetConstraint, PathSetKind, PeriodConstraint,
    SkewConstraint, Slack, Waveform, WaveformEdge,
};

model! {
    /// A ``PATHCONSTRAINT`` over a path through two or more *ports*.
    ///
    /// An empty ``(NAME)`` reads as the name ``""``.  Fewer than two ports
    /// raise SDFModelError.
    struct PyPathConstraint(PathConstraint) as "PathConstraint" in "sdf_toolkit.core.timingenv";
    fields(e) { ports: &e.ports, rise: &e.rise, fall: &e.fall, name: &e.name }
    entry(Pathconstraint);
    {
        #[new]
        #[pyo3(signature = (*, ports, rise, fall, name = None))]
        fn new(ports: Vec<String>, rise: PyValues, fall: PyValues, name: Option<String>) -> PyResult<Self> {
            PathConstraint::new(ports, rise.0, fall.0, name)
                .map(Self)
                .map_err(model_error)
        }
    }
}

model! {
    /// One path of a ``SUM`` or ``DIFF``, from the port *start* to *end*.
    struct PyConstraintPath(ConstraintPath) as "ConstraintPath" in "sdf_toolkit.core.timingenv";
    fields(p) { start: &p.start, end: &p.end }
    {
        #[new]
        #[pyo3(signature = (*, start, end))]
        fn new(start: String, end: String) -> Self {
            Self(ConstraintPath { start, end })
        }
    }
}

impl ToPy for ConstraintPath {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        new_object(py, PyConstraintPath(self.clone()))
    }
}

fn path_set(
    kind: PathSetKind,
    paths: Vec<PyConstraintPath>,
    rise: PyValues,
    fall: Option<PyValues>,
) -> PyResult<PathSetConstraint> {
    let paths = paths.into_iter().map(|p| p.0).collect();
    PathSetConstraint::new(kind, paths, rise.0, fall.map(|f| f.0)).map_err(model_error)
}

model! {
    /// A ``SUM``: the delays along *paths* add up to less than the limit.
    ///
    /// *rise* bounds them for a rising transition at the path ends and *fall*
    /// for a falling one; with *fall* None, *rise* bounds both (OVI SDF 3.0
    /// p.3-38).  Fewer than two paths raise SDFModelError.
    struct PySumConstraint(PathSetConstraint) as "SumConstraint" in "sdf_toolkit.core.timingenv";
    fields(e) { paths: &e.paths, rise: &e.rise, fall: &e.fall }
    entry(Sum, pins);
    {
        #[new]
        #[pyo3(signature = (*, paths, rise, fall = None))]
        fn new(paths: Vec<PyConstraintPath>, rise: PyValues, fall: Option<PyValues>) -> PyResult<Self> {
            path_set(PathSetKind::Sum, paths, rise, fall).map(Self)
        }
    }
}

model! {
    /// A ``DIFF``: the delays along two paths differ by less than the limit.
    ///
    /// *rise* and *fall* read as in ``SumConstraint``.  Other than two
    /// paths, or a negative limit, raise SDFModelError.
    struct PyDiffConstraint(PathSetConstraint) as "DiffConstraint" in "sdf_toolkit.core.timingenv";
    fields(e) { paths: &e.paths, rise: &e.rise, fall: &e.fall }
    entry(Diff, pins);
    {
        #[new]
        #[pyo3(signature = (*, paths, rise, fall = None))]
        fn new(paths: Vec<PyConstraintPath>, rise: PyValues, fall: Option<PyValues>) -> PyResult<Self> {
            path_set(PathSetKind::Diff, paths, rise, fall).map(Self)
        }
    }
}

model! {
    /// A ``PERIODCONSTRAINT`` on the clock tree from *port*.
    ///
    /// *exception* names the instances the constraint leaves out; an empty
    /// ``(INSTANCE)`` reads as ``""``.  A negative limit raises SDFModelError.
    struct PyPeriodConstraint(PeriodConstraint) as "PeriodConstraint" in "sdf_toolkit.core.timingenv";
    fields(e) { port: &e.port, limit: &e.limit, exception: &e.exception }
    entry(Periodconstraint, pins);
    {
        #[new]
        #[pyo3(
            signature = (*, port, limit, exception = Vec::new()),
            text_signature = "(*, port, limit, exception=())"
        )]
        fn new(port: String, limit: PyValues, exception: Vec<String>) -> PyResult<Self> {
            PeriodConstraint::new(port, limit.0, exception)
                .map(Self)
                .map_err(model_error)
        }
    }
}

model! {
    /// A ``SKEWCONSTRAINT``: the largest skew across the net from *port*.
    ///
    /// A negative limit raises SDFModelError.
    struct PySkewConstraint(SkewConstraint) as "SkewConstraint" in "sdf_toolkit.core.timingenv";
    fields(e) { port: &e.port, limit: &e.limit }
    entry(Skewconstraint, pins);
    {
        #[new]
        #[pyo3(signature = (*, port, limit))]
        fn new(port: PyPortSpec, limit: PyValues) -> PyResult<Self> {
            SkewConstraint::new(port.0, limit.0)
                .map(Self)
                .map_err(model_error)
        }
    }
}

macro_rules! edge_env {
    ($class:ident, $name:literal, $kind:ident, $doc:literal) => {
        model! {
            #[doc = $doc]
            #[doc = ""]
            #[doc = "The times are relative to the *reference* edge, or to time 0 without"]
            #[doc = "one (OVI SDF 3.0 p.3-40).  A *reference* without an edge raises"]
            #[doc = "SDFModelError."]
            struct $class(EdgeEnv) as $name in "sdf_toolkit.core.timingenv";
            fields(e) {
                port: &e.port,
                earliest_rise: &e.earliest_rise,
                latest_rise: &e.latest_rise,
                earliest_fall: &e.earliest_fall,
                latest_fall: &e.latest_fall,
                reference: &e.reference,
            }
            entry($kind, pins);
            {
                #[new]
                #[pyo3(signature = (*, port, earliest_rise, latest_rise, earliest_fall, latest_fall, reference = None))]
                fn new(
                    port: String,
                    earliest_rise: PyValues,
                    latest_rise: PyValues,
                    earliest_fall: PyValues,
                    latest_fall: PyValues,
                    reference: Option<PyPortSpec>,
                ) -> PyResult<Self> {
                    let times = [earliest_rise.0, latest_rise.0, earliest_fall.0, latest_fall.0];
                    EdgeEnv::new(EdgeEnvKind::$kind, port, times, reference.map(|r| r.0))
                        .map(Self)
                        .map_err(model_error)
                }
            }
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

model! {
    /// A ``SLACK`` at *port*, with the clock *period* it was found at.
    ///
    /// The four slacks come in the order OVI SDF 3.0 p.3-43 gives.  A
    /// negative *period* raises SDFModelError.
    struct PySlack(Slack) as "Slack" in "sdf_toolkit.core.timingenv";
    fields(e) {
        port: &e.port,
        rise_setup: &e.rise_setup,
        fall_setup: &e.fall_setup,
        rise_hold: &e.rise_hold,
        fall_hold: &e.fall_hold,
        period: &e.period,
    }
    entry(Slack, pins);
    {
        #[new]
        #[pyo3(signature = (*, port, rise_setup, fall_setup, rise_hold, fall_hold, period = None))]
        fn new(
            port: String,
            rise_setup: PyValues,
            fall_setup: PyValues,
            rise_hold: PyValues,
            fall_hold: PyValues,
            period: Option<&Bound<'_, PyAny>>,
        ) -> PyResult<Self> {
            let slacks = [rise_setup.0, fall_setup.0, rise_hold.0, fall_hold.0];
            Slack::new(port, slacks, opt_number(period)?)
                .map(Self)
                .map_err(model_error)
        }
    }
}

model! {
    /// One edge of a ``WAVEFORM`` with its one or two offsets in the period.
    ///
    /// One offset places the edge; two bound the region it falls in, start
    /// first.  An edge other than posedge or negedge, or another offset
    /// count, raises SDFModelError.
    struct PyWaveformEdge(WaveformEdge) as "WaveformEdge" in "sdf_toolkit.core.timingenv", positional;
    fields(e) { edge: &e.edge, offsets: &e.offsets }
    {
        #[new]
        fn new(edge: Member<EdgeType>, offsets: Vec<Bound<'_, PyAny>>) -> PyResult<Self> {
            let offsets = offsets.iter().map(to_number).collect::<PyResult<_>>()?;
            WaveformEdge::new(edge.0, offsets).map(Self).map_err(model_error)
        }
    }
}

impl ToPy for WaveformEdge {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        new_object(py, PyWaveformEdge(self.clone()))
    }
}

model! {
    /// A ``WAVEFORM`` of *period* driven at *port*.
    ///
    /// The edges must be whole posedge and negedge pairs that alternate, with
    /// offsets that strictly increase through the edge list and stay within
    /// the period (OVI SDF 3.0 p.3-44); otherwise SDFModelError is raised.
    struct PyWaveform(Waveform) as "Waveform" in "sdf_toolkit.core.timingenv";
    fields(e) { port: &e.port, period: &e.period, edges: &e.edges }
    entry(Waveform, pins);
    {
        #[new]
        #[pyo3(signature = (*, port, period, edges))]
        fn new(port: String, period: &Bound<'_, PyAny>, edges: Vec<PyWaveformEdge>) -> PyResult<Self> {
            let edges = edges.into_iter().map(|e| e.0).collect();
            Waveform::new(port, to_number(period)?, edges)
                .map(Self)
                .map_err(model_error)
        }
    }
}
