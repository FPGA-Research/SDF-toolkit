use crate::classes::Classes;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use sdf::number::decimal_str;
use sdf::{
    CondPairKind, DelayCond, DelayValues, Delval, EdgeEnvKind, Entry, Header, LimitCheckKind, Number, OnePortKind,
    PathSetKind, PortSpec, PulseKind, PulseLimits, SdfFile, Timescale, TimingPortSpec, Values,
};
use std::collections::HashMap;

type Field<'py> = (&'static str, Bound<'py, PyAny>);

pub struct ToPython<'py> {
    py: Python<'py>,
    classes: Classes<'py>,
    decimals: HashMap<String, Bound<'py, PyAny>>,
}

impl<'py> ToPython<'py> {
    pub fn new(py: Python<'py>) -> PyResult<Self> {
        Ok(Self {
            py,
            classes: Classes::load(py)?,
            decimals: HashMap::new(),
        })
    }

    fn call(&self, class: &Bound<'py, PyAny>, fields: Vec<Field<'py>>) -> PyResult<Bound<'py, PyAny>> {
        let kwargs = PyDict::new(self.py);
        for (name, value) in fields {
            kwargs.set_item(name, value)?;
        }
        class.call((), Some(&kwargs))
    }

    fn none(&self) -> Bound<'py, PyAny> {
        self.py.None().into_bound(self.py)
    }

    fn str(&self, text: &str) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyString::new(self.py, text).into_any())
    }

    fn opt_str(&self, text: Option<&str>) -> PyResult<Bound<'py, PyAny>> {
        text.map_or_else(|| Ok(self.none()), |t| self.str(t))
    }

    fn tuple(&self, items: Vec<Bound<'py, PyAny>>) -> PyResult<Bound<'py, PyAny>> {
        PyTuple::new(self.py, items).map(Bound::into_any)
    }

    fn enum_member(&self, class: &Bound<'py, PyAny>, value: &str) -> PyResult<Bound<'py, PyAny>> {
        class.call1((value,))
    }

    fn decimal(&mut self, value: &Number) -> PyResult<Bound<'py, PyAny>> {
        let text = decimal_str(value);
        if let Some(cached) = self.decimals.get(&text) {
            return Ok(cached.clone());
        }
        let decimal = self.classes.decimal.call1((text.as_str(),))?;
        self.decimals.insert(text, decimal.clone());
        Ok(decimal)
    }

    fn opt_decimal(&mut self, value: Option<&Number>) -> PyResult<Bound<'py, PyAny>> {
        match value {
            Some(value) => self.decimal(value),
            None => Ok(self.none()),
        }
    }

    fn values(&mut self, values: &Values) -> PyResult<Bound<'py, PyAny>> {
        let fields = vec![
            ("min", self.opt_decimal(values.min.as_ref())?),
            ("typ", self.opt_decimal(values.typ.as_ref())?),
            ("max", self.opt_decimal(values.max.as_ref())?),
        ];
        self.call(&self.classes.values, fields)
    }

    fn opt_values(&mut self, values: Option<&Values>) -> PyResult<Bound<'py, PyAny>> {
        match values {
            Some(values) => self.values(values),
            None => Ok(self.none()),
        }
    }

    fn pulse_limits(&mut self, limits: &PulseLimits) -> PyResult<Bound<'py, PyAny>> {
        let fields = vec![
            ("reject", self.values(&limits.reject)?),
            ("error", self.opt_values(limits.error.as_ref())?),
        ];
        self.call(&self.classes.pulse_limits, fields)
    }

    fn delay(&mut self, delay: &DelayValues) -> PyResult<Bound<'py, PyAny>> {
        let rvalues = delay.rvalues().map(|v| self.values(v)).collect::<PyResult<Vec<_>>>()?;
        let limits = if delay.has_limits() {
            let items = delay
                .delvals()
                .iter()
                .map(|Delval { limits, .. }| match limits {
                    Some(limits) => self.pulse_limits(limits),
                    None => Ok(self.none()),
                })
                .collect::<PyResult<Vec<_>>>()?;
            self.tuple(items)?
        } else {
            self.none()
        };
        let fields = vec![("rvalues", self.tuple(rvalues)?), ("limits", limits)];
        self.call(&self.classes.delay_values, fields)
    }

    fn cond(&self, cond: &sdf::Cond) -> PyResult<Bound<'py, PyAny>> {
        let fields = vec![
            ("equation", self.str(&cond.equation)?),
            ("name", self.opt_str(cond.name.as_deref())?),
        ];
        self.call(&self.classes.cond, fields)
    }

    fn opt_cond(&self, cond: Option<&sdf::Cond>) -> PyResult<Bound<'py, PyAny>> {
        cond.map_or_else(|| Ok(self.none()), |c| self.cond(c))
    }

    fn delay_cond(&self, cond: Option<&DelayCond>) -> PyResult<Bound<'py, PyAny>> {
        match cond {
            None => Ok(self.none()),
            Some(DelayCond::Cond(cond)) => self.cond(cond),
            Some(DelayCond::Else) => self.classes.cond_else.call0(),
        }
    }

    fn edge(&self, edge: Option<sdf::EdgeType>) -> PyResult<Bound<'py, PyAny>> {
        edge.map_or_else(
            || Ok(self.none()),
            |e| self.enum_member(&self.classes.edge_type, e.as_ref()),
        )
    }

    fn port_spec(&self, port: &PortSpec) -> PyResult<Bound<'py, PyAny>> {
        let fields = vec![("port", self.str(&port.port)?), ("edge", self.edge(port.edge)?)];
        self.call(&self.classes.port_spec, fields)
    }

    fn opt_port_spec(&self, port: Option<&PortSpec>) -> PyResult<Bound<'py, PyAny>> {
        port.map_or_else(|| Ok(self.none()), |p| self.port_spec(p))
    }

    fn timing_port(&self, port: &TimingPortSpec) -> PyResult<Bound<'py, PyAny>> {
        let fields = vec![
            ("port", self.str(&port.port)?),
            ("edge", self.edge(port.edge)?),
            ("cond", self.opt_cond(port.cond.as_ref())?),
        ];
        self.call(&self.classes.timing_port_spec, fields)
    }

    fn strings(&self, items: &[String]) -> PyResult<Bound<'py, PyAny>> {
        self.tuple(items.iter().map(|s| self.str(s)).collect::<PyResult<_>>()?)
    }

    fn delay_fields(
        &mut self,
        mode: sdf::DelayMode,
        delay: &DelayValues,
        cond: Option<&DelayCond>,
    ) -> PyResult<Vec<Field<'py>>> {
        Ok(vec![
            ("mode", self.enum_member(&self.classes.delay_mode, mode.as_ref())?),
            ("delay", self.delay(delay)?),
            ("cond", self.delay_cond(cond)?),
        ])
    }

    fn entry(&mut self, entry: &Entry) -> PyResult<Bound<'py, PyAny>> {
        let (class, fields) = match entry {
            Entry::Iopath(e) => {
                let mut fields = self.delay_fields(e.mode, &e.delay, e.cond.as_ref())?;
                let retain = e
                    .retain
                    .iter()
                    .map(|r| {
                        let delay = self.delay(&r.delay)?;
                        self.call(&self.classes.retain, vec![("delay", delay)])
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                fields.extend([
                    ("input", self.port_spec(&e.input)?),
                    ("output", self.port_spec(&e.output)?),
                    ("retain", self.tuple(retain)?),
                ]);
                (self.classes.iopath.clone(), fields)
            }
            Entry::Port(e) => {
                let mut fields = self.delay_fields(e.mode, &e.delay, e.cond.as_ref())?;
                fields.push(("port", self.port_spec(&e.port)?));
                (self.classes.port.clone(), fields)
            }
            Entry::Interconnect(e) => {
                let mut fields = self.delay_fields(e.mode, &e.delay, e.cond.as_ref())?;
                fields.extend([
                    ("source", self.port_spec(&e.source)?),
                    ("load", self.port_spec(&e.load)?),
                ]);
                (self.classes.interconnect.clone(), fields)
            }
            Entry::Device(e) => {
                let mut fields = self.delay_fields(e.mode, &e.delay, e.cond.as_ref())?;
                fields.push(("output", self.opt_port_spec(e.output.as_ref())?));
                (self.classes.device.clone(), fields)
            }
            Entry::NetDelay(e) => {
                let mut fields = self.delay_fields(e.mode, &e.delay, e.cond.as_ref())?;
                fields.push(("net", self.str(&e.net)?));
                (self.classes.net_delay.clone(), fields)
            }
            Entry::PathPulse(e) => {
                let path = match &e.path {
                    Some((source, sink)) => self.tuple(vec![self.str(source)?, self.str(sink)?])?,
                    None => self.none(),
                };
                let fields = vec![
                    ("path", path),
                    ("reject", self.values(&e.reject)?),
                    ("error", self.opt_values(e.error.as_ref())?),
                ];
                let class = match e.kind {
                    PulseKind::Time => self.classes.path_pulse.clone(),
                    PulseKind::Percent => self.classes.path_pulse_percent.clone(),
                };
                (class, fields)
            }
            Entry::LimitCheck(e) => {
                let fields = vec![
                    ("data", self.timing_port(&e.data)?),
                    ("reference", self.timing_port(&e.reference)?),
                    ("limit", self.values(&e.limit)?),
                ];
                let class = match e.kind {
                    LimitCheckKind::Setup => self.classes.setup.clone(),
                    LimitCheckKind::Hold => self.classes.hold.clone(),
                    LimitCheckKind::Recovery => self.classes.recovery.clone(),
                    LimitCheckKind::Removal => self.classes.removal.clone(),
                };
                (class, fields)
            }
            Entry::CondPairCheck(e) => {
                let (class, first, second) = match e.kind {
                    CondPairKind::SetupHold => (self.classes.setup_hold.clone(), "setup", "hold"),
                    CondPairKind::Recrem => (self.classes.recrem.clone(), "recovery", "removal"),
                };
                let fields = vec![
                    ("data", self.timing_port(&e.data)?),
                    ("reference", self.timing_port(&e.reference)?),
                    (first, self.values(&e.first)?),
                    (second, self.values(&e.second)?),
                    ("scond", self.opt_cond(e.scond.as_ref())?),
                    ("ccond", self.opt_cond(e.ccond.as_ref())?),
                ];
                (class, fields)
            }
            Entry::Skew(e) => {
                let fields = vec![
                    ("stamp", self.timing_port(&e.stamp)?),
                    ("check", self.timing_port(&e.check)?),
                    ("limit", self.values(&e.limit)?),
                ];
                (self.classes.skew.clone(), fields)
            }
            Entry::BidirectSkew(e) => {
                let fields = vec![
                    ("first", self.timing_port(&e.first)?),
                    ("second", self.timing_port(&e.second)?),
                    ("first_limit", self.values(&e.first_limit)?),
                    ("second_limit", self.values(&e.second_limit)?),
                ];
                (self.classes.bidirect_skew.clone(), fields)
            }
            Entry::NoChange(e) => {
                let fields = vec![
                    ("control", self.timing_port(&e.control)?),
                    ("data", self.timing_port(&e.data)?),
                    ("setup", self.values(&e.setup)?),
                    ("hold", self.values(&e.hold)?),
                ];
                (self.classes.no_change.clone(), fields)
            }
            Entry::OnePortCheck(e) => {
                let fields = vec![("port", self.timing_port(&e.port)?), ("limit", self.values(&e.limit)?)];
                let class = match e.kind {
                    OnePortKind::Width => self.classes.width.clone(),
                    OnePortKind::Period => self.classes.period.clone(),
                };
                (class, fields)
            }
            Entry::PathConstraint(e) => {
                let fields = vec![
                    ("ports", self.strings(&e.ports)?),
                    ("rise", self.values(&e.rise)?),
                    ("fall", self.values(&e.fall)?),
                    ("name", self.opt_str(e.name.as_deref())?),
                ];
                (self.classes.path_constraint.clone(), fields)
            }
            Entry::PathSetConstraint(e) => {
                let paths = e
                    .paths
                    .iter()
                    .map(|p| {
                        let fields = vec![("start", self.str(&p.start)?), ("end", self.str(&p.end)?)];
                        self.call(&self.classes.constraint_path, fields)
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                let fields = vec![
                    ("paths", self.tuple(paths)?),
                    ("rise", self.values(&e.rise)?),
                    ("fall", self.opt_values(e.fall.as_ref())?),
                ];
                let class = match e.kind {
                    PathSetKind::Sum => self.classes.sum_constraint.clone(),
                    PathSetKind::Diff => self.classes.diff_constraint.clone(),
                };
                (class, fields)
            }
            Entry::PeriodConstraint(e) => {
                let fields = vec![
                    ("port", self.str(&e.port)?),
                    ("limit", self.values(&e.limit)?),
                    ("exception", self.strings(&e.exception)?),
                ];
                (self.classes.period_constraint.clone(), fields)
            }
            Entry::SkewConstraint(e) => {
                let fields = vec![("port", self.port_spec(&e.port)?), ("limit", self.values(&e.limit)?)];
                (self.classes.skew_constraint.clone(), fields)
            }
            Entry::EdgeEnv(e) => {
                let fields = vec![
                    ("port", self.str(&e.port)?),
                    ("earliest_rise", self.values(&e.earliest_rise)?),
                    ("latest_rise", self.values(&e.latest_rise)?),
                    ("earliest_fall", self.values(&e.earliest_fall)?),
                    ("latest_fall", self.values(&e.latest_fall)?),
                    ("reference", self.opt_port_spec(e.reference.as_ref())?),
                ];
                let class = match e.kind {
                    EdgeEnvKind::Arrival => self.classes.arrival.clone(),
                    EdgeEnvKind::Departure => self.classes.departure.clone(),
                };
                (class, fields)
            }
            Entry::Slack(e) => {
                let fields = vec![
                    ("port", self.str(&e.port)?),
                    ("rise_setup", self.values(&e.rise_setup)?),
                    ("fall_setup", self.values(&e.fall_setup)?),
                    ("rise_hold", self.values(&e.rise_hold)?),
                    ("fall_hold", self.values(&e.fall_hold)?),
                    ("period", self.opt_decimal(e.period.as_ref())?),
                ];
                (self.classes.slack.clone(), fields)
            }
            Entry::Waveform(e) => {
                let edges = e
                    .edges
                    .iter()
                    .map(|edge| {
                        let offsets = edge
                            .offsets
                            .iter()
                            .map(|o| self.decimal(o))
                            .collect::<PyResult<Vec<_>>>()?;
                        let fields = vec![("edge", self.edge(Some(edge.edge))?), ("offsets", self.tuple(offsets)?)];
                        self.call(&self.classes.waveform_edge, fields)
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                let fields = vec![
                    ("port", self.str(&e.port)?),
                    ("period", self.decimal(&e.period)?),
                    ("edges", self.tuple(edges)?),
                ];
                (self.classes.waveform.clone(), fields)
            }
            Entry::Label(e) => {
                let fields = vec![
                    ("name", self.str(&e.name)?),
                    ("mode", self.enum_member(&self.classes.delay_mode, e.mode.as_ref())?),
                    ("delay", self.delay(&e.delay)?),
                ];
                (self.classes.label.clone(), fields)
            }
        };
        self.call(&class, fields)
    }

    fn timescale(&self, timescale: Timescale) -> PyResult<Bound<'py, PyAny>> {
        let fields = vec![
            ("value", timescale.value.get().into_pyobject(self.py)?.into_any()),
            (
                "unit",
                self.enum_member(&self.classes.time_unit, timescale.unit.as_ref())?,
            ),
        ];
        self.call(&self.classes.timescale, fields)
    }

    fn header(&self, header: &Header) -> PyResult<Bound<'py, PyAny>> {
        let divider = header.divider.map_or_else(
            || Ok(self.none()),
            |d| self.enum_member(&self.classes.divider, d.as_ref()),
        )?;
        let timescale = header
            .timescale
            .map_or_else(|| Ok(self.none()), |t| self.timescale(t))?;
        let fields = vec![
            ("sdfversion", self.opt_str(header.sdfversion.as_deref())?),
            ("design", self.opt_str(header.design.as_deref())?),
            ("vendor", self.opt_str(header.vendor.as_deref())?),
            ("program", self.opt_str(header.program.as_deref())?),
            ("version", self.opt_str(header.version.as_deref())?),
            ("divider", divider),
            ("date", self.opt_str(header.date.as_deref())?),
            ("voltage", self.opt_str(header.voltage.as_deref())?),
            ("process", self.opt_str(header.process.as_deref())?),
            ("temperature", self.opt_str(header.temperature.as_deref())?),
            ("timescale", timescale),
        ];
        self.call(&self.classes.header, fields)
    }

    pub fn file(&mut self, file: &SdfFile) -> PyResult<Bound<'py, PyAny>> {
        let cells = PyDict::new(self.py);
        for (cell_type, instances) in &file.cells {
            let by_instance = PyDict::new(self.py);
            for (instance, entries) in instances {
                let list = PyList::new(
                    self.py,
                    entries.iter().map(|e| self.entry(e)).collect::<PyResult<Vec<_>>>()?,
                )?;
                by_instance.set_item(instance, list)?;
            }
            cells.set_item(cell_type, by_instance)?;
        }
        let fields = vec![("header", self.header(&file.header)?), ("cells", cells.into_any())];
        self.call(&self.classes.file, fields)
    }
}
