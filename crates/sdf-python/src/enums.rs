use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyString, PyType};
use sdf::{Corner, DelayMode, Divider, EdgeSelect, EdgeType, EntryType, TimeUnit, Transition};
use std::str::FromStr;
use strum::IntoEnumIterator;

pub trait PyEnum: FromStr + AsRef<str> + Copy + PartialEq + IntoEnumIterator + 'static {
    const NAME: &'static str;
    fn class(py: Python<'_>) -> &'static PyOnceLock<Py<PyType>>;
    fn members(py: Python<'_>) -> &'static PyOnceLock<Vec<(Self, Py<PyAny>)>>;
}

macro_rules! py_enum {
    ($rust:ty, $name:literal) => {
        impl PyEnum for $rust {
            const NAME: &'static str = $name;
            fn class(_: Python<'_>) -> &'static PyOnceLock<Py<PyType>> {
                static CLASS: PyOnceLock<Py<PyType>> = PyOnceLock::new();
                &CLASS
            }

            fn members(_: Python<'_>) -> &'static PyOnceLock<Vec<(Self, Py<PyAny>)>> {
                static MEMBERS: PyOnceLock<Vec<($rust, Py<PyAny>)>> = PyOnceLock::new();
                &MEMBERS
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
    let members = T::members(py).get_or_try_init(py, || {
        let class = T::class(py).import(py, "sdf_toolkit.core.enums", T::NAME)?;
        T::iter()
            .map(|variant| Ok((variant, class.call1((variant.as_ref(),))?.unbind())))
            .collect::<PyResult<Vec<_>>>()
    })?;
    let (_, member) = members
        .iter()
        .find(|(variant, _)| *variant == value)
        .expect("the member table holds every variant");
    Ok(member.bind(py).clone())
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
