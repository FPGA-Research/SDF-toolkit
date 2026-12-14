use crate::enums::Member;
use crate::model::{ToPy, new_object};
use crate::values::{PyDelayValues, call_on_decimal};
use pyo3::prelude::*;
use sdf::{ArcKey, Cond, DelayCond, DelayMode, EdgeType, EntryType, Pin, PortSpec, Retain, TimingPortSpec};

model! {
    /// An SDF ``COND`` condition, with its optional ``QSTRING`` name.
    struct PyCond(Cond) as "Cond" in "sdf_toolkit.core.delays", positional;
    fields(c) { equation: &c.equation, name: &c.name }
    {
        #[new]
        #[pyo3(signature = (equation, name = None))]
        fn new(equation: String, name: Option<String>) -> Self {
            Self(Cond { equation, name })
        }
    }
}

model! {
    /// An SDF ``CONDELSE``: the arc applies when no ``COND`` of the path holds.
    struct PyCondElse(()) as "CondElse" in "sdf_toolkit.core.delays", positional;
    fields(_) {}
    {
        #[new]
        fn new() -> Self {
            Self(())
        }
    }
}

#[derive(FromPyObject)]
pub enum CondArg {
    Cond(PyCond),
    Else(PyCondElse),
}

impl From<CondArg> for DelayCond {
    fn from(cond: CondArg) -> Self {
        match cond {
            CondArg::Cond(cond) => Self::Cond(cond.0),
            CondArg::Else(_) => Self::Else,
        }
    }
}

pub fn delay_cond(cond: Option<CondArg>) -> Option<DelayCond> {
    cond.map(DelayCond::from)
}

impl ToPy for Cond {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        new_object(py, PyCond(self.clone()))
    }
}

impl ToPy for DelayCond {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Self::Cond(cond) => cond.to_py(py),
            Self::Else => new_object(py, PyCondElse(())),
        }
    }
}

fn edge(edge: Option<Member<EdgeType>>) -> Option<EdgeType> {
    edge.map(|e| e.0)
}

model! {
    /// A port with its optional edge identifier.
    struct PyPortSpec(PortSpec) as "PortSpec" in "sdf_toolkit.core.delays", positional;
    fields(p) { port: &p.port, edge: &p.edge }
    {
        #[new]
        #[pyo3(signature = (port, edge = None))]
        fn new(port: String, edge: Option<Member<EdgeType>>) -> Self {
            Self(PortSpec {
                port,
                edge: self::edge(edge),
            })
        }
    }
}

impl ToPy for PortSpec {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        new_object(py, PyPortSpec(self.clone()))
    }
}

model! {
    /// A timing check port (``port_tchk``) with its own optional ``COND``.
    struct PyTimingPortSpec(TimingPortSpec) as "TimingPortSpec" in "sdf_toolkit.core.delays", positional;
    fields(p) { port: &p.port, edge: &p.edge, cond: &p.cond }
    {
        #[new]
        #[pyo3(signature = (port, edge = None, cond = None))]
        fn new(port: String, edge: Option<Member<EdgeType>>, cond: Option<PyCond>) -> Self {
            Self(TimingPortSpec {
                port,
                edge: self::edge(edge),
                cond: cond.map(|c| c.0),
            })
        }
    }
}

impl ToPy for TimingPortSpec {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        new_object(py, PyTimingPortSpec(self.clone()))
    }
}

impl ToPy for Pin {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Self::Port(port) => port.to_py(py),
            Self::Timing(port) => port.to_py(py),
        }
    }
}

#[derive(FromPyObject)]
pub enum PinArg {
    Port(PyPortSpec),
    Timing(PyTimingPortSpec),
}

impl From<PinArg> for Pin {
    fn from(pin: PinArg) -> Self {
        match pin {
            PinArg::Port(port) => Self::Port(port.0),
            PinArg::Timing(port) => Self::Timing(port.0),
        }
    }
}

model! {
    /// An IOPATH ``RETAIN``: how long the output holds its old value.
    ///
    /// *delay* is a delval list whose positions are output transitions, as in
    /// the IOPATH delay, so a delval may carry pulse limits.  OVI SDF 3.0 sets
    /// no count; the parser applies the IEEE 1497 limit of 1 to 3.
    struct PyRetain(Retain) as "Retain" in "sdf_toolkit.core.delays", positional;
    fields(r) { delay: &r.delay }
    {
        #[new]
        fn new(delay: PyDelayValues) -> Self {
            Self(Retain { delay: delay.0 })
        }

        /// Apply *fn* to every present value, pulse limits included.
        fn map(&self, r#fn: &Bound<'_, PyAny>) -> PyResult<Self> {
            Ok(Self(Retain {
                delay: self.0.delay.try_map(call_on_decimal(r#fn))?,
            }))
        }
    }
}

impl ToPy for Retain {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        new_object(py, PyRetain(self.clone()))
    }
}

model! {
    /// Identity of a timing arc within one cell instance.
    ///
    /// Two entries with equal keys time the same arc.  ``scond`` and ``ccond``
    /// are the conditions of a SETUPHOLD or RECREM, and ``name`` is the
    /// ``NAME`` of a PATHCONSTRAINT or the identifier of a LABEL.
    struct PyArcKey(ArcKey) as "ArcKey" in "sdf_toolkit.core.delays", positional;
    fields(k) {
        r#type: &k.entry_type,
        pins: &k.pins,
        cond: &k.cond,
        mode: &k.mode,
        scond: &k.scond,
        ccond: &k.ccond,
        name: &k.name,
    }
    {
        #[new]
        #[pyo3(signature = (r#type, pins, cond, mode, scond = None, ccond = None, name = None))]
        #[allow(clippy::too_many_arguments)]
        fn new(
            r#type: Member<EntryType>,
            pins: Vec<PinArg>,
            cond: Option<CondArg>,
            mode: Option<Member<DelayMode>>,
            scond: Option<PyCond>,
            ccond: Option<PyCond>,
            name: Option<String>,
        ) -> Self {
            Self(ArcKey {
                entry_type: r#type.0,
                pins: pins.into_iter().map(Pin::from).collect(),
                cond: delay_cond(cond),
                mode: mode.map(|m| m.0),
                scond: scond.map(|c| c.0),
                ccond: ccond.map(|c| c.0),
                name,
            })
        }

        /// Write the key in an SDF-like form, for reports.
        fn __str__(&self) -> String {
            self.0.to_string()
        }
    }
}
