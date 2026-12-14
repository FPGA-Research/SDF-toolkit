mod classes;
mod errors;
mod from_python;

use pyo3::prelude::*;
use sdf::writer::CellTypeCase;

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
    module.add_function(wrap_pyfunction!(emit_sdf, module)?)?;
    Ok(())
}
