use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyString, PyType};
use sdf::{Corner, DelayMode, Divider, EdgeSelect, EdgeType, EntryType, TimeUnit, Transition};
use std::str::FromStr;

pub trait PyEnum: FromStr + AsRef<str> + Copy {
    const NAME: &'static str;
    fn class(py: Python<'_>) -> &'static PyOnceLock<Py<PyType>>;
}

macro_rules! py_enum {
    ($rust:ty, $name:literal) => {
        impl PyEnum for $rust {
            const NAME: &'static str = $name;
            fn class(_: Python<'_>) -> &'static PyOnceLock<Py<PyType>> {
                static CLASS: PyOnceLock<Py<PyType>> = PyOnceLock::new();
                &CLASS
            }
        }
    };
}

py_enum!(TimeUnit, "TimeUnit");
py_enum!(Corner, "Corner");
py_enum!(Transition, "Transition");
py_enum!(EdgeSelect, "EdgeSelect");
py_enum!(EdgeType, "EdgeType");
py_enum!(DelayMode, "DelayMode");
py_enum!(EntryType, "EntryType");
py_enum!(Divider, "Divider");

pub fn member<T: PyEnum>(py: Python<'_>, value: T) -> PyResult<Bound<'_, PyAny>> {
    T::class(py)
        .import(py, "sdf_toolkit.core.enums", T::NAME)?
        .call1((value.as_ref(),))
}

pub struct Member<T>(pub T);

impl<'a, 'py, T: PyEnum> FromPyObject<'a, 'py> for Member<T> {
    type Error = PyErr;

    fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let text = value.cast::<PyString>()?;
        match T::from_str(&text.to_cow()?) {
            Ok(member) => Ok(Self(member)),
            Err(_) => Err(PyValueError::new_err(format!(
                "{} is not a valid {}",
                value.repr()?,
                T::NAME
            ))),
        }
    }
}
