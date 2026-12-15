use crate::enums::{Member, member};
use crate::errors::graph_error;
use crate::file::sdf_file;
use crate::model::ToPy;
use crate::sdffile::PySDFFile;
use crate::values::PyDelayValues;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyFrozenSet, PyString, PyTuple, PyType};
use sdf::{EntryType, TimingArc};
use std::collections::HashMap;

static TIMING_EDGE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static REGISTER_INPUT: PyOnceLock<Py<PyType>> = PyOnceLock::new();

#[derive(FromPyObject)]
pub struct TimingEdge {
    source: String,
    sink: String,
    delay: PyDelayValues,
    entry_type: Member<EntryType>,
    cell_type: String,
    instance: String,
}

impl From<TimingEdge> for TimingArc {
    fn from(edge: TimingEdge) -> Self {
        Self {
            source: edge.source,
            sink: edge.sink,
            delay: edge.delay.0,
            entry_type: edge.entry_type.0,
            cell_type: edge.cell_type,
            instance: edge.instance,
        }
    }
}

/// Arcs and registers of a timing graph, in the order the entries bring them in.
#[pyclass(frozen, get_all, name = "TimingArcs", module = "sdf_toolkit._native")]
pub struct PyTimingArcs {
    arcs: Py<PyTuple>,
    register_inputs: Py<PyTuple>,
    register_instances: Py<PyFrozenSet>,
    register_data: Py<PyFrozenSet>,
    register_clocks: Py<PyFrozenSet>,
}

/// One Python string per distinct name, since every pin names several arcs.
#[derive(Default)]
struct Names<'a, 'py>(HashMap<&'a str, Bound<'py, PyString>>);

impl<'a, 'py> Names<'a, 'py> {
    fn get(&mut self, py: Python<'py>, name: &'a str) -> Bound<'py, PyString> {
        self.0.entry(name).or_insert_with(|| PyString::new(py, name)).clone()
    }
}

#[pyfunction]
#[pyo3(signature = (sdf, *, base, traverse_registers))]
pub fn timing_arcs(
    py: Python<'_>,
    sdf: PyRef<'_, PySDFFile>,
    base: Vec<TimingEdge>,
    traverse_registers: bool,
) -> PyResult<PyTimingArcs> {
    let file = sdf_file(py, &sdf)?;
    let base = base.into_iter().map(TimingArc::from).collect();
    let built = py
        .detach(|| sdf::TimingArcs::build(&file, base, traverse_registers))
        .map_err(graph_error)?;

    let module = "sdf_toolkit.core.pathgraph";
    let timing_edge = TIMING_EDGE.import(py, module, "TimingEdge")?;
    let register_input = REGISTER_INPUT.import(py, module, "RegisterInput")?;
    let mut names = Names::default();
    let arcs = built
        .arcs
        .iter()
        .map(|arc| {
            timing_edge.call1((
                names.get(py, &arc.source),
                names.get(py, &arc.sink),
                arc.delay.to_py(py)?,
                member(py, arc.entry_type)?,
                names.get(py, &arc.cell_type),
                names.get(py, &arc.instance),
            ))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let register_inputs = built
        .register_inputs
        .iter()
        .map(|input| {
            register_input.call1((
                names.get(py, &input.data),
                names.get(py, &input.clock),
                input.setup.to_py(py)?,
                input.hold.to_py(py)?,
            ))
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyTimingArcs {
        arcs: PyTuple::new(py, arcs)?.unbind(),
        register_inputs: PyTuple::new(py, register_inputs)?.unbind(),
        register_instances: PyFrozenSet::new(py, &built.register_instances)?.unbind(),
        register_data: PyFrozenSet::new(py, &built.register_data)?.unbind(),
        register_clocks: PyFrozenSet::new(py, &built.register_clocks)?.unbind(),
    })
}
