use crate::errors::SDFModelError;
use crate::model::Argument;
use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString, PyType};
use sdf::Number;
use sdf::number::decimal_str;
use std::str::FromStr;

static DECIMAL: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn decimal_class(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    DECIMAL.import(py, "decimal", "Decimal")
}

pub fn decimal<'py>(py: Python<'py>, number: &Number) -> PyResult<Bound<'py, PyAny>> {
    decimal_class(py)?.call1((decimal_str(number),))
}

pub fn opt_decimal<'py>(py: Python<'py>, number: Option<&Number>) -> PyResult<Option<Bound<'py, PyAny>>> {
    number.map(|n| decimal(py, n)).transpose()
}

fn finite(value: &Bound<'_, PyAny>, text: &Bound<'_, PyString>) -> PyResult<Number> {
    match Number::from_str(text.to_str()?) {
        Ok(number) => Ok(number),
        Err(_) => Err(SDFModelError::new_err(format!(
            "An SDF number is finite, got {}",
            value.repr()?
        ))),
    }
}

pub fn to_number(value: &Bound<'_, PyAny>) -> PyResult<Number> {
    if value.is_instance_of::<PyBool>() {
        return Err(PyTypeError::new_err(format!(
            "An SDF number cannot be the bool {}",
            value.repr()?
        )));
    }
    if value.is_instance(decimal_class(value.py())?)? {
        return finite(value, &value.str()?);
    }
    if value.is_instance_of::<PyInt>() {
        return Ok(Number::from(BigDecimal::from(value.extract::<BigInt>()?)));
    }
    if value.is_instance_of::<PyFloat>() {
        return finite(value, &value.repr()?);
    }
    Err(PyTypeError::new_err(format!(
        "An SDF number is a Decimal, int or float, got {}",
        value.repr()?
    )))
}

pub struct PyNumber(Number);

impl<'a, 'py> FromPyObject<'a, 'py> for PyNumber {
    type Error = PyErr;

    fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        to_number(&value).map(Self)
    }
}

impl Argument for PyNumber {
    type Output = Number;
    fn unwrap_py(self) -> Number {
        self.0
    }

    fn takes() -> String {
        "Number".to_owned()
    }

    fn reads() -> String {
        "Decimal".to_owned()
    }
}

pub fn opt_number(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Number>> {
    value.map(to_number).transpose()
}

/// Write a finite number as Python writes the float of the same value.
#[pyfunction]
pub fn format_number(value: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(sdf::number::format_number(&to_number(value)?))
}
