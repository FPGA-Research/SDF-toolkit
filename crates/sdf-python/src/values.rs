use crate::decimal::{decimal, opt_decimal, opt_number, to_number};
use crate::enums::Member;
use crate::errors::{MissingDelayError, SDFModelError, UnalignableDelayError, model_error};
use crate::model::{Model, dataclass_repr, kwargs};
use bigdecimal::ToPrimitive;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyTuple, PyType};
use sdf::number::decimal_str;
use sdf::{
    Corner, DelayArithmeticError, DelayValues, EdgeSelect, Number, PulseLimits, TimeUnit, Timescale, TimescaleValue,
    Transition, Values,
};
use std::str::FromStr;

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

model! {
    /// An SDF ``TIMESCALE``: one of 1, 10 or 100 of a time unit.
    ///
    /// *value* is stored as an ``int``; a whole float or Decimal such as the
    /// ``1.0`` of ``1.0ns`` is taken as that integer.
    struct PyTimescale(Timescale) as "Timescale" in "sdf_toolkit.core.values", positional;
    fields(t) { value: &t.value, unit: &t.unit }
    {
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

        /// Length of one timescale step in femtoseconds.
        #[getter]
        fn femtoseconds(&self) -> u64 {
            self.0.femtoseconds()
        }

        fn __str__(&self) -> String {
            self.0.to_string()
        }
    }
}

pub struct Tolerance(Number);

impl Default for Tolerance {
    fn default() -> Self {
        Self(Number::from_str("1e-9").expect("1e-9 is a decimal"))
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for Tolerance {
    type Error = PyErr;

    fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        to_number(&value).map(Self)
    }
}

pub fn call_on_decimal<'a, 'py>(function: &'a Bound<'py, PyAny>) -> impl FnMut(&Number) -> PyResult<Number> + 'a {
    move |number| to_number(&function.call1((decimal(function.py(), number)?,))?)
}

pub fn arithmetic_error(error: DelayArithmeticError) -> PyErr {
    match error {
        DelayArithmeticError::PulseLimits(error) => model_error(error),
        DelayArithmeticError::Unalignable(error) => UnalignableDelayError::new_err(error.0),
    }
}

model! {
    /// One SDF ``(min:typ:max)`` triple; ``None`` marks an omitted position.
    ///
    /// >>> Values(min=0.1, typ=1, max=Decimal("0.30"))
    /// Values(min=Decimal('0.1'), typ=Decimal('1'), max=Decimal('0.30'))
    struct PyValues(Values) as "Values" in "sdf_toolkit.core.values", positional;
    fields(v) { min: &v.min, typ: &v.typ, max: &v.max }
    {
        #[new]
        #[pyo3(signature = (min = None, typ = None, max = None))]
        fn new(
            min: Option<&Bound<'_, PyAny>>,
            typ: Option<&Bound<'_, PyAny>>,
            max: Option<&Bound<'_, PyAny>>,
        ) -> PyResult<Self> {
            Ok(Self(Values {
                min: opt_number(min)?,
                typ: opt_number(typ)?,
                max: opt_number(max)?,
            }))
        }

        /// Return a triple with *value* at every corner, as ``(value)`` means.
        #[classmethod]
        fn uniform(_class: &Bound<'_, PyType>, value: &Bound<'_, PyAny>) -> PyResult<Self> {
            Ok(Self(Values::uniform(to_number(value)?)))
        }

        /// Return the value at *corner*, or None if the file omits it.
        fn at<'py>(&self, py: Python<'py>, corner: Member<Corner>) -> PyResult<Option<Bound<'py, PyAny>>> {
            opt_decimal(py, self.0.at(corner.0))
        }

        /// Report whether every corner is omitted, as in an SDF ``()``.
        fn is_empty(&self) -> bool {
            self.0.is_empty()
        }

        /// Return the triple keyed by corner name.
        fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
            kwargs(py, self.fields(py)?)
        }

        /// Apply *fn* to every present corner value.
        fn map(&self, r#fn: &Bound<'_, PyAny>) -> PyResult<Self> {
            self.0.try_map(call_on_decimal(r#fn)).map(Self)
        }

        fn __add__(&self, other: PyRef<'_, Self>) -> Self {
            Self(self.0.add(&other.0))
        }

        fn __sub__(&self, other: PyRef<'_, Self>) -> Self {
            Self(self.0.sub(&other.0))
        }

        fn __neg__(&self) -> Self {
            Self(self.0.neg())
        }

        /// Scale every present corner value by *scalar*, read as ``to_decimal`` reads it.
        fn __mul__(&self, scalar: &Bound<'_, PyAny>) -> PyResult<Self> {
            Ok(Self(self.0.scale(&to_number(scalar)?)))
        }

        fn __rmul__(&self, scalar: &Bound<'_, PyAny>) -> PyResult<Self> {
            self.__mul__(scalar)
        }

        /// Compare within *tolerance*; an omitted corner matches only an omitted one.
        #[pyo3(signature = (other, tolerance = Tolerance::default()))]
        fn approx_eq(&self, other: PyRef<'_, Self>, tolerance: Tolerance) -> bool {
            self.0.approx_eq(&other.0, &tolerance.0)
        }
    }
}

model! {
    /// The pulse limits a delval ``((delay) (r-limit) (e-limit))`` adds to a delay.
    ///
    /// A pulse shorter than the r-limit is rejected; one shorter than the
    /// e-limit drives the output to X.
    struct PyPulseLimits(PulseLimits) as "PulseLimits" in "sdf_toolkit.core.values", positional;
    fields(l) { reject: &l.reject, error: &l.error }
    {
        #[new]
        #[pyo3(signature = (reject, error = None))]
        fn new(reject: PyValues, error: Option<PyValues>) -> Self {
            Self(PulseLimits {
                reject: reject.0,
                error: error.map(|e| e.0),
            })
        }

        /// Apply *fn* to every present corner value of both limits.
        fn map(&self, r#fn: &Bound<'_, PyAny>) -> PyResult<Self> {
            self.0.try_map(call_on_decimal(r#fn)).map(Self)
        }

        /// Compare both limits within *tolerance*.
        #[pyo3(signature = (other, tolerance = Tolerance::default()))]
        fn approx_eq(&self, other: PyRef<'_, Self>, tolerance: Tolerance) -> bool {
            self.0.approx_eq(&other.0, &tolerance.0)
        }
    }
}

type Limits = Option<Vec<Option<PulseLimits>>>;

fn limits_of(limits: Option<Vec<Option<PyPulseLimits>>>) -> Limits {
    limits.map(|limits| limits.into_iter().map(|l| l.map(|l| l.0)).collect())
}

fn limits_held(delay: &DelayValues) -> Limits {
    let limits = delay.limits()?;
    Some(limits.map(Option::<&PulseLimits>::cloned).collect())
}

fn rvalues_of(rvalues: Vec<PyValues>) -> Vec<Values> {
    rvalues.into_iter().map(|v| v.0).collect()
}

model! {
    /// An SDF delay value list: 1, 2, 3, 6 or 12 rvalues in file order.
    ///
    /// *limits* holds the pulse limits of each position, None where a position
    /// is a plain rvalue; the whole field is None when no position has limits.
    struct PyDelayValues(DelayValues) as "DelayValues" in "sdf_toolkit.core.values", positional;
    fields(d) { rvalues: &d.rvalues().cloned().collect::<Vec<_>>(), limits: &limits_held(d) }
    {
        #[new]
        #[pyo3(signature = (rvalues, limits = None))]
        fn new(rvalues: Vec<PyValues>, limits: Option<Vec<Option<PyPulseLimits>>>) -> PyResult<Self> {
            DelayValues::from_parts(rvalues_of(rvalues), limits_of(limits))
                .map(Self)
                .map_err(model_error)
        }

        /// Build a delay from rvalues given in SDF order, padded as ``padded``.
        #[classmethod]
        #[pyo3(signature = (*rvalues))]
        fn of(_class: &Bound<'_, PyType>, rvalues: Vec<PyValues>) -> PyResult<Self> {
            DelayValues::padded_parts(rvalues_of(rvalues), None)
                .map(Self)
                .map_err(model_error)
        }

        /// Build a delay, filling a 4- or 5-rvalue list to 6 and 7 to 11 to 12.
        ///
        /// The filled positions are empty rvalues without pulse limits.
        #[classmethod]
        #[pyo3(signature = (rvalues, limits = None))]
        fn padded(
            _class: &Bound<'_, PyType>,
            rvalues: Vec<PyValues>,
            limits: Option<Vec<Option<PyPulseLimits>>>,
        ) -> PyResult<Self> {
            DelayValues::padded_parts(rvalues_of(rvalues), limits_of(limits))
                .map(Self)
                .map_err(model_error)
        }

        /// Return the rvalue that times *transition*; an X transition needs 12 rvalues.
        fn for_transition(&self, transition: Member<Transition>) -> PyResult<PyValues> {
            self.0
                .for_transition(transition.0)
                .map(|v| PyValues(v.clone()))
                .map_err(model_error)
        }

        /// Reduce the delay to one number at *corner*, selected by *edge*.
        #[pyo3(signature = (*, corner = Member(Corner::Max), edge = Member(EdgeSelect::Worst)))]
        fn scalar<'py>(
            &self,
            py: Python<'py>,
            corner: Member<Corner>,
            edge: Member<EdgeSelect>,
        ) -> PyResult<Bound<'py, PyAny>> {
            match self.0.scalar(corner.0, edge.0) {
                Some(number) => decimal(py, number),
                None => Err(MissingDelayError::new_err(format!(
                    "No {} delay for edge selection {} in {}",
                    corner.0,
                    edge.0,
                    dataclass_repr("DelayValues", self.fields(py)?)?
                ))),
            }
        }

        /// Bring two delays to one rvalue form that keeps every transition.
        fn aligned<'py>(
            &self,
            py: Python<'py>,
            other: PyRef<'_, Self>,
        ) -> PyResult<(Bound<'py, PyTuple>, Bound<'py, PyTuple>)> {
            let (mine, theirs) = self
                .0
                .aligned(&other.0)
                .map_err(|e| UnalignableDelayError::new_err(e.0))?;
            let tuple = |values: Vec<&Values>| PyTuple::new(py, values.into_iter().map(|v| PyValues(v.clone())));
            Ok((tuple(mine)?, tuple(theirs)?))
        }

        fn __add__(&self, other: PyRef<'_, Self>) -> PyResult<Self> {
            self.0.add(&other.0).map(Self).map_err(arithmetic_error)
        }

        fn __sub__(&self, other: PyRef<'_, Self>) -> PyResult<Self> {
            self.0.sub(&other.0).map(Self).map_err(arithmetic_error)
        }

        /// Apply *fn* to every present value, pulse limits included.
        fn map(&self, r#fn: &Bound<'_, PyAny>) -> PyResult<Self> {
            self.0.try_map(call_on_decimal(r#fn)).map(Self)
        }

        /// Scale every rvalue and pulse limit by *scalar*, read as ``to_decimal`` reads it.
        fn __mul__(&self, scalar: &Bound<'_, PyAny>) -> PyResult<Self> {
            Ok(Self(self.0.scale(&to_number(scalar)?)))
        }

        /// Compare two delays with the same rvalue count within *tolerance*.
        #[pyo3(signature = (other, tolerance = Tolerance::default()))]
        fn approx_eq(&self, other: PyRef<'_, Self>, tolerance: Tolerance) -> bool {
            self.0.approx_eq(&other.0, &tolerance.0)
        }

        /// Return the rvalues in file order, each keyed by corner name.
        fn to_list<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
            let dicts = self
                .0
                .rvalues()
                .map(|v| PyValues(v.clone()).to_dict(py))
                .collect::<PyResult<Vec<_>>>()?;
            PyList::new(py, dicts)
        }
    }
}
