mod classes;
mod decimal;
mod enums;
mod errors;
mod from_python;
mod to_python;
mod values;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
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
fn parse_sdf<'py>(
    py: Python<'py>,
    text: &str,
    standard: Option<&str>,
    loose_cond: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let options = ParseOptions {
        standard: standard.map(self::standard).transpose()?,
        loose_cond,
    };
    let file = py
        .detach(|| sdf::parser::parse_sdf(text, &options))
        .map_err(|e| errors::parse_error(py, e))?;
    to_python::ToPython::new(py)?.file(&file)
}

#[pyfunction]
#[pyo3(signature = (timings, *, uppercase_celltype))]
fn emit_sdf(py: Python<'_>, timings: &Bound<'_, PyAny>, uppercase_celltype: bool) -> PyResult<String> {
    let file = from_python::FromPython::new(py)?.file(timings)?;
    let case = if uppercase_celltype {
        CellTypeCase::Upper
    } else {
        CellTypeCase::AsWritten
    };
    Ok(py.detach(|| sdf::emit_sdf(&file, case)))
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(parse_sdf, module)?)?;
    module.add_function(wrap_pyfunction!(emit_sdf, module)?)?;
    module.add_class::<values::PyTimescale>()?;
    module.add_class::<values::PyValues>()?;
    module.add_class::<values::PyPulseLimits>()?;
    module.add_class::<values::PyDelayValues>()?;
    Ok(())
}
