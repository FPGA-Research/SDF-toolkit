use crate::decimal::{decimal, opt_decimal, to_number};
use crate::enums::{Member, member};
use crate::errors::{graph_error, search_error};
use crate::file::entry_of;
use crate::model::ToPy;
use crate::sdffile::PySDFFile;
use crate::values::{PyDelayValues, PyValues};
use bigdecimal::num_bigint::BigUint;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyFrozenSet, PyList, PyString, PyTuple, PyType};
use sdf::graph::{ArcId, Extreme, PinArrivals, TimingArcsBuilder};
use sdf::{
    Corner, Divider, EdgeSelect, EntryType, Number, RegisterInput, SearchError, TimingArc, TimingArcs, TimingGraph,
};
use std::collections::HashSet;
use std::sync::Arc;

const PATHGRAPH: &str = "sdf_toolkit.core.pathgraph";
static TIMING_EDGE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static REGISTER_INPUT: PyOnceLock<Py<PyType>> = PyOnceLock::new();

type Object<'py> = Bound<'py, PyAny>;
type Edges<'py> = Vec<Object<'py>>;
type EndpointRow<'a, 'py> = (&'a str, &'a str, Option<Object<'py>>, BigUint);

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

#[derive(FromPyObject)]
pub struct RegisterInputArg {
    data: String,
    clock: String,
    setup: Vec<PyValues>,
    hold: Vec<PyValues>,
}

impl From<RegisterInputArg> for RegisterInput {
    fn from(input: RegisterInputArg) -> Self {
        Self {
            data: input.data,
            clock: input.clock,
            setup: input.setup.into_iter().map(|v| v.0).collect(),
            hold: input.hold.into_iter().map(|v| v.0).collect(),
        }
    }
}

fn extreme(slowest: bool) -> Extreme {
    if slowest { Extreme::Latest } else { Extreme::Earliest }
}

/// The TimingEdge of each arc, made when Python first asks for it.
type EdgePool = Arc<Vec<PyOnceLock<Py<PyAny>>>>;

fn made_edge(edge: Py<PyAny>) -> PyOnceLock<Py<PyAny>> {
    let cell = PyOnceLock::new();
    Python::attach(|py| cell.set(py, edge)).expect("a new cell is empty");
    cell
}

fn edge<'py>(py: Python<'py>, graph: &TimingGraph, pool: &EdgePool, arc: ArcId) -> PyResult<Object<'py>> {
    let made = pool[arc as usize].get_or_try_init(py, || {
        let arc = graph.arc(arc);
        let class = TIMING_EDGE.import(py, PATHGRAPH, "TimingEdge")?;
        let made = class.call1((
            &arc.source,
            &arc.sink,
            arc.delay.to_py(py)?,
            member(py, arc.entry_type)?,
            &arc.cell_type,
            &arc.instance,
        ))?;
        Ok::<_, PyErr>(made.unbind())
    })?;
    Ok(made.bind(py).clone())
}

fn edges<'py>(
    py: Python<'py>,
    graph: &TimingGraph,
    pool: &EdgePool,
    arcs: impl IntoIterator<Item = ArcId>,
) -> PyResult<Edges<'py>> {
    arcs.into_iter().map(|arc| edge(py, graph, pool, arc)).collect()
}

/// An error of a search that also calls into Python.
struct Raised(PyErr);

impl From<SearchError> for Raised {
    fn from(error: SearchError) -> Self {
        Self(Python::attach(|py| search_error(py, error)))
    }
}

fn signals(py: Python<'_>) -> impl FnMut() -> Result<(), Raised> {
    let mut steps = 0_u32;
    move || {
        steps = steps.wrapping_add(1);
        if steps.is_multiple_of(1024) {
            py.check_signals().map_err(Raised)?;
        }
        Ok(())
    }
}

/// Timing graph with integer pins and arcs; TimingGraph of the Python package wraps it.
#[pyclass(frozen, name = "TimingGraph", module = "sdf_toolkit._native")]
pub struct PyTimingGraph {
    graph: Arc<TimingGraph>,
    pool: EdgePool,
}

impl PyTimingGraph {
    fn fresh(graph: TimingGraph) -> Self {
        let mut pool = Vec::new();
        pool.resize_with(graph.pool().len(), PyOnceLock::new);
        Self {
            graph: Arc::new(graph),
            pool: Arc::new(pool),
        }
    }

    fn derived(&self, graph: TimingGraph) -> Self {
        Self {
            graph: Arc::new(graph),
            pool: Arc::clone(&self.pool),
        }
    }

    fn edges_of<'py>(&self, py: Python<'py>, arcs: impl IntoIterator<Item = ArcId>) -> PyResult<Edges<'py>> {
        edges(py, &self.graph, &self.pool, arcs)
    }
}

#[pymethods]
impl PyTimingGraph {
    #[new]
    #[pyo3(signature = (*, pins, arcs, divider, register_inputs, register_instances, register_data, register_clocks))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        pins: Vec<String>,
        arcs: Vec<Py<PyAny>>,
        divider: Member<Divider>,
        register_inputs: Vec<RegisterInputArg>,
        register_instances: HashSet<String>,
        register_data: HashSet<String>,
        register_clocks: HashSet<String>,
    ) -> PyResult<Self> {
        let built = TimingArcs {
            arcs: arcs
                .iter()
                .map(|arc| Ok(arc.extract::<TimingEdge>(py)?.into()))
                .collect::<PyResult<_>>()?,
            register_inputs: register_inputs.into_iter().map(RegisterInput::from).collect(),
            register_instances: register_instances.into_iter().collect(),
            register_data: register_data.into_iter().collect(),
            register_clocks: register_clocks.into_iter().collect(),
        };
        Ok(Self {
            graph: Arc::new(TimingGraph::new(pins, built, divider.0)),
            pool: Arc::new(arcs.into_iter().map(made_edge).collect()),
        })
    }

    fn __getnewargs_ex__<'py>(&self, py: Python<'py>) -> PyResult<(Bound<'py, PyTuple>, Bound<'py, PyDict>)> {
        let kwargs = PyDict::new(py);
        kwargs.set_item("pins", self.pins(py)?)?;
        kwargs.set_item("arcs", self.arcs(py)?)?;
        kwargs.set_item("divider", self.divider(py)?)?;
        kwargs.set_item("register_inputs", self.register_inputs(py)?)?;
        kwargs.set_item(
            "register_instances",
            PyFrozenSet::new(py, self.graph.register_instances())?,
        )?;
        kwargs.set_item("register_data", PyFrozenSet::new(py, self.graph.register_data())?)?;
        kwargs.set_item("register_clocks", PyFrozenSet::new(py, self.graph.register_clocks())?)?;
        Ok((PyTuple::empty(py), kwargs))
    }

    /// Build the graph of *sdf* over the *base* arcs of its netlist.
    #[staticmethod]
    #[pyo3(signature = (sdf, *, base, traverse_registers))]
    fn build(
        py: Python<'_>,
        sdf: PyRef<'_, PySDFFile>,
        base: Vec<TimingEdge>,
        traverse_registers: bool,
    ) -> PyResult<Self> {
        let divider = sdf.header.get().0.effective_divider();
        let base = base.into_iter().map(TimingArc::from).collect();
        let mut builder = TimingArcsBuilder::new(base, divider, traverse_registers).map_err(graph_error)?;
        for (cell_type, instances) in sdf.cells.bind(py).iter() {
            let cell_type = cell_type.extract::<String>()?;
            for (instance, entries) in instances.cast::<PyDict>()?.iter() {
                let instance = instance.extract::<String>()?;
                let mut cell = builder.cell(&cell_type, &instance).map_err(graph_error)?;
                for entry in entries.try_iter()? {
                    cell.add(&entry_of(&entry?)?).map_err(graph_error)?;
                }
            }
        }
        let graph = py.detach(|| {
            let arcs = builder.finish()?;
            Ok(TimingGraph::new([], arcs, divider))
        });
        Ok(Self::fresh(graph.map_err(graph_error)?))
    }

    #[getter]
    fn divider<'py>(&self, py: Python<'py>) -> PyResult<Object<'py>> {
        member(py, self.graph.divider())
    }

    fn pins<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        PyList::new(py, self.graph.pins())
    }

    /// The arcs in the order they were added.
    fn arcs<'py>(&self, py: Python<'py>) -> PyResult<Edges<'py>> {
        self.edges_of(py, self.graph.arcs().iter().copied())
    }

    /// The arcs source pin by source pin.
    fn edges<'py>(&self, py: Python<'py>) -> PyResult<Edges<'py>> {
        self.edges_of(py, self.graph.edges())
    }

    fn successors<'py>(&self, py: Python<'py>, pin: &str) -> PyResult<Edges<'py>> {
        self.edges_of(py, self.graph.successors(pin).map_err(|e| search_error(py, e))?)
    }

    fn predecessors<'py>(&self, py: Python<'py>, pin: &str) -> PyResult<Edges<'py>> {
        self.edges_of(py, self.graph.predecessors(pin).map_err(|e| search_error(py, e))?)
    }

    fn startpoints(&self) -> Vec<&str> {
        self.graph.startpoints()
    }

    fn endpoints(&self) -> Vec<&str> {
        self.graph.endpoints()
    }

    fn primary_inputs(&self) -> Vec<&str> {
        self.graph.primary_inputs()
    }

    fn primary_outputs(&self) -> Vec<&str> {
        self.graph.primary_outputs()
    }

    fn register_inputs<'py>(&self, py: Python<'py>) -> PyResult<Vec<Object<'py>>> {
        let class = REGISTER_INPUT.import(py, PATHGRAPH, "RegisterInput")?;
        self.graph
            .register_inputs()
            .iter()
            .map(|input| class.call1((&input.data, &input.clock, input.setup.to_py(py)?, input.hold.to_py(py)?)))
            .collect()
    }

    fn within(&self, prefix: &str) -> Self {
        self.derived(self.graph.within(prefix))
    }

    fn combinational(&self) -> Self {
        self.derived(self.graph.combinational())
    }

    fn disabled(&self, py: Python<'_>, pairs: Vec<(String, String)>) -> PyResult<Self> {
        let graph = self.graph.disabled(&pairs).map_err(|e| search_error(py, e))?;
        Ok(self.derived(graph))
    }

    fn loops<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let loops = self
            .graph
            .loops()
            .into_iter()
            .map(|pins| PyFrozenSet::new(py, pins))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, loops)
    }

    #[pyo3(signature = (source, targets, *, reverse))]
    fn nearest_path(
        &self,
        py: Python<'_>,
        source: &str,
        targets: Vec<String>,
        reverse: bool,
    ) -> PyResult<Option<Vec<&str>>> {
        self.graph
            .nearest_path(source, &targets, reverse)
            .map_err(|e| search_error(py, e))
    }

    fn convergence_pin(&self, py: Python<'_>, sources: Vec<String>) -> PyResult<Option<&str>> {
        self.graph.convergence_pin(&sources).map_err(|e| search_error(py, e))
    }

    fn lightest_path<'py>(
        &self,
        py: Python<'py>,
        source: &str,
        sink: &str,
        weight: &Bound<'py, PyAny>,
    ) -> PyResult<Option<(Object<'py>, Edges<'py>)>> {
        let weigh = |arc| {
            let value = weight.call1((edge(py, &self.graph, &self.pool, arc)?,))?;
            if value.is_none() {
                Ok(None)
            } else {
                to_number(&value).map(Some)
            }
        };
        let found = self
            .graph
            .lightest_path(source, sink, |arc| weigh(arc).map_err(Raised))
            .map_err(|e| e.0)?;
        found
            .map(|(total, arcs)| Ok((decimal(py, &total)?, self.edges_of(py, arcs)?)))
            .transpose()
    }

    fn find_paths<'py>(&self, py: Python<'py>, source: &str, sink: &str) -> PyResult<Vec<Edges<'py>>> {
        self.graph
            .find_paths(source, sink, signals(py))
            .map_err(|e| e.0)?
            .into_iter()
            .map(|path| self.edges_of(py, path))
            .collect()
    }

    #[pyo3(signature = (source, sink, *, through, corner, edge, slowest))]
    #[allow(clippy::too_many_arguments)]
    fn extreme_path<'py>(
        &self,
        py: Python<'py>,
        source: &str,
        sink: &str,
        through: Option<&str>,
        corner: Member<Corner>,
        edge: Member<EdgeSelect>,
        slowest: bool,
    ) -> PyResult<Option<(Object<'py>, Edges<'py>)>> {
        self.graph
            .extreme_path(source, sink, through, corner.0, edge.0, extreme(slowest))
            .map_err(|e| search_error(py, e))?
            .map(|path| Ok((decimal(py, &path.delay)?, self.edges_of(py, path.arcs)?)))
            .transpose()
    }

    #[pyo3(signature = (seeds, *, corner, edge, slowest))]
    fn arrivals(
        &self,
        py: Python<'_>,
        seeds: Vec<(String, Bound<'_, PyAny>)>,
        corner: Member<Corner>,
        edge: Member<EdgeSelect>,
        slowest: bool,
    ) -> PyResult<PyArrivals> {
        PyArrivals::new(py, self, seeds, corner, edge, slowest)
    }

    #[pyo3(signature = (*, sources, sinks, corner, edge))]
    fn endpoint_pairs<'py>(
        &self,
        py: Python<'py>,
        sources: Option<Vec<String>>,
        sinks: Option<Vec<String>>,
        corner: Member<Corner>,
        edge: Member<EdgeSelect>,
    ) -> PyResult<Vec<EndpointRow<'_, 'py>>> {
        self.graph
            .endpoint_pairs(sources.as_deref(), sinks.as_deref(), corner.0, edge.0, || {
                py.check_signals().map_err(Raised)
            })
            .map_err(|e| e.0)?
            .into_iter()
            .map(|pair| {
                Ok((
                    self.graph.name(pair.source),
                    self.graph.name(pair.sink),
                    opt_decimal(py, pair.critical_delay.as_ref())?,
                    pair.path_count,
                ))
            })
            .collect()
    }

    #[pyo3(signature = (source, clock, register, *, late, early))]
    fn register_input_timing<'py>(
        &self,
        py: Python<'py>,
        source: &str,
        clock: &str,
        register: RegisterInputArg,
        late: Member<Corner>,
        early: Member<Corner>,
    ) -> PyResult<Option<(Option<Object<'py>>, Option<Object<'py>>)>> {
        self.graph
            .register_input_timing(source, clock, &register.into(), late.0, early.0)
            .map_err(|e| search_error(py, e))?
            .map(|timing| {
                Ok((
                    opt_decimal(py, timing.setup.as_ref())?,
                    opt_decimal(py, timing.hold.as_ref())?,
                ))
            })
            .transpose()
    }
}

/// The extreme arrival at each pin a set of seeds reaches, with the paths behind them.
#[pyclass(frozen, name = "Arrivals", module = "sdf_toolkit._native")]
pub struct PyArrivals {
    arrivals: PinArrivals,
    pool: EdgePool,
    seeds: Vec<(String, Number)>,
    corner: Corner,
    edge: EdgeSelect,
    slowest: bool,
}

#[pymethods]
impl PyArrivals {
    #[new]
    #[pyo3(signature = (graph, seeds, *, corner, edge, slowest))]
    fn new(
        py: Python<'_>,
        graph: &PyTimingGraph,
        seeds: Vec<(String, Bound<'_, PyAny>)>,
        corner: Member<Corner>,
        edge: Member<EdgeSelect>,
        slowest: bool,
    ) -> PyResult<Self> {
        let seeds = seeds
            .into_iter()
            .map(|(pin, time)| Ok((pin, to_number(&time)?)))
            .collect::<PyResult<Vec<_>>>()?;
        let arrivals = graph
            .graph
            .arrivals(&seeds, corner.0, edge.0, extreme(slowest))
            .map_err(|e| search_error(py, e))?;
        Ok(Self {
            arrivals,
            pool: Arc::clone(&graph.pool),
            seeds,
            corner: corner.0,
            edge: edge.0,
            slowest,
        })
    }

    fn __getnewargs_ex__<'py>(&self, py: Python<'py>) -> PyResult<(Bound<'py, PyTuple>, Bound<'py, PyDict>)> {
        let graph = PyTimingGraph {
            graph: Arc::clone(self.arrivals.graph()),
            pool: Arc::clone(&self.pool),
        };
        let seeds = self
            .seeds
            .iter()
            .map(|(pin, time)| Ok((pin, decimal(py, time)?)))
            .collect::<PyResult<Vec<_>>>()?;
        let kwargs = PyDict::new(py);
        kwargs.set_item("corner", member(py, self.corner)?)?;
        kwargs.set_item("edge", member(py, self.edge)?)?;
        kwargs.set_item("slowest", self.slowest)?;
        Ok(((graph, seeds).into_pyobject(py)?, kwargs))
    }

    fn times<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let times = PyDict::new(py);
        for (pin, time, _) in self.arrivals.extremes() {
            times.set_item(pin, decimal(py, time)?)?;
        }
        Ok(times)
    }

    fn transitions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let transitions = PyDict::new(py);
        for (pin, _, transition) in self.arrivals.extremes() {
            transitions.set_item(pin, member(py, transition)?)?;
        }
        Ok(transitions)
    }

    fn order<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.arrivals.order())
    }

    /// The arcs from a seed to *pin*; raises KeyError for a pin with no arrival.
    fn path<'py>(&self, py: Python<'py>, pin: &Bound<'py, PyString>) -> PyResult<Edges<'py>> {
        let arcs = self
            .arrivals
            .path(pin.to_str()?)
            .ok_or_else(|| PyKeyError::new_err(pin.clone().unbind()))?;
        edges(py, self.arrivals.graph(), &self.pool, arcs)
    }
}
