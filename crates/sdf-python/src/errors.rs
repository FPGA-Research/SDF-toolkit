use pyo3::PyErr;
use sdf::ModelError;

pyo3::import_exception!(sdf_toolkit.core.values, SDFModelError);

pub fn model_error(error: ModelError) -> PyErr {
    SDFModelError::new_err(error.0)
}
