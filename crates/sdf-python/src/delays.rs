use crate::enums::Member;
use crate::errors::model_error;
use crate::model::{ToPy, Unwrap, new_object};
use crate::values::{PyDelayValues, PyValues, call_on_decimal};
use pyo3::prelude::*;
use sdf::{
    ArcKey, Cond, DelayCond, DelayMode, Device, EdgeType, EntryType, Interconnect, Iopath, NetDelay, PathPulse, Pin,
    PortDelay, PortSpec, PulseKind, Retain, TimingPortSpec,
};

model! {
    /// An SDF ``COND`` condition, with its optional ``QSTRING`` name.
    struct PyCond(Cond) as "Cond" in "sdf_toolkit.core.delays", positional;
    fields(c) { equation: &c.equation, name: &c.name }
    impl ToPy;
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

impl Unwrap for CondArg {
    type Output = DelayCond;
    fn unwrap_py(self) -> DelayCond {
        match self {
            Self::Cond(cond) => DelayCond::Cond(cond.0),
            Self::Else(_) => DelayCond::Else,
        }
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

model! {
    /// A port with its optional edge identifier.
    struct PyPortSpec(PortSpec) as "PortSpec" in "sdf_toolkit.core.delays", positional;
    fields(p) { port: &p.port, edge: &p.edge }
    impl ToPy;
    {
        #[new]
        #[pyo3(signature = (port, edge = None))]
        fn new(port: String, edge: Option<Member<EdgeType>>) -> Self {
            Self(PortSpec {
                port,
                edge: edge.unwrap_py(),
            })
        }
    }
}

model! {
    /// A timing check port (``port_tchk``) with its own optional ``COND``.
    struct PyTimingPortSpec(TimingPortSpec) as "TimingPortSpec" in "sdf_toolkit.core.delays", positional;
    fields(p) { port: &p.port, edge: &p.edge, cond: &p.cond }
    impl ToPy;
    {
        #[new]
        #[pyo3(signature = (port, edge = None, cond = None))]
        fn new(port: String, edge: Option<Member<EdgeType>>, cond: Option<PyCond>) -> Self {
            Self(TimingPortSpec {
                port,
                edge: edge.unwrap_py(),
                cond: cond.unwrap_py(),
            })
        }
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

impl Unwrap for PinArg {
    type Output = Pin;
    fn unwrap_py(self) -> Pin {
        match self {
            Self::Port(port) => Pin::Port(port.0),
            Self::Timing(port) => Pin::Timing(port.0),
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
    impl ToPy;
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
                pins: pins.unwrap_py(),
                cond: cond.unwrap_py(),
                mode: mode.unwrap_py(),
                scond: scond.unwrap_py(),
                ccond: ccond.unwrap_py(),
                name,
            })
        }

        /// Write the key in an SDF-like form, for reports.
        fn __str__(&self) -> String {
            self.0.to_string()
        }
    }
}

model! {
    /// An ``IOPATH`` delay from an input port to an output port.
    ///
    /// *retain* holds the ``RETAIN`` entries in file order.
    struct PyIopath(Iopath) as "Iopath" in "sdf_toolkit.core.delays";
    fields(e) {
        mode: &e.mode,
        delay: &e.delay,
        cond: &e.cond,
        input: &e.input,
        output: &e.output,
        retain: &e.retain,
    }
    entry(Iopath, pins);
    {
        #[new]
        #[pyo3(
            signature = (*, mode, delay, cond = None, input, output, retain = Vec::new()),
            text_signature = "(*, mode, delay, cond=None, input, output, retain=())"
        )]
        fn new(
            mode: Member<DelayMode>,
            delay: PyDelayValues,
            cond: Option<CondArg>,
            input: PyPortSpec,
            output: PyPortSpec,
            retain: Vec<PyRetain>,
        ) -> Self {
            Self(Iopath {
                mode: mode.0,
                delay: delay.0,
                cond: cond.unwrap_py(),
                input: input.0,
                output: output.0,
                retain: retain.unwrap_py(),
            })
        }
    }
}

macro_rules! delay_entry {
    (
        $(#[doc = $doc:literal])*
        struct $class:ident($inner:ident) as $name:literal, $etype:ident;
        $($field:ident: $ty:ty),+
    ) => {
        model! {
            $(#[doc = $doc])*
            struct $class($inner) as $name in "sdf_toolkit.core.delays";
            fields(e) { mode: &e.mode, delay: &e.delay, cond: &e.cond, $($field: &e.$field),+ }
            entry($etype, pins);
            {
                #[new]
                #[pyo3(signature = (*, mode, delay, cond = None, $($field),+))]
                fn new(mode: Member<DelayMode>, delay: PyDelayValues, cond: Option<CondArg>, $($field: $ty),+) -> Self {
                    Self($inner {
                        mode: mode.0,
                        delay: delay.0,
                        cond: cond.unwrap_py(),
                        $($field: $field.unwrap_py()),+
                    })
                }
            }
        }
    };
}

delay_entry! {
    /// A ``PORT`` delay on an input port, with its driver left implicit.
    struct PyPort(PortDelay) as "Port", Port;
    port: PyPortSpec
}

delay_entry! {
    /// An ``INTERCONNECT`` delay from a source port to a load port.
    struct PyInterconnect(Interconnect) as "Interconnect", Interconnect;
    source: PyPortSpec, load: PyPortSpec
}

delay_entry! {
    /// A ``DEVICE`` delay; without an output port it applies to every output.
    struct PyDevice(Device) as "Device", Device;
    output: Option<PyPortSpec>
}

delay_entry! {
    /// A ``NETDELAY`` from every source to every load of the net *net*.
    struct PyNetDelay(NetDelay) as "NetDelay", Netdelay;
    net: String
}

macro_rules! path_pulse {
    ($(#[doc = $doc:literal])* struct $class:ident as $name:literal, $kind:ident, $etype:ident;) => {
        model! {
            $(#[doc = $doc])*
            struct $class(PathPulse) as $name in "sdf_toolkit.core.delays";
            fields(e) { path: &e.path, reject: &e.reject, error: &e.error }
            entry($etype, pins);
            {
                #[new]
                #[pyo3(signature = (*, path, reject, error = None))]
                fn new(path: Option<(String, String)>, reject: PyValues, error: Option<PyValues>) -> PyResult<Self> {
                    PathPulse::new(PulseKind::$kind, path, reject.0, error.unwrap_py())
                        .map(Self)
                        .map_err(model_error)
                }
            }
        }
    };
}

path_pulse! {
    /// A ``PATHPULSE``: pulse rejection and X limits as times.
    ///
    /// Without *path* the entry covers every IOPATH of the cell.  It has no
    /// mode, since it sits beside the ``ABSOLUTE`` and ``INCREMENT`` blocks.
    /// A negative limit raises SDFModelError.
    struct PyPathPulse as "PathPulse", Time, Pathpulse;
}

path_pulse! {
    /// A ``PATHPULSEPERCENT``: the limits as percentages of the path delay.
    ///
    /// Without *path* the entry covers every IOPATH of the cell.  A negative
    /// limit raises SDFModelError.
    struct PyPathPulsePercent as "PathPulsePercent", Percent, Pathpulsepercent;
}
