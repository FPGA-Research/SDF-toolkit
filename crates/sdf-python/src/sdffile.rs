use crate::enums::{Member, member};
use crate::errors::model_error;
use crate::model::{ToPy, dataclass_repr};
use crate::values::{Arg, PyDelayValues, PyTimescale};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyMapping, PyString, PyTuple, PyType};
use pyo3::{PyTraverseError, PyVisit};
use sdf::{DelayMode, Divider, Header, Label, Timescale};
use std::str::FromStr;

model! {
    /// A ``LABEL`` value: the delay a model variable such as a specparam takes.
    ///
    /// *name* is the identifier of the variable, not a port.
    struct PyLabel(Label) as "Label" in "sdf_toolkit.core.sdffile";
    fields(e) { name: &e.name, mode: &e.mode, delay: &e.delay }
    entry(Label);
    {
        #[new]
        #[pyo3(signature = (*, name, mode, delay))]
        fn new(name: String, mode: Member<DelayMode>, delay: PyDelayValues) -> Self {
            Self(Label {
                name,
                mode: mode.0,
                delay: delay.0,
            })
        }
    }
}

static HEADER_FIELD: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn header_field<'py>(py: Python<'py>, key: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    HEADER_FIELD
        .import(py, "sdf_toolkit.core.enums", "HeaderField")?
        .call1((key,))
}

fn written(header: &Header) -> [(&'static str, Option<String>); 11] {
    [
        ("sdfversion", header.sdfversion.clone()),
        ("design", header.design.clone()),
        ("vendor", header.vendor.clone()),
        ("program", header.program.clone()),
        ("version", header.version.clone()),
        ("divider", header.divider.map(|d| d.to_string())),
        ("date", header.date.clone()),
        ("voltage", header.voltage.clone()),
        ("process", header.process.clone()),
        ("temperature", header.temperature.clone()),
        ("timescale", header.timescale.map(|t| t.to_string())),
    ]
}

model! {
    /// SDF header fields as the file writes them; None marks an absent field.
    struct PyHeader(Header) as "SDFHeader" in "sdf_toolkit.core.sdffile", positional;
    fields(h) {
        sdfversion: &h.sdfversion,
        design: &h.design,
        vendor: &h.vendor,
        program: &h.program,
        version: &h.version,
        divider: &h.divider,
        date: &h.date,
        voltage: &h.voltage,
        process: &h.process,
        temperature: &h.temperature,
        timescale: &h.timescale,
    }
    {
        #[new]
        #[pyo3(signature = (
            sdfversion = None,
            design = None,
            vendor = None,
            program = None,
            version = None,
            divider = None,
            date = None,
            voltage = None,
            process = None,
            temperature = None,
            timescale = None,
        ))]
        #[allow(clippy::too_many_arguments)]
        fn new(
            sdfversion: Option<String>,
            design: Option<String>,
            vendor: Option<String>,
            program: Option<String>,
            version: Option<String>,
            divider: Option<Member<Divider>>,
            date: Option<String>,
            voltage: Option<String>,
            process: Option<String>,
            temperature: Option<String>,
            timescale: Option<PyRef<'_, PyTimescale>>,
        ) -> Self {
            Self(Header {
                sdfversion,
                design,
                vendor,
                program,
                version,
                divider: divider.map(|d| d.0),
                date,
                voltage,
                process,
                temperature,
                timescale: timescale.map(|t| t.0),
            })
        }

        /// The timescale in force: the file's, else the 1 ns IEEE 1497 default.
        #[getter]
        fn effective_timescale(&self) -> PyTimescale {
            PyTimescale(self.0.effective_timescale())
        }

        /// The divider in force: the file's, else the ``.`` IEEE 1497 default.
        #[getter]
        fn effective_divider<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
            member(py, self.0.effective_divider())
        }

        /// Return this header with every field *later* sets taking its place.
        fn merged(&self, later: PyRef<'_, Self>) -> Self {
            Self(self.0.clone().merged(later.0.clone()))
        }

        /// Return the fields the file sets, written as in SDF.
        fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
            let dict = PyDict::new(py);
            for (name, value) in written(&self.0) {
                if let Some(value) = value {
                    dict.set_item(header_field(py, PyString::new(py, name).as_any())?, value)?;
                }
            }
            Ok(dict)
        }

        /// Rebuild a header from ``to_dict`` output.
        ///
        /// A key that is not a header field, or a divider or timescale that is
        /// not valid SDF, raises ValueError.
        #[classmethod]
        fn from_dict<'py>(class: &Bound<'py, PyType>, data: &Bound<'py, PyMapping>) -> PyResult<Bound<'py, PyAny>> {
            let py = class.py();
            let kwargs = PyDict::new(py);
            for item in data.items()?.iter() {
                let (key, value) = item.extract::<(Bound<'py, PyAny>, Bound<'py, PyAny>)>()?;
                let field = header_field(py, &key)?.str()?;
                let value = match field.to_str()? {
                    "divider" => member(py, value.extract::<Member<Divider>>()?.0)?,
                    "timescale" => {
                        let timescale = Timescale::from_str(value.extract::<&str>()?).map_err(model_error)?;
                        timescale.to_py(py)?
                    }
                    _ => value,
                };
                kwargs.set_item(field, value)?;
            }
            class.call((), Some(&kwargs))
        }
    }
}

static SDFFILE_MODULE: PyOnceLock<Py<PyModule>> = PyOnceLock::new();

fn sdffile_function<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    SDFFILE_MODULE
        .get_or_try_init(py, || py.import("sdf_toolkit.core.sdffile").map(Bound::unbind))?
        .bind(py)
        .getattr(name)
}

fn map_cells<'py>(
    py: Python<'py>,
    cells: &Bound<'py, PyMapping>,
    convert: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let converted = PyDict::new(py);
    for item in cells.items()?.iter() {
        let (cell_type, instances) = item.extract::<(Bound<'py, PyAny>, Bound<'py, PyMapping>)>()?;
        let by_instance = PyDict::new(py);
        for item in instances.items()?.iter() {
            let (instance, entries) = item.extract::<(Bound<'py, PyAny>, Bound<'py, PyAny>)>()?;
            let entries = entries
                .try_iter()?
                .map(|entry| convert.call1((entry?,)))
                .collect::<PyResult<Vec<_>>>()?;
            by_instance.set_item(instance, PyList::new(py, entries)?)?;
        }
        converted.set_item(cell_type, by_instance)?;
    }
    Ok(converted)
}

/// Top-level SDF file: header and the entries of every cell instance.
///
/// *cells* maps a cell type to its instances and each instance to its
/// entries in file order.  It is a plain dict, changed in place by callers.
#[pyclass(name = "SDFFile", module = "sdf_toolkit.core.sdffile")]
pub struct PySDFFile {
    #[pyo3(get, set)]
    pub header: Py<PyHeader>,
    #[pyo3(get, set)]
    pub cells: Py<PyDict>,
}

impl PySDFFile {
    fn kwargs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let kwargs = PyDict::new(py);
        kwargs.set_item("header", &self.header)?;
        kwargs.set_item("cells", &self.cells)?;
        Ok(kwargs)
    }
}

#[pymethods]
impl PySDFFile {
    #[classattr]
    fn __match_args__() -> (&'static str, &'static str) {
        ("header", "cells")
    }

    #[new]
    #[pyo3(signature = (header = Arg::Omitted, cells = Arg::Omitted))]
    fn new(py: Python<'_>, header: Arg<'_>, cells: Arg<'_>) -> PyResult<Self> {
        let header = match header {
            Arg::Omitted => Py::new(py, PyHeader(Header::default()))?,
            Arg::Given(header) => header.cast_into::<PyHeader>()?.unbind(),
        };
        let cells = match cells {
            Arg::Omitted => PyDict::new(py).unbind(),
            Arg::Given(cells) => cells.cast_into::<PyDict>()?.unbind(),
        };
        Ok(Self { header, cells })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.header)?;
        visit.call(&self.cells)
    }

    fn __eq__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let Ok(other) = other.cast::<Self>() else {
            return Ok(py.NotImplemented());
        };
        let other = other.borrow();
        let equal = self.header.get() == other.header.get() && self.cells.bind(py).eq(other.cells.bind(py))?;
        Ok(equal.into_pyobject(py)?.to_owned().into_any().unbind())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        dataclass_repr(
            "SDFFile",
            vec![
                ("header", self.header.bind(py).clone().into_any()),
                ("cells", self.cells.bind(py).clone().into_any()),
            ],
        )
    }

    fn __getnewargs_ex__<'py>(&self, py: Python<'py>) -> PyResult<(Bound<'py, PyTuple>, Bound<'py, PyDict>)> {
        Ok((PyTuple::empty(py), self.kwargs(py)?))
    }

    /// Return a new file with the given fields replaced; *cells* is shared, not copied.
    #[pyo3(signature = (**changes))]
    fn replace<'py>(&self, py: Python<'py>, changes: Option<&Bound<'py, PyDict>>) -> PyResult<Bound<'py, PyAny>> {
        let kwargs = self.kwargs(py)?;
        if let Some(changes) = changes {
            kwargs.update(changes.as_mapping())?;
        }
        py.get_type::<Self>().call((), Some(&kwargs))
    }

    /// Return the file as JSON-ready nested dictionaries and lists.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let header = PyDict::new(py);
        for (name, value) in written(&self.header.get().0) {
            if let Some(value) = value {
                header.set_item(name, value)?;
            }
        }
        let dict = PyDict::new(py);
        dict.set_item("header", header)?;
        let cells = self.cells.bind(py).as_mapping();
        dict.set_item("cells", map_cells(py, cells, &sdffile_function(py, "entry_to_dict")?)?)?;
        Ok(dict)
    }

    /// Rebuild a file from ``to_dict`` output.
    ///
    /// Any part of *data* that does not describe a valid entry or header
    /// raises ValueError.
    #[classmethod]
    fn from_dict(class: &Bound<'_, PyType>, data: &Bound<'_, PyMapping>) -> PyResult<Self> {
        let py = class.py();
        let header = PyHeader::from_dict(&py.get_type::<PyHeader>(), data.get_item("header")?.cast()?)?;
        let cells = data.get_item("cells")?;
        let entry_from_dict = sdffile_function(py, "entry_from_dict")?;
        Ok(Self {
            header: header.cast_into::<PyHeader>()?.unbind(),
            cells: map_cells(py, cells.cast()?, &entry_from_dict)?.unbind(),
        })
    }
}
