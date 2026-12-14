use crate::errors::SDFModelError;
use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString, PyType};
use sdf::Number;
use std::str::FromStr;

static DECIMAL: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn decimal_class(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    DECIMAL.import(py, "decimal", "Decimal")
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
