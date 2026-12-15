use crate::decimal::{decimal, decimal_repr, opt_decimal, opt_number, to_number};
use crate::enums::{Member, member};
use crate::errors::{MissingDelayError, SDFModelError, UnalignableDelayError, model_error};
use bigdecimal::ToPrimitive;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyTuple, PyType};
use sdf::number::decimal_str;
use sdf::{
    Corner, DelayArithmeticError, DelayValues, EdgeSelect, Number, PulseLimits, TimeUnit, Timescale, TimescaleValue,
    Transition, Values,
};
use std::str::FromStr;

type Reduced<'py, A> = (Bound<'py, PyType>, A);
type OptDecimal<'py> = Option<Bound<'py, PyAny>>;
type Tuple<'py> = Bound<'py, PyTuple>;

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

fn default_tolerance() -> Number {
    Number::from_str("1e-9").expect("1e-9 is a decimal")
}

fn tolerance(value: Arg<'_>) -> PyResult<Number> {
    value.or_keep(default_tolerance(), to_number)
}

fn number_or_none(value: &Bound<'_, PyAny>) -> PyResult<Option<Number>> {
    opt_number(Some(value).filter(|v| !v.is_none()))
}

pub fn call_on_decimal<'a, 'py>(function: &'a Bound<'py, PyAny>) -> impl FnMut(&Number) -> PyResult<Number> + 'a {
    move |number| to_number(&function.call1((decimal(function.py(), number)?,))?)
}

fn values_repr(values: &Values) -> String {
    format!(
        "Values(min={}, typ={}, max={})",
        decimal_repr(values.min.as_ref()),
        decimal_repr(values.typ.as_ref()),
        decimal_repr(values.max.as_ref())
    )
}

fn opt_repr<T>(value: Option<&T>, repr: impl Fn(&T) -> String) -> String {
    value.map_or_else(|| "None".to_owned(), repr)
}

fn pulse_limits_repr(limits: &PulseLimits) -> String {
    format!(
        "PulseLimits(reject={}, error={})",
        values_repr(&limits.reject),
        opt_repr(limits.error.as_ref(), values_repr)
    )
}

fn tuple_repr(items: Vec<String>) -> String {
    match items.as_slice() {
        [only] => format!("({only},)"),
        _ => format!("({})", items.join(", ")),
    }
}

fn delay_repr(delay: &DelayValues) -> String {
    let limits = delay
        .limits()
        .map(|limits| tuple_repr(limits.map(|limit| opt_repr(limit, pulse_limits_repr)).collect()));
    format!(
        "DelayValues(rvalues={}, limits={})",
        tuple_repr(delay.rvalues().map(values_repr).collect()),
        limits.as_deref().unwrap_or("None")
    )
}

pub fn arithmetic_error(error: DelayArithmeticError) -> PyErr {
    match error {
        DelayArithmeticError::PulseLimits(error) => model_error(error),
        DelayArithmeticError::Unalignable(error) => UnalignableDelayError::new_err(error.0),
    }
}

/// One SDF ``(min:typ:max)`` triple; ``None`` marks an omitted position.
///
/// >>> Values(min=0.1, typ=1, max=Decimal("0.30"))
/// Values(min=Decimal('0.1'), typ=Decimal('1'), max=Decimal('0.30'))
#[pyclass(
    frozen,
    eq,
    hash,
    from_py_object,
    name = "Values",
    module = "sdf_toolkit.core.values"
)]
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PyValues(pub Values);

#[pymethods]
impl PyValues {
    #[classattr]
    fn __match_args__() -> (&'static str, &'static str, &'static str) {
        ("min", "typ", "max")
    }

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

    #[getter]
    fn min<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        opt_decimal(py, self.0.min.as_ref())
    }

    #[getter]
    fn typ<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        opt_decimal(py, self.0.typ.as_ref())
    }

    #[getter]
    fn max<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        opt_decimal(py, self.0.max.as_ref())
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
        let dict = PyDict::new(py);
        dict.set_item("min", self.min(py)?)?;
        dict.set_item("typ", self.typ(py)?)?;
        dict.set_item("max", self.max(py)?)?;
        Ok(dict)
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
    #[pyo3(signature = (other, tolerance = Arg::Omitted))]
    fn approx_eq(&self, other: PyRef<'_, Self>, tolerance: Arg<'_>) -> PyResult<bool> {
        Ok(self.0.approx_eq(&other.0, &self::tolerance(tolerance)?))
    }

    /// Return a copy with the given corners replaced.
    #[pyo3(signature = (*, min = Arg::Omitted, typ = Arg::Omitted, max = Arg::Omitted))]
    fn replace(&self, min: Arg<'_>, typ: Arg<'_>, max: Arg<'_>) -> PyResult<Self> {
        Ok(Self(Values {
            min: min.or_keep(self.0.min.clone(), number_or_none)?,
            typ: typ.or_keep(self.0.typ.clone(), number_or_none)?,
            max: max.or_keep(self.0.max.clone(), number_or_none)?,
        }))
    }

    fn __repr__(&self) -> String {
        values_repr(&self.0)
    }

    fn __reduce__<'py>(
        slf: &Bound<'py, Self>,
    ) -> PyResult<Reduced<'py, (OptDecimal<'py>, OptDecimal<'py>, OptDecimal<'py>)>> {
        let (py, values) = (slf.py(), slf.get());
        Ok((slf.get_type(), (values.min(py)?, values.typ(py)?, values.max(py)?)))
    }
}

fn values_or_none(value: &Bound<'_, PyAny>) -> PyResult<Option<Values>> {
    if value.is_none() {
        return Ok(None);
    }
    Ok(Some(value.cast::<PyValues>()?.get().0.clone()))
}

/// The pulse limits a delval ``((delay) (r-limit) (e-limit))`` adds to a delay.
///
/// A pulse shorter than the r-limit is rejected; one shorter than the
/// e-limit drives the output to X.
#[pyclass(
    frozen,
    eq,
    hash,
    from_py_object,
    name = "PulseLimits",
    module = "sdf_toolkit.core.values"
)]
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PyPulseLimits(pub PulseLimits);

#[pymethods]
impl PyPulseLimits {
    #[classattr]
    fn __match_args__() -> (&'static str, &'static str) {
        ("reject", "error")
    }

    #[new]
    #[pyo3(signature = (reject, error = None))]
    fn new(reject: PyValues, error: Option<PyValues>) -> Self {
        Self(PulseLimits {
            reject: reject.0,
            error: error.map(|e| e.0),
        })
    }

    #[getter]
    fn reject(&self) -> PyValues {
        PyValues(self.0.reject.clone())
    }

    #[getter]
    fn error(&self) -> Option<PyValues> {
        self.0.error.clone().map(PyValues)
    }

    /// Apply *fn* to every present corner value of both limits.
    fn map(&self, r#fn: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.0.try_map(call_on_decimal(r#fn)).map(Self)
    }

    /// Compare both limits within *tolerance*.
    #[pyo3(signature = (other, tolerance = Arg::Omitted))]
    fn approx_eq(&self, other: PyRef<'_, Self>, tolerance: Arg<'_>) -> PyResult<bool> {
        Ok(self.0.approx_eq(&other.0, &self::tolerance(tolerance)?))
    }

    /// Return a copy with the given limits replaced.
    #[pyo3(signature = (*, reject = Arg::Omitted, error = Arg::Omitted))]
    fn replace(&self, reject: Arg<'_>, error: Arg<'_>) -> PyResult<Self> {
        Ok(Self(PulseLimits {
            reject: reject.or_keep(self.0.reject.clone(), |r| Ok(r.cast::<PyValues>()?.get().0.clone()))?,
            error: error.or_keep(self.0.error.clone(), values_or_none)?,
        }))
    }

    fn __repr__(&self) -> String {
        pulse_limits_repr(&self.0)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Reduced<'py, (PyValues, Option<PyValues>)>> {
        let limits = slf.get();
        Ok((slf.get_type(), (limits.reject(), limits.error())))
    }
}

type Limits = Option<Vec<Option<PulseLimits>>>;

fn limits_of(limits: Option<Vec<Option<PyPulseLimits>>>) -> Limits {
    limits.map(|limits| limits.into_iter().map(|l| l.map(|l| l.0)).collect())
}

fn rvalues_of(rvalues: Vec<PyValues>) -> Vec<Values> {
    rvalues.into_iter().map(|v| v.0).collect()
}

/// An SDF delay value list: 1, 2, 3, 6 or 12 rvalues in file order.
///
/// *limits* holds the pulse limits of each position, None where a position
/// is a plain rvalue; the whole field is None when no position has limits.
#[pyclass(
    frozen,
    eq,
    hash,
    from_py_object,
    name = "DelayValues",
    module = "sdf_toolkit.core.values"
)]
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PyDelayValues(pub DelayValues);

#[pymethods]
impl PyDelayValues {
    #[classattr]
    fn __match_args__() -> (&'static str, &'static str) {
        ("rvalues", "limits")
    }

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

    #[getter]
    fn rvalues<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.rvalues().map(|v| PyValues(v.clone())))
    }

    #[getter]
    fn limits<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0
            .limits()
            .map(|limits| PyTuple::new(py, limits.map(|l| l.cloned().map(PyPulseLimits))))
            .transpose()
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
                delay_repr(&self.0)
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
    #[pyo3(signature = (other, tolerance = Arg::Omitted))]
    fn approx_eq(&self, other: PyRef<'_, Self>, tolerance: Arg<'_>) -> PyResult<bool> {
        Ok(self.0.approx_eq(&other.0, &self::tolerance(tolerance)?))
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

    /// Return a copy with the given fields replaced.
    #[pyo3(signature = (*, rvalues = Arg::Omitted, limits = Arg::Omitted))]
    fn replace(&self, rvalues: Arg<'_>, limits: Arg<'_>) -> PyResult<Self> {
        let rvalues = rvalues.or_keep(self.0.rvalues().cloned().collect(), |r| Ok(rvalues_of(r.extract()?)))?;
        let kept = self
            .0
            .limits()
            .map(|limits| limits.map(Option::<&PulseLimits>::cloned).collect());
        let limits = limits.or_keep(kept, |l| Ok(limits_of(l.extract()?)))?;
        DelayValues::from_parts(rvalues, limits).map(Self).map_err(model_error)
    }

    fn __repr__(&self) -> String {
        delay_repr(&self.0)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Reduced<'py, (Tuple<'py>, Option<Tuple<'py>>)>> {
        let (py, delay) = (slf.py(), slf.get());
        Ok((slf.get_type(), (delay.rvalues(py)?, delay.limits(py)?)))
    }
}
