use crate::classes::Classes;
use crate::errors::model_error;
use pyo3::exceptions::PyTypeError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use sdf::{
    Cells, Cond, CondPairCheck, CondPairKind, ConstraintPath, DelayCond, DelayValues, Delval, Device, EdgeEnv,
    EdgeEnvKind, EdgeType, Entry, Header, Interconnect, Iopath, Label, LimitCheck, LimitCheckKind, NetDelay, NoChange,
    Number, OnePortCheck, OnePortKind, PathConstraint, PathPulse, PathSetConstraint, PathSetKind, PeriodConstraint,
    PortDelay, PortSpec, PulseKind, PulseLimits, Retain, SdfFile, Skew, SkewConstraint, Slack, Timescale,
    TimescaleValue, TimingPortSpec, Values, Waveform, WaveformEdge,
};
use std::str::FromStr;

pub struct FromPython<'py> {
    classes: Classes<'py>,
}

fn attr<'py>(object: &Bound<'py, PyAny>, name: &Bound<'py, PyString>) -> PyResult<Bound<'py, PyAny>> {
    object.getattr(name)
}

fn optional<'py, T>(
    value: Bound<'py, PyAny>,
    convert: impl FnOnce(&Bound<'py, PyAny>) -> PyResult<T>,
) -> PyResult<Option<T>> {
    if value.is_none() {
        Ok(None)
    } else {
        convert(&value).map(Some)
    }
}

fn parse_enum<T: FromStr>(value: &Bound<'_, PyAny>) -> PyResult<T> {
    let text: String = value.extract()?;
    T::from_str(&text).map_err(|_| PyTypeError::new_err(format!("'{text}' is not a member the SDF writer knows")))
}

fn decimal(value: &Bound<'_, PyAny>) -> PyResult<Number> {
    let text = value.str()?;
    let text = text.to_str()?;
    Number::from_str(text).map_err(|_| PyTypeError::new_err(format!("Cannot write the number {text} to SDF")))
}

fn opt_string(value: Bound<'_, PyAny>) -> PyResult<Option<String>> {
    optional(value, |v| v.extract())
}

impl<'py> FromPython<'py> {
    pub fn new(py: Python<'py>) -> PyResult<Self> {
        Ok(Self {
            classes: Classes::load(py)?,
        })
    }

    fn values(&self, values: &Bound<'py, PyAny>) -> PyResult<Values> {
        let py = values.py();
        Ok(Values {
            min: optional(attr(values, intern!(py, "min"))?, decimal)?,
            typ: optional(attr(values, intern!(py, "typ"))?, decimal)?,
            max: optional(attr(values, intern!(py, "max"))?, decimal)?,
        })
    }

    fn opt_values(&self, values: Bound<'py, PyAny>) -> PyResult<Option<Values>> {
        optional(values, |v| self.values(v))
    }

    fn delay(&self, delay: &Bound<'py, PyAny>) -> PyResult<DelayValues> {
        let py = delay.py();
        let rvalues = attr(delay, intern!(py, "rvalues"))?;
        let limits = attr(delay, intern!(py, "limits"))?;
        let limits: Vec<Option<PulseLimits>> = if limits.is_none() {
            vec![None; rvalues.len()?]
        } else {
            limits
                .try_iter()?
                .map(|limit| {
                    optional(limit?, |l| {
                        Ok(PulseLimits {
                            reject: self.values(&attr(l, intern!(py, "reject"))?)?,
                            error: self.opt_values(attr(l, intern!(py, "error"))?)?,
                        })
                    })
                })
                .collect::<PyResult<_>>()?
        };
        let delvals = rvalues
            .try_iter()?
            .zip(limits)
            .map(|(value, limits)| {
                Ok(Delval {
                    value: self.values(&value?)?,
                    limits,
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
        DelayValues::new(delvals).map_err(model_error)
    }

    fn cond(&self, cond: &Bound<'py, PyAny>) -> PyResult<Cond> {
        let py = cond.py();
        Ok(Cond {
            equation: attr(cond, intern!(py, "equation"))?.extract()?,
            name: opt_string(attr(cond, intern!(py, "name"))?)?,
        })
    }

    fn opt_cond(&self, cond: Bound<'py, PyAny>) -> PyResult<Option<Cond>> {
        optional(cond, |c| self.cond(c))
    }

    fn delay_cond(&self, cond: Bound<'py, PyAny>) -> PyResult<Option<DelayCond>> {
        optional(cond, |c| {
            if c.get_type().is(&self.classes.cond_else) {
                Ok(DelayCond::Else)
            } else {
                self.cond(c).map(DelayCond::Cond)
            }
        })
    }

    fn edge(&self, edge: Bound<'py, PyAny>) -> PyResult<Option<EdgeType>> {
        optional(edge, |e| parse_enum(e))
    }

    fn port_spec(&self, port: &Bound<'py, PyAny>) -> PyResult<PortSpec> {
        let py = port.py();
        Ok(PortSpec {
            port: attr(port, intern!(py, "port"))?.extract()?,
            edge: self.edge(attr(port, intern!(py, "edge"))?)?,
        })
    }

    fn timing_port(&self, port: &Bound<'py, PyAny>) -> PyResult<TimingPortSpec> {
        let py = port.py();
        Ok(TimingPortSpec {
            port: attr(port, intern!(py, "port"))?.extract()?,
            edge: self.edge(attr(port, intern!(py, "edge"))?)?,
            cond: self.opt_cond(attr(port, intern!(py, "cond"))?)?,
        })
    }

    fn field(&self, entry: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        entry.getattr(PyString::intern(entry.py(), name))
    }

    fn values_of(&self, entry: &Bound<'py, PyAny>, name: &str) -> PyResult<Values> {
        self.values(&self.field(entry, name)?)
    }

    fn timing_of(&self, entry: &Bound<'py, PyAny>, name: &str) -> PyResult<TimingPortSpec> {
        self.timing_port(&self.field(entry, name)?)
    }

    fn port_of(&self, entry: &Bound<'py, PyAny>, name: &str) -> PyResult<PortSpec> {
        self.port_spec(&self.field(entry, name)?)
    }

    fn string_of(&self, entry: &Bound<'py, PyAny>, name: &str) -> PyResult<String> {
        self.field(entry, name)?.extract()
    }

    fn strings_of(&self, entry: &Bound<'py, PyAny>, name: &str) -> PyResult<Vec<String>> {
        self.field(entry, name)?
            .try_iter()?
            .map(|item| item?.extract())
            .collect()
    }

    fn delay_entry(&self, entry: &Bound<'py, PyAny>) -> PyResult<(sdf::DelayMode, DelayValues, Option<DelayCond>)> {
        Ok((
            parse_enum(&self.field(entry, "mode")?)?,
            self.delay(&self.field(entry, "delay")?)?,
            self.delay_cond(self.field(entry, "cond")?)?,
        ))
    }

    fn entry(&self, entry: &Bound<'py, PyAny>) -> PyResult<Entry> {
        let class = entry.get_type();
        let c = &self.classes;
        let is = |candidate: &Bound<'py, PyAny>| class.is(candidate);
        let limit_check = |kind| -> PyResult<Entry> {
            Ok(Entry::LimitCheck(LimitCheck {
                kind,
                data: self.timing_of(entry, "data")?,
                reference: self.timing_of(entry, "reference")?,
                limit: self.values_of(entry, "limit")?,
            }))
        };
        let cond_pair = |kind, first: &str, second: &str| -> PyResult<Entry> {
            CondPairCheck::new(
                kind,
                self.timing_of(entry, "data")?,
                self.timing_of(entry, "reference")?,
                self.values_of(entry, first)?,
                self.values_of(entry, second)?,
                self.opt_cond(self.field(entry, "scond")?)?,
                self.opt_cond(self.field(entry, "ccond")?)?,
            )
            .map(Entry::CondPairCheck)
            .map_err(model_error)
        };
        let pulse = |kind| -> PyResult<Entry> {
            let path = optional(self.field(entry, "path")?, |p| p.extract::<(String, String)>())?;
            PathPulse::new(
                kind,
                path,
                self.values_of(entry, "reject")?,
                self.opt_values(self.field(entry, "error")?)?,
            )
            .map(Entry::PathPulse)
            .map_err(model_error)
        };
        let one_port = |kind| -> PyResult<Entry> {
            OnePortCheck::new(kind, self.timing_of(entry, "port")?, self.values_of(entry, "limit")?)
                .map(Entry::OnePortCheck)
                .map_err(model_error)
        };
        let path_set = |kind| -> PyResult<Entry> {
            let paths = self
                .field(entry, "paths")?
                .try_iter()?
                .map(|p| {
                    let p = p?;
                    Ok(ConstraintPath {
                        start: self.string_of(&p, "start")?,
                        end: self.string_of(&p, "end")?,
                    })
                })
                .collect::<PyResult<Vec<_>>>()?;
            PathSetConstraint::new(
                kind,
                paths,
                self.values_of(entry, "rise")?,
                self.opt_values(self.field(entry, "fall")?)?,
            )
            .map(Entry::PathSetConstraint)
            .map_err(model_error)
        };
        let edge_env = |kind| -> PyResult<Entry> {
            let times = [
                self.values_of(entry, "earliest_rise")?,
                self.values_of(entry, "latest_rise")?,
                self.values_of(entry, "earliest_fall")?,
                self.values_of(entry, "latest_fall")?,
            ];
            let reference = optional(self.field(entry, "reference")?, |r| self.port_spec(r))?;
            EdgeEnv::new(kind, self.string_of(entry, "port")?, times, reference)
                .map(Entry::EdgeEnv)
                .map_err(model_error)
        };
        if is(&c.iopath) {
            let (mode, delay, cond) = self.delay_entry(entry)?;
            let retain = self
                .field(entry, "retain")?
                .try_iter()?
                .map(|r| {
                    Ok(Retain {
                        delay: self.delay(&self.field(&r?, "delay")?)?,
                    })
                })
                .collect::<PyResult<Vec<_>>>()?;
            let input = self.port_of(entry, "input")?;
            let output = self.port_of(entry, "output")?;
            return Ok(Entry::Iopath(Iopath {
                mode,
                delay,
                cond,
                input,
                output,
                retain,
            }));
        }
        if is(&c.port) {
            let (mode, delay, cond) = self.delay_entry(entry)?;
            return Ok(Entry::Port(PortDelay {
                mode,
                delay,
                cond,
                port: self.port_of(entry, "port")?,
            }));
        }
        if is(&c.interconnect) {
            let (mode, delay, cond) = self.delay_entry(entry)?;
            let source = self.port_of(entry, "source")?;
            let load = self.port_of(entry, "load")?;
            return Ok(Entry::Interconnect(Interconnect {
                mode,
                delay,
                cond,
                source,
                load,
            }));
        }
        if is(&c.device) {
            let (mode, delay, cond) = self.delay_entry(entry)?;
            let output = optional(self.field(entry, "output")?, |o| self.port_spec(o))?;
            return Ok(Entry::Device(Device {
                mode,
                delay,
                cond,
                output,
            }));
        }
        if is(&c.net_delay) {
            let (mode, delay, cond) = self.delay_entry(entry)?;
            return Ok(Entry::NetDelay(NetDelay {
                mode,
                delay,
                cond,
                net: self.string_of(entry, "net")?,
            }));
        }
        if is(&c.path_pulse) {
            return pulse(PulseKind::Time);
        }
        if is(&c.path_pulse_percent) {
            return pulse(PulseKind::Percent);
        }
        if is(&c.setup) {
            return limit_check(LimitCheckKind::Setup);
        }
        if is(&c.hold) {
            return limit_check(LimitCheckKind::Hold);
        }
        if is(&c.recovery) {
            return limit_check(LimitCheckKind::Recovery);
        }
        if is(&c.removal) {
            return limit_check(LimitCheckKind::Removal);
        }
        if is(&c.setup_hold) {
            return cond_pair(CondPairKind::SetupHold, "setup", "hold");
        }
        if is(&c.recrem) {
            return cond_pair(CondPairKind::Recrem, "recovery", "removal");
        }
        if is(&c.skew) {
            return Ok(Entry::Skew(Skew {
                stamp: self.timing_of(entry, "stamp")?,
                check: self.timing_of(entry, "check")?,
                limit: self.values_of(entry, "limit")?,
            }));
        }
        if is(&c.bidirect_skew) {
            return sdf::BidirectSkew::new(
                self.timing_of(entry, "first")?,
                self.timing_of(entry, "second")?,
                self.values_of(entry, "first_limit")?,
                self.values_of(entry, "second_limit")?,
            )
            .map(Entry::BidirectSkew)
            .map_err(model_error);
        }
        if is(&c.no_change) {
            return NoChange::new(
                self.timing_of(entry, "control")?,
                self.timing_of(entry, "data")?,
                self.values_of(entry, "setup")?,
                self.values_of(entry, "hold")?,
            )
            .map(Entry::NoChange)
            .map_err(model_error);
        }
        if is(&c.width) {
            return one_port(OnePortKind::Width);
        }
        if is(&c.period) {
            return one_port(OnePortKind::Period);
        }
        if is(&c.path_constraint) {
            return PathConstraint::new(
                self.strings_of(entry, "ports")?,
                self.values_of(entry, "rise")?,
                self.values_of(entry, "fall")?,
                opt_string(self.field(entry, "name")?)?,
            )
            .map(Entry::PathConstraint)
            .map_err(model_error);
        }
        if is(&c.sum_constraint) {
            return path_set(PathSetKind::Sum);
        }
        if is(&c.diff_constraint) {
            return path_set(PathSetKind::Diff);
        }
        if is(&c.period_constraint) {
            return PeriodConstraint::new(
                self.string_of(entry, "port")?,
                self.values_of(entry, "limit")?,
                self.strings_of(entry, "exception")?,
            )
            .map(Entry::PeriodConstraint)
            .map_err(model_error);
        }
        if is(&c.skew_constraint) {
            return SkewConstraint::new(self.port_of(entry, "port")?, self.values_of(entry, "limit")?)
                .map(Entry::SkewConstraint)
                .map_err(model_error);
        }
        if is(&c.arrival) {
            return edge_env(EdgeEnvKind::Arrival);
        }
        if is(&c.departure) {
            return edge_env(EdgeEnvKind::Departure);
        }
        if is(&c.slack) {
            let slacks = [
                self.values_of(entry, "rise_setup")?,
                self.values_of(entry, "fall_setup")?,
                self.values_of(entry, "rise_hold")?,
                self.values_of(entry, "fall_hold")?,
            ];
            let period = optional(self.field(entry, "period")?, decimal)?;
            return Slack::new(self.string_of(entry, "port")?, slacks, period)
                .map(Entry::Slack)
                .map_err(model_error);
        }
        if is(&c.waveform) {
            let edges = self
                .field(entry, "edges")?
                .try_iter()?
                .map(|edge| {
                    let edge = edge?;
                    let offsets = self
                        .field(&edge, "offsets")?
                        .try_iter()?
                        .map(|o| decimal(&o?))
                        .collect::<PyResult<Vec<_>>>()?;
                    WaveformEdge::new(parse_enum(&self.field(&edge, "edge")?)?, offsets).map_err(model_error)
                })
                .collect::<PyResult<Vec<_>>>()?;
            return Waveform::new(
                self.string_of(entry, "port")?,
                decimal(&self.field(entry, "period")?)?,
                edges,
            )
            .map(Entry::Waveform)
            .map_err(model_error);
        }
        if is(&c.label) {
            return Ok(Entry::Label(Label {
                name: self.string_of(entry, "name")?,
                mode: parse_enum(&self.field(entry, "mode")?)?,
                delay: self.delay(&self.field(entry, "delay")?)?,
            }));
        }
        Err(PyTypeError::new_err(format!(
            "The SDF writer has no form for an entry of type {}",
            class.name()?
        )))
    }

    fn timescale(&self, timescale: &Bound<'py, PyAny>) -> PyResult<Timescale> {
        let value: i64 = self.field(timescale, "value")?.extract()?;
        Ok(Timescale {
            value: TimescaleValue::from_integer(value).map_err(model_error)?,
            unit: parse_enum(&self.field(timescale, "unit")?)?,
        })
    }

    fn header(&self, header: &Bound<'py, PyAny>) -> PyResult<Header> {
        let text = |name: &str| opt_string(self.field(header, name)?);
        Ok(Header {
            sdfversion: text("sdfversion")?,
            design: text("design")?,
            vendor: text("vendor")?,
            program: text("program")?,
            version: text("version")?,
            divider: optional(self.field(header, "divider")?, |d| parse_enum(d))?,
            date: text("date")?,
            voltage: text("voltage")?,
            process: text("process")?,
            temperature: text("temperature")?,
            timescale: optional(self.field(header, "timescale")?, |t| self.timescale(t))?,
        })
    }

    pub fn file(&self, file: &Bound<'py, PyAny>) -> PyResult<SdfFile> {
        let mut cells = Cells::new();
        let python_cells = self.field(file, "cells")?;
        for (cell_type, instances) in python_cells.cast::<PyDict>()?.iter() {
            let by_instance = cells.entry(cell_type.extract::<String>()?).or_default();
            for (instance, entries) in instances.cast::<PyDict>()?.iter() {
                let entries = entries
                    .try_iter()?
                    .map(|e| self.entry(&e?))
                    .collect::<PyResult<Vec<_>>>()?;
                by_instance.insert(instance.extract::<String>()?, entries);
            }
        }
        Ok(SdfFile {
            header: self.header(&self.field(file, "header")?)?,
            cells,
        })
    }
}
