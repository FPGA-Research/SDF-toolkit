use crate::decimal::decimal;
use crate::enums::{Member, PyEnum, member};
use pyo3::prelude::*;
use pyo3::pyclass::boolean_struct::True;
use pyo3::types::{PyDict, PyString, PyTuple};
use pyo3::{PyClass, PyClassInitializer};
use sdf::{DelayMode, Divider, EdgeType, EntryType, Number, TimeUnit, TimescaleValue};

pub type Fields<'py> = Vec<(&'static str, Bound<'py, PyAny>)>;

pub trait ToPy {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

pub fn new_object<'py, T: PyClass + Into<PyClassInitializer<T>>>(
    py: Python<'py>,
    value: T,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(Bound::new(py, value)?.into_any())
}

impl ToPy for String {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyString::new(py, self).into_any())
    }
}

impl ToPy for Number {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        decimal(py, self)
    }
}

impl<T: ToPy> ToPy for Option<T> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Some(value) => value.to_py(py),
            None => Ok(py.None().into_bound(py)),
        }
    }
}

impl<T: ToPy> ToPy for Vec<T> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let items = self.iter().map(|item| item.to_py(py)).collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.into_any())
    }
}

impl<A: ToPy, B: ToPy> ToPy for (A, B) {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyTuple::new(py, [self.0.to_py(py)?, self.1.to_py(py)?])?.into_any())
    }
}

impl ToPy for TimescaleValue {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(self.get().into_pyobject(py)?.into_any())
    }
}

/// A type of a constructor argument, with its names in the Python stub.
pub trait Argument {
    type Output;
    fn unwrap_py(self) -> Self::Output;

    /// The Python type the constructor takes.
    fn takes() -> String;

    /// The Python type the field reads back as.
    fn reads() -> String {
        Self::takes()
    }
}

impl Argument for String {
    type Output = Self;
    fn unwrap_py(self) -> Self {
        self
    }

    fn takes() -> String {
        "str".to_owned()
    }
}

impl<T: PyEnum> Argument for Member<T> {
    type Output = T;
    fn unwrap_py(self) -> T {
        self.0
    }

    fn takes() -> String {
        T::NAME.to_owned()
    }
}

impl<T: Argument> Argument for Option<T> {
    type Output = Option<T::Output>;
    fn unwrap_py(self) -> Option<T::Output> {
        self.map(Argument::unwrap_py)
    }

    fn takes() -> String {
        format!("{} | None", T::takes())
    }

    fn reads() -> String {
        format!("{} | None", T::reads())
    }
}

impl<T: Argument> Argument for Vec<T> {
    type Output = Vec<T::Output>;
    fn unwrap_py(self) -> Vec<T::Output> {
        self.into_iter().map(Argument::unwrap_py).collect()
    }

    fn takes() -> String {
        format!("Sequence[{}]", T::takes())
    }

    fn reads() -> String {
        format!("tuple[{}, ...]", T::reads())
    }
}

impl<A: Argument, B: Argument> Argument for (A, B) {
    type Output = (A::Output, B::Output);
    fn unwrap_py(self) -> Self::Output {
        (self.0.unwrap_py(), self.1.unwrap_py())
    }

    fn takes() -> String {
        format!("tuple[{}, {}]", A::takes(), B::takes())
    }
}

macro_rules! enum_to_py {
    ($($enum:ty),*) => {
        $(impl ToPy for $enum {
            fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                member(py, *self)
            }
        })*
    };
}

enum_to_py!(EdgeType, DelayMode, EntryType, Divider, TimeUnit);

pub trait Model: PyClass<Frozen = True> + Sync {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Fields<'py>>;
}

pub fn field_name(name: &'static str) -> &'static str {
    name.strip_prefix("r#").unwrap_or(name)
}

pub fn kwargs<'py>(py: Python<'py>, fields: Fields<'py>) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    for (name, value) in fields {
        dict.set_item(name, value)?;
    }
    Ok(dict)
}

pub fn dataclass_repr(name: &str, fields: Fields<'_>) -> PyResult<String> {
    let shown = fields
        .into_iter()
        .map(|(field, value)| Ok(format!("{field}={}", value.repr()?)))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(format!("{name}({})", shown.join(", ")))
}

pub fn repr<T: Model>(slf: &Bound<'_, T>) -> PyResult<String> {
    dataclass_repr(<T as PyClass>::NAME, slf.get().fields(slf.py())?)
}

pub fn newargs<'py, T: Model>(
    slf: &Bound<'py, T>,
    positional: bool,
) -> PyResult<(Bound<'py, PyTuple>, Bound<'py, PyDict>)> {
    let py = slf.py();
    let fields = slf.get().fields(py)?;
    if positional {
        let values = fields.into_iter().map(|(_, value)| value).collect::<Vec<_>>();
        return Ok((PyTuple::new(py, values)?, PyDict::new(py)));
    }
    Ok((PyTuple::empty(py), kwargs(py, fields)?))
}

pub fn replaced<'py, T: Model>(
    slf: &Bound<'py, T>,
    changes: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let merged = kwargs(slf.py(), slf.get().fields(slf.py())?)?;
    if let Some(changes) = changes {
        merged.update(changes.as_mapping())?;
    }
    slf.as_any().get_type().call((), Some(&merged))
}

macro_rules! match_args {
    (positional; $($field:ident),*) => {
        Vec::<&'static str>::from([$($crate::model::field_name(stringify!($field))),*])
    };
    (; $($field:ident),*) => {
        Vec::<&'static str>::new()
    };
}

macro_rules! is_given {
    ($option:ident) => {
        true
    };
    () => {
        false
    };
}

macro_rules! model {
    (
        $(#[doc = $doc:expr])*
        struct $class:ident($inner:ty) as $name:literal in $module:literal $(, $positional:ident)?;
        fields($this:pat) { $($field:ident: $get:expr),* $(,)? }
        $(impl $to_py:ident;)?
        $(entry($etype:ident $(, $pins:ident)?);)?
        { $($methods:tt)* }
    ) => {
        $(#[doc = $doc])*
        #[pyo3::pyclass(frozen, eq, hash, from_py_object, name = $name, module = $module)]
        #[derive(Clone, PartialEq, Eq, Hash)]
        pub struct $class(pub $inner);

        impl $crate::model::Argument for $class {
            type Output = $inner;
            fn unwrap_py(self) -> $inner {
                self.0
            }

            fn takes() -> String {
                $name.to_owned()
            }
        }

        $(
            impl $crate::model::$to_py for $inner {
                fn to_py<'py>(&self, py: pyo3::Python<'py>) -> pyo3::PyResult<pyo3::Bound<'py, pyo3::PyAny>> {
                    $crate::model::new_object(py, $class(self.clone()))
                }
            }
        )?

        impl $crate::model::Model for $class {
            #[allow(unused_variables)]
            fn fields<'py>(&self, py: pyo3::Python<'py>) -> pyo3::PyResult<$crate::model::Fields<'py>> {
                let $this = &self.0;
                Ok(vec![$(($crate::model::field_name(stringify!($field)), $crate::model::ToPy::to_py($get, py)?)),*])
            }
        }

        $(impl $crate::model::EntryClass for $class {
            fn entry(&self) -> sdf::Entry {
                let entry = sdf::Entry::from(self.0.clone());
                debug_assert_eq!(entry.entry_type(), sdf::EntryType::$etype);
                entry
            }
        })?

        #[pyo3::pymethods]
        impl $class {
            #[classattr]
            fn __match_args__(py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Bound<'_, pyo3::types::PyTuple>> {
                pyo3::types::PyTuple::new(py, match_args!($($positional)?; $($field),*))
            }

            $(
                #[getter]
                fn $field<'py>(&self, py: pyo3::Python<'py>) -> pyo3::PyResult<pyo3::Bound<'py, pyo3::PyAny>> {
                    let $this = &self.0;
                    $crate::model::ToPy::to_py($get, py)
                }
            )*

            fn __repr__(slf: &pyo3::Bound<'_, Self>) -> pyo3::PyResult<String> {
                $crate::model::repr(slf)
            }

            fn __getnewargs_ex__<'py>(
                slf: &pyo3::Bound<'py, Self>,
            ) -> pyo3::PyResult<(pyo3::Bound<'py, pyo3::types::PyTuple>, pyo3::Bound<'py, pyo3::types::PyDict>)> {
                $crate::model::newargs(slf, is_given!($($positional)?))
            }

            /// Return a copy with the given fields replaced, checked as the constructor checks them.
            #[pyo3(signature = (**changes))]
            fn replace<'py>(
                slf: &pyo3::Bound<'py, Self>,
                changes: Option<&pyo3::Bound<'py, pyo3::types::PyDict>>,
            ) -> pyo3::PyResult<pyo3::Bound<'py, pyo3::PyAny>> {
                $crate::model::replaced(slf, changes)
            }

            $(
                #[classattr]
                #[pyo3(name = "type")]
                fn entry_type(py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Bound<'_, pyo3::PyAny>> {
                    $crate::enums::member(py, sdf::EntryType::$etype)
                }

                /// Arc identity of the entry.
                #[getter]
                fn key(&self) -> $crate::delays::PyArcKey {
                    $crate::model::EntryClass::key(self)
                }

                $(
                    /// Ports of the entry in SDF order.
                    #[getter]
                    fn $pins<'py>(&self, py: pyo3::Python<'py>) -> pyo3::PyResult<pyo3::Bound<'py, pyo3::PyAny>> {
                        $crate::model::ToPy::to_py(&$crate::model::EntryClass::key(self).0.pins, py)
                    }
                )?
            )?

            $($methods)*
        }
    };
}

macro_rules! stored {
    ($entry:ident, $field:ident) => {
        &$entry.$field
    };
    ($entry:ident, $field:ident, $stored:ident) => {
        &$entry.$stored
    };
}

macro_rules! default_text {
    () => {
        None
    };
    (None) => {
        Some("None")
    };
    (Vec::new()) => {
        Some("()")
    };
}

macro_rules! entry {
    (
        $(#[doc = $doc:expr])*
        struct $class:ident($inner:ty) as $name:literal in $module:literal, $etype:ident $(, $pins:ident)?;
        { $($field:ident: $ty:ty $(as $stored:ident)? $(= $default:ident $(:: $empty:ident ())?)?),* $(,)? }
        $(text_signature $text:literal)?
        => $new:expr
    ) => {
        impl $crate::model::Declared for $class {
            const PINS: bool = is_given!($($pins)?);

            fn declared_fields() -> Vec<$crate::model::DeclaredField> {
                vec![$((
                    stringify!($field),
                    <$ty as $crate::model::Argument>::takes(),
                    <$ty as $crate::model::Argument>::reads(),
                    default_text!($($default $(:: $empty ())?)?),
                )),*]
            }
        }

        model! {
            $(#[doc = $doc])*
            struct $class($inner) as $name in $module;
            fields(entry) { $($field: stored!(entry, $field $(, $stored)?)),* }
            entry($etype $(, $pins)?);
            {
                #[new]
                #[pyo3(signature = (*, $($field $(= $default $(:: $empty ())?)?),*) $(, text_signature = $text)?)]
                fn new($($field: $ty),*) -> pyo3::PyResult<Self> {
                    $(let $field = $crate::model::Argument::unwrap_py($field);)*
                    $new.map(Self).map_err($crate::errors::model_error)
                }
            }
        }
    };
}

macro_rules! entry_classes {
    ($callback:ident) => {
        $callback!(
            $crate::delays::PyIopath,
            $crate::delays::PyInterconnect,
            $crate::delays::PyPort,
            $crate::delays::PyDevice,
            $crate::delays::PyNetDelay,
            $crate::delays::PyPathPulse,
            $crate::delays::PyPathPulsePercent,
            $crate::checks::PySetup,
            $crate::checks::PyHold,
            $crate::checks::PySetupHold,
            $crate::checks::PyRecovery,
            $crate::checks::PyRemoval,
            $crate::checks::PyRecrem,
            $crate::checks::PyWidth,
            $crate::checks::PyPeriod,
            $crate::checks::PySkew,
            $crate::checks::PyBidirectSkew,
            $crate::checks::PyNoChange,
            $crate::timingenv::PyPathConstraint,
            $crate::timingenv::PySumConstraint,
            $crate::timingenv::PyDiffConstraint,
            $crate::timingenv::PyPeriodConstraint,
            $crate::timingenv::PySkewConstraint,
            $crate::timingenv::PyArrival,
            $crate::timingenv::PyDeparture,
            $crate::timingenv::PySlack,
            $crate::timingenv::PyWaveform,
            $crate::sdffile::PyLabel
        )
    };
}

macro_rules! aux_model_classes {
    ($callback:ident) => {
        $callback!(
            $crate::delays::PyCond,
            $crate::delays::PyCondElse,
            $crate::delays::PyPortSpec,
            $crate::delays::PyTimingPortSpec,
            $crate::delays::PyRetain,
            $crate::delays::PyArcKey,
            $crate::timingenv::PyConstraintPath,
            $crate::timingenv::PyWaveformEdge,
            $crate::sdffile::PyHeader
        )
    };
}

pub type DeclaredField = (&'static str, String, String, Option<&'static str>);

pub trait Declared {
    const PINS: bool;
    fn declared_fields() -> Vec<DeclaredField>;
}

pub trait EntryClass {
    fn entry(&self) -> sdf::Entry;

    fn key(&self) -> crate::delays::PyArcKey {
        crate::delays::PyArcKey(self.entry().key())
    }
}
