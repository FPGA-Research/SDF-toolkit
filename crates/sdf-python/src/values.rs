use crate::decimal::to_number;
use crate::enums::{Member, member};
use crate::errors::{SDFModelError, model_error};
use bigdecimal::ToPrimitive;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyType};
use sdf::number::decimal_str;
use sdf::{TimeUnit, Timescale, TimescaleValue};
use std::str::FromStr;

type Reduced<'py, A> = (Bound<'py, PyType>, A);

pub enum Arg<'py> {
    Omitted,
    Given(Bound<'py, PyAny>),
}

impl<'a, 'py> FromPyObject<'a, 'py> for Arg<'py> {
    type Error = PyErr;

    fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        Ok(Self::Given(value.to_owned()))
    }
}

impl<'py> Arg<'py> {
    fn or_keep<T>(self, kept: T, convert: impl FnOnce(&Bound<'py, PyAny>) -> PyResult<T>) -> PyResult<T> {
        match self {
            Self::Omitted => Ok(kept),
            Self::Given(value) => convert(&value),
        }
    }
}

fn timescale_value(value: &Bound<'_, PyAny>) -> PyResult<TimescaleValue> {
    let invalid =
        |shown: String| SDFModelError::new_err(format!("Invalid SDF timescale value {shown}; use one of (1, 10, 100)"));
    if value.is_instance_of::<PyBool>() {
        return Err(invalid(value.str()?.to_string()));
    }
    let number = to_number(value)?;
    number
        .value()
        .is_integer()
        .then(|| number.value().to_i64())
        .flatten()
        .and_then(|integer| TimescaleValue::from_integer(integer).ok())
        .ok_or_else(|| invalid(decimal_str(&number)))
}

/// An SDF ``TIMESCALE``: one of 1, 10 or 100 of a time unit.
///
/// *value* is stored as an ``int``; a whole float or Decimal such as the
/// ``1.0`` of ``1.0ns`` is taken as that integer.
#[pyclass(frozen, eq, hash, name = "Timescale", module = "sdf_toolkit.core.values")]
#[derive(PartialEq, Eq, Hash)]
pub struct PyTimescale(pub Timescale);

#[pymethods]
impl PyTimescale {
    #[classattr]
    fn __match_args__() -> (&'static str, &'static str) {
        ("value", "unit")
    }

    #[new]
    fn new(value: &Bound<'_, PyAny>, unit: Member<TimeUnit>) -> PyResult<Self> {
        Ok(Self(Timescale {
            value: timescale_value(value)?,
            unit: unit.0,
        }))
    }

    /// Parse a timescale written as in an SDF file, such as ``1ns`` or ``10 ps``.
    ///
    /// >>> Timescale.parse("10 ps")
    /// Timescale(value=10, unit=<TimeUnit.PS: 'ps'>)
    #[classmethod]
    fn parse(_class: &Bound<'_, PyType>, text: &str) -> PyResult<Self> {
        Timescale::from_str(text).map(Self).map_err(model_error)
    }

    #[getter]
    fn value(&self) -> u64 {
        self.0.value.get()
    }

    #[getter]
    fn unit<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        member(py, self.0.unit)
    }

    /// Length of one timescale step in femtoseconds.
    #[getter]
    fn femtoseconds(&self) -> u64 {
        self.0.femtoseconds()
    }

    /// Return a copy with the given fields replaced.
    #[pyo3(signature = (*, value = Arg::Omitted, unit = Arg::Omitted))]
    fn replace(&self, value: Arg<'_>, unit: Arg<'_>) -> PyResult<Self> {
        Ok(Self(Timescale {
            value: value.or_keep(self.0.value, timescale_value)?,
            unit: unit.or_keep(self.0.unit, |u| u.extract::<Member<TimeUnit>>().map(|m| m.0))?,
        }))
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "Timescale(value={}, unit={})",
            self.0.value.get(),
            member(py, self.0.unit)?.repr()?
        ))
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Reduced<'py, (u64, Bound<'py, PyAny>)>> {
        let timescale = slf.get().0;
        Ok((
            slf.get_type(),
            (timescale.value.get(), member(slf.py(), timescale.unit)?),
        ))
    }
}
