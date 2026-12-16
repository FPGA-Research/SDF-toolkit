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

use crate::model::{Declared, DeclaredField, Model, kwargs};
use pyo3::PyClass;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sdf::parser::{ParseOptions, SdfStandard};
use sdf::writer::CellTypeCase;

fn standard(name: &str) -> PyResult<SdfStandard> {
    name.parse()
        .map_err(|_| PyValueError::new_err(format!("'{name}' is not an SDF standard")))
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
    entry_classes!(dispatch);
    aux_model_classes!(dispatch);
    Err(PyTypeError::new_err(format!(
        "{} is not an SDF model class",
        model.get_type().name()?
    )))
}

type DeclaredEntry = (String, bool, Vec<DeclaredField>);

/// Return the name, the presence of ``pins`` and the fields of each entry class, for its stub.
#[pyfunction]
fn _declared_entries() -> Vec<DeclaredEntry> {
    macro_rules! declared {
        ($($class:ty),*) => {
            vec![$((<$class as PyClass>::NAME.to_string(), <$class>::PINS, <$class>::declared_fields())),*]
        };
    }
    entry_classes!(declared)
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(parse_sdf, module)?)?;
    module.add_function(wrap_pyfunction!(emit_sdf, module)?)?;
    module.setattr("_declared_entries", wrap_pyfunction!(_declared_entries, module)?)?;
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
    entry_classes!(add_classes);
    aux_model_classes!(add_classes);
    Ok(())
}
