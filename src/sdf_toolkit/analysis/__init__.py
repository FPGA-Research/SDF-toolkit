"""Analysis modules for SDF timing data."""

from sdf_toolkit.analysis.diff import (
    DiffEntry,
    DiffResult,
    EntryLocation,
    RvalueCountField,
    TimescaleMismatchError,
    UnsupportedDiffError,
    ValueField,
    ValueSlot,
    diff,
)
from sdf_toolkit.analysis.export import to_dot
from sdf_toolkit.analysis.paths import (
    EndpointResult,
    PinArrivals,
    RankedPath,
    VerificationResult,
    batch_endpoint_analysis,
    compute_slack,
    critical_path,
    decompose_delay,
    earliest_arrivals,
    fastest_path,
    latest_arrivals,
    rank_paths,
    verify_path,
)
from sdf_toolkit.analysis.query import query
from sdf_toolkit.analysis.report import generate_report
from sdf_toolkit.analysis.stats import SDFStats, compute_stats, count_entry_types
from sdf_toolkit.analysis.validate import IssueSeverity, LintIssue, validate
from sdf_toolkit.core.pathgraph import (
    ARC_ATTR,
    ConditionalPinDelayError,
    IncrementWithoutBaseError,
    NetDelayError,
    NetlistMismatchError,
    RegisterInput,
    RegisterInputTiming,
    TimingEdge,
    TimingGraph,
    TimingGraphError,
    TimingLoopError,
    UnplacedDeviceDelayError,
    WildcardInstanceError,
)

__all__ = [
    # diff
    "DiffEntry",
    "DiffResult",
    "EntryLocation",
    "TimescaleMismatchError",
    "UnsupportedDiffError",
    "RvalueCountField",
    "ValueField",
    "ValueSlot",
    "diff",
    # export
    "to_dot",
    # paths
    "EndpointResult",
    "PinArrivals",
    "RankedPath",
    "VerificationResult",
    "batch_endpoint_analysis",
    "compute_slack",
    "critical_path",
    "decompose_delay",
    "earliest_arrivals",
    "fastest_path",
    "latest_arrivals",
    "rank_paths",
    "verify_path",
    # pathgraph
    "ARC_ATTR",
    "ConditionalPinDelayError",
    "IncrementWithoutBaseError",
    "NetDelayError",
    "NetlistMismatchError",
    "RegisterInput",
    "RegisterInputTiming",
    "TimingEdge",
    "TimingGraph",
    "TimingGraphError",
    "TimingLoopError",
    "UnplacedDeviceDelayError",
    "WildcardInstanceError",
    # query
    "query",
    # report
    "generate_report",
    # stats
    "SDFStats",
    "compute_stats",
    "count_entry_types",
    # validate
    "IssueSeverity",
    "LintIssue",
    "validate",
]
