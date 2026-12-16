use crate::values::arithmetic_error;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFrozenSet, PyTuple};
use sdf::graph::LoopPlace;
use sdf::parser::ParseError;
use sdf::{GraphError, ModelError, SearchError};

pyo3::import_exception!(sdf_toolkit.core.values, SDFModelError);
pyo3::import_exception!(sdf_toolkit.core.values, MissingDelayError);
pyo3::import_exception!(sdf_toolkit.core.values, UnalignableDelayError);
pyo3::import_exception!(networkx, NodeNotFound);
pyo3::import_exception!(sdf_toolkit.core.pathgraph, TimingGraphError);
pyo3::import_exception!(sdf_toolkit.core.pathgraph, WildcardInstanceError);
pyo3::import_exception!(sdf_toolkit.core.pathgraph, IncrementWithoutBaseError);
pyo3::import_exception!(sdf_toolkit.core.pathgraph, UnplacedDeviceDelayError);
pyo3::import_exception!(sdf_toolkit.core.pathgraph, ConditionalPinDelayError);
pyo3::import_exception!(sdf_toolkit.core.pathgraph, NetDelayError);
pyo3::import_exception!(sdf_toolkit.parser.errors, StandardMismatchError);

pub fn model_error(error: ModelError) -> PyErr {
    SDFModelError::new_err(error.0)
}

pub fn graph_error(error: GraphError) -> PyErr {
    let message = error.to_string();
    match error {
        GraphError::WildcardInstance { .. } => WildcardInstanceError::new_err(message),
        GraphError::IncrementArcWithoutBase { .. }
        | GraphError::IncrementPortWithoutBase { .. }
        | GraphError::IncrementDeviceWithoutBase { .. } => IncrementWithoutBaseError::new_err(message),
        GraphError::ConditionalPinDelay { .. } => ConditionalPinDelayError::new_err(message),
        GraphError::NetDelay { .. } => NetDelayError::new_err(message),
        GraphError::UnplacedDevice { .. } => UnplacedDeviceDelayError::new_err(message),
        GraphError::Arithmetic(error) => arithmetic_error(error),
    }
}

fn loop_error(py: Python<'_>, cycle: &[String], place: LoopPlace) -> PyResult<PyErr> {
    let class = py.import("sdf_toolkit.core.pathgraph")?.getattr("TimingLoopError")?;
    let kwargs = PyDict::new(py);
    match place {
        LoopPlace::Between { source, sink } => {
            kwargs.set_item("source", source)?;
            kwargs.set_item("sink", sink)?;
        }
        LoopPlace::Downstream { seeds } => kwargs.set_item("seeds", seeds)?,
        LoopPlace::WholeGraph => {}
    }
    Ok(PyErr::from_value(
        class.call((PyTuple::new(py, cycle)?,), Some(&kwargs))?,
    ))
}

pub fn search_error(py: Python<'_>, error: SearchError) -> PyErr {
    let message = error.to_string();
    match error {
        SearchError::UnknownPin { .. } => NodeNotFound::new_err(message),
        SearchError::Loop { cycle, place } => {
            loop_error(py, &cycle, place).unwrap_or_else(|import_failure| import_failure)
        }
        SearchError::NoTargets
        | SearchError::NoSources
        | SearchError::NoSeeds
        | SearchError::NoArcToDisable { .. }
        | SearchError::NegativeWeight { .. }
        | SearchError::BestOfLongest
        | SearchError::WorstOfShortest => TimingGraphError::new_err(message),
    }
}

fn positioned(
    py: Python<'_>,
    class_name: &str,
    message: String,
    line: usize,
    column: usize,
    expected: impl IntoIterator<Item = String>,
) -> PyResult<PyErr> {
    let class = py.import("sdf_toolkit.parser.errors")?.getattr(class_name)?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("line", line)?;
    kwargs.set_item("column", column)?;
    kwargs.set_item("expected", PyFrozenSet::new(py, expected)?)?;
    Ok(PyErr::from_value(class.call((message,), Some(&kwargs))?))
}

pub fn parse_error(py: Python<'_>, error: ParseError) -> PyErr {
    let raised = match error {
        ParseError::Syntax(e) => positioned(py, "SDFParseError", e.message, e.line, e.column, e.expected),
        ParseError::UnsupportedConstruct(e) => {
            positioned(py, "UnsupportedConstructError", e.message, e.line, e.column, [])
        }
        ParseError::StandardViolation(e) => positioned(py, "StandardViolationError", e.message, e.line, e.column, []),
        ParseError::StandardMismatch(message) => Ok(StandardMismatchError::new_err(message)),
        ParseError::Model(e) => Ok(model_error(e)),
        ParseError::Value(message) => Ok(PyValueError::new_err(message)),
    };
    raised.unwrap_or_else(|import_failure| import_failure)
}
