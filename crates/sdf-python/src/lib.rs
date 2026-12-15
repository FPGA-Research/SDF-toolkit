#[macro_use]
mod model;

mod checks;
mod decimal;
mod delays;
mod enums;
mod errors;
mod file;
mod graph;
mod sdffile;
mod timingenv;
mod values;

use crate::model::{Model, kwargs};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sdf::parser::{ParseOptions, SdfStandard};
use sdf::writer::CellTypeCase;

fn standard(name: &str) -> PyResult<SdfStandard> {
    [SdfStandard::Ovi30, SdfStandard::Ieee1497]
        .into_iter()
        .find(|s| s.cli_name() == name)
        .ok_or_else(|| PyValueError::new_err(format!("'{name}' is not an SDF standard")))
}

#[pyfunction]
#[pyo3(signature = (text, *, standard, loose_cond))]
fn parse_sdf(py: Python<'_>, text: &str, standard: Option<&str>, loose_cond: bool) -> PyResult<sdffile::PySDFFile> {
    let options = ParseOptions {
        standard: standard.map(self::standard).transpose()?,
        loose_cond,
    };
    let file = py
        .detach(|| sdf::parser::parse_sdf(text, &options))
        .map_err(|e| errors::parse_error(py, e))?;
    file::file_object(py, file)
}

#[pyfunction]
#[pyo3(signature = (timings, *, uppercase_celltype))]
fn emit_sdf(py: Python<'_>, timings: PyRef<'_, sdffile::PySDFFile>, uppercase_celltype: bool) -> PyResult<String> {
    let file = file::sdf_file(py, &timings)?;
    let case = if uppercase_celltype {
        CellTypeCase::Upper
    } else {
        CellTypeCase::AsWritten
    };
    Ok(py.detach(|| sdf::emit_sdf(&file, case)))
}

macro_rules! model_classes {
    ($callback:ident) => {
        $callback!(
            delays::PyCond,
            delays::PyCondElse,
            delays::PyPortSpec,
            delays::PyTimingPortSpec,
            delays::PyRetain,
            delays::PyArcKey,
            delays::PyIopath,
            delays::PyPort,
            delays::PyInterconnect,
            delays::PyDevice,
            delays::PyNetDelay,
            delays::PyPathPulse,
            delays::PyPathPulsePercent,
            checks::PySetup,
            checks::PyHold,
            checks::PyRecovery,
            checks::PyRemoval,
            checks::PySetupHold,
            checks::PyRecrem,
            checks::PySkew,
            checks::PyBidirectSkew,
            checks::PyNoChange,
            checks::PyWidth,
            checks::PyPeriod,
            timingenv::PyPathConstraint,
            timingenv::PyConstraintPath,
            timingenv::PySumConstraint,
            timingenv::PyDiffConstraint,
            timingenv::PyPeriodConstraint,
            timingenv::PySkewConstraint,
            timingenv::PyArrival,
            timingenv::PyDeparture,
            timingenv::PySlack,
            timingenv::PyWaveformEdge,
            timingenv::PyWaveform,
            sdffile::PyLabel,
            sdffile::PyHeader
        )
    };
}

/// Return the fields of an SDF model object by name, in definition order.
#[pyfunction]
fn field_values<'py>(model: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let py = model.py();
    macro_rules! dispatch {
        ($($class:ty),*) => {
            $(if let Ok(object) = model.cast::<$class>() {
                return kwargs(py, object.get().fields(py)?);
            })*
        };
    }
    model_classes!(dispatch);
    Err(PyTypeError::new_err(format!(
        "{} is not an SDF model class",
        model.get_type().name()?
    )))
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(parse_sdf, module)?)?;
    module.add_function(wrap_pyfunction!(emit_sdf, module)?)?;
    module.add_class::<graph::PyTimingGraph>()?;
    module.add_class::<graph::PyArrivals>()?;
    module.add_class::<values::PyTimescale>()?;
    module.add_class::<values::PyValues>()?;
    module.add_class::<values::PyPulseLimits>()?;
    module.add_class::<values::PyDelayValues>()?;
    module.add_function(wrap_pyfunction!(field_values, module)?)?;
    module.add_function(wrap_pyfunction!(decimal::format_number, module)?)?;
    module.add_class::<sdffile::PySDFFile>()?;
    macro_rules! add_classes {
        ($($class:ty),*) => {
            $(module.add_class::<$class>()?;)*
        };
    }
    model_classes!(add_classes);
    Ok(())
}
