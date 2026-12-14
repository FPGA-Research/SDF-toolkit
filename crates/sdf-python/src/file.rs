use crate::checks::{
    PyBidirectSkew, PyHold, PyNoChange, PyPeriod, PyRecovery, PyRecrem, PyRemoval, PySetup, PySetupHold, PySkew,
    PyWidth,
};
use crate::delays::{PyDevice, PyInterconnect, PyIopath, PyNetDelay, PyPathPulse, PyPathPulsePercent, PyPort};
use crate::model::{EntryClass, new_object};
use crate::sdffile::{PyHeader, PyLabel, PySDFFile};
use crate::timingenv::{
    PyArrival, PyDeparture, PyDiffConstraint, PyPathConstraint, PyPeriodConstraint, PySkewConstraint, PySlack,
    PySumConstraint, PyWaveform,
};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use sdf::{Cells, CondPairKind, EdgeEnvKind, Entry, LimitCheckKind, OnePortKind, PathSetKind, PulseKind, SdfFile};

fn entry_object(py: Python<'_>, entry: Entry) -> PyResult<Bound<'_, PyAny>> {
    match entry {
        Entry::Iopath(e) => new_object(py, PyIopath(e)),
        Entry::Port(e) => new_object(py, PyPort(e)),
        Entry::Interconnect(e) => new_object(py, PyInterconnect(e)),
        Entry::Device(e) => new_object(py, PyDevice(e)),
        Entry::NetDelay(e) => new_object(py, PyNetDelay(e)),
        Entry::PathPulse(e) => match e.kind {
            PulseKind::Time => new_object(py, PyPathPulse(e)),
            PulseKind::Percent => new_object(py, PyPathPulsePercent(e)),
        },
        Entry::LimitCheck(e) => match e.kind {
            LimitCheckKind::Setup => new_object(py, PySetup(e)),
            LimitCheckKind::Hold => new_object(py, PyHold(e)),
            LimitCheckKind::Recovery => new_object(py, PyRecovery(e)),
            LimitCheckKind::Removal => new_object(py, PyRemoval(e)),
        },
        Entry::CondPairCheck(e) => match e.kind {
            CondPairKind::SetupHold => new_object(py, PySetupHold(e)),
            CondPairKind::Recrem => new_object(py, PyRecrem(e)),
        },
        Entry::Skew(e) => new_object(py, PySkew(e)),
        Entry::BidirectSkew(e) => new_object(py, PyBidirectSkew(e)),
        Entry::NoChange(e) => new_object(py, PyNoChange(e)),
        Entry::OnePortCheck(e) => match e.kind {
            OnePortKind::Width => new_object(py, PyWidth(e)),
            OnePortKind::Period => new_object(py, PyPeriod(e)),
        },
        Entry::PathConstraint(e) => new_object(py, PyPathConstraint(e)),
        Entry::PathSetConstraint(e) => match e.kind {
            PathSetKind::Sum => new_object(py, PySumConstraint(e)),
            PathSetKind::Diff => new_object(py, PyDiffConstraint(e)),
        },
        Entry::PeriodConstraint(e) => new_object(py, PyPeriodConstraint(e)),
        Entry::SkewConstraint(e) => new_object(py, PySkewConstraint(e)),
        Entry::EdgeEnv(e) => match e.kind {
            EdgeEnvKind::Arrival => new_object(py, PyArrival(e)),
            EdgeEnvKind::Departure => new_object(py, PyDeparture(e)),
        },
        Entry::Slack(e) => new_object(py, PySlack(e)),
        Entry::Waveform(e) => new_object(py, PyWaveform(e)),
        Entry::Label(e) => new_object(py, PyLabel(e)),
    }
}

pub fn file_object(py: Python<'_>, file: SdfFile) -> PyResult<PySDFFile> {
    let cells = PyDict::new(py);
    for (cell_type, instances) in file.cells {
        let by_instance = PyDict::new(py);
        for (instance, entries) in instances {
            let entries = entries
                .into_iter()
                .map(|e| entry_object(py, e))
                .collect::<PyResult<Vec<_>>>()?;
            by_instance.set_item(instance, PyList::new(py, entries)?)?;
        }
        cells.set_item(cell_type, by_instance)?;
    }
    Ok(PySDFFile {
        header: Py::new(py, PyHeader(file.header))?,
        cells: cells.unbind(),
    })
}

fn entry_of(entry: &Bound<'_, PyAny>) -> PyResult<Entry> {
    macro_rules! cast_chain {
        ($($class:ty),*) => {
            $(if let Ok(entry) = entry.cast_exact::<$class>() {
                return Ok(entry.get().entry());
            })*
        };
    }
    cast_chain!(
        PyIopath,
        PyInterconnect,
        PyPort,
        PyDevice,
        PyNetDelay,
        PyPathPulse,
        PyPathPulsePercent,
        PySetup,
        PyHold,
        PySetupHold,
        PyRecovery,
        PyRemoval,
        PyRecrem,
        PyWidth,
        PyPeriod,
        PySkew,
        PyBidirectSkew,
        PyNoChange,
        PyPathConstraint,
        PySumConstraint,
        PyDiffConstraint,
        PyPeriodConstraint,
        PySkewConstraint,
        PyArrival,
        PyDeparture,
        PySlack,
        PyWaveform,
        PyLabel
    );
    Err(PyTypeError::new_err(format!(
        "The SDF writer has no form for an entry of type {}",
        entry.get_type().name()?
    )))
}

pub fn sdf_file(py: Python<'_>, file: &PySDFFile) -> PyResult<SdfFile> {
    let mut cells = Cells::new();
    for (cell_type, instances) in file.cells.bind(py).iter() {
        let by_instance = cells.entry(cell_type.extract::<String>()?).or_default();
        for (instance, entries) in instances.cast::<PyDict>()?.iter() {
            let entries = entries
                .try_iter()?
                .map(|e| entry_of(&e?))
                .collect::<PyResult<Vec<_>>>()?;
            by_instance.insert(instance.extract::<String>()?, entries);
        }
    }
    Ok(SdfFile {
        header: file.header.get().0.clone(),
        cells,
    })
}
