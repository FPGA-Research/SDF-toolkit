from collections.abc import Callable, Mapping, Sequence
from collections.abc import Set as AbstractSet
from decimal import Decimal
from typing import Any, ClassVar, Final, final

from sdf_toolkit.core.enums import (
    Corner,
    DelayMode,
    Divider,
    EdgeSelect,
    EdgeType,
    EntryType,
    HeaderField,
    TimeUnit,
    Transition,
)
from sdf_toolkit.core.pathgraph import RegisterInput, TimingEdge
from sdf_toolkit.core.values import Number

__all__ = [
    "Arrivals",
    "ArcKey",
    "Arrival",
    "BidirectSkew",
    "Cond",
    "CondElse",
    "ConstraintPath",
    "DelayValues",
    "Departure",
    "Device",
    "DiffConstraint",
    "Hold",
    "Interconnect",
    "Iopath",
    "Label",
    "NetDelay",
    "NoChange",
    "PathConstraint",
    "PathPulse",
    "PathPulsePercent",
    "Period",
    "PeriodConstraint",
    "Port",
    "PortSpec",
    "PulseLimits",
    "Recovery",
    "Recrem",
    "Removal",
    "Retain",
    "SDFFile",
    "SDFHeader",
    "Setup",
    "SetupHold",
    "Skew",
    "SkewConstraint",
    "Slack",
    "SumConstraint",
    "Timescale",
    "TimingGraph",
    "TimingPortSpec",
    "Values",
    "Waveform",
    "WaveformEdge",
    "Width",
    "emit_sdf",
    "field_values",
    "parse_sdf",
]

type _Model = (
    Cond
    | CondElse
    | PortSpec
    | TimingPortSpec
    | Retain
    | ArcKey
    | Iopath
    | Port
    | Interconnect
    | Device
    | NetDelay
    | PathPulse
    | PathPulsePercent
    | Setup
    | Hold
    | Recovery
    | Removal
    | SetupHold
    | Recrem
    | Skew
    | BidirectSkew
    | NoChange
    | Width
    | Period
    | PathConstraint
    | ConstraintPath
    | SumConstraint
    | DiffConstraint
    | PeriodConstraint
    | SkewConstraint
    | Arrival
    | Departure
    | Slack
    | WaveformEdge
    | Waveform
    | Label
    | SDFHeader
)

def emit_sdf(timings: SDFFile, *, uppercase_celltype: bool) -> str: ...
def parse_sdf(text: str, *, standard: str | None, loose_cond: bool) -> SDFFile: ...
def field_values(model: _Model) -> dict[str, object]: ...

type _Entry = (
    Iopath
    | Port
    | Interconnect
    | Device
    | NetDelay
    | PathPulse
    | PathPulsePercent
    | Setup
    | Hold
    | Recovery
    | Removal
    | SetupHold
    | Recrem
    | Skew
    | BidirectSkew
    | NoChange
    | Width
    | Period
    | PathConstraint
    | SumConstraint
    | DiffConstraint
    | PeriodConstraint
    | SkewConstraint
    | Arrival
    | Departure
    | Slack
    | Waveform
    | Label
)

@final
class Arrivals:
    def __new__(
        cls,
        graph: TimingGraph,
        seeds: Sequence[tuple[str, Decimal]],
        *,
        corner: Corner,
        edge: EdgeSelect,
        slowest: bool,
    ) -> Arrivals: ...
    def __getnewargs_ex__(
        self,
    ) -> tuple[tuple[object, ...], dict[str, object]]: ...
    def times(self) -> dict[str, Decimal]: ...
    def transitions(self) -> dict[str, Transition]: ...
    def order(self) -> tuple[str, ...]: ...
    def path(self, pin: str) -> list[TimingEdge]: ...

@final
class TimingGraph:
    def __new__(
        cls,
        *,
        pins: Sequence[str],
        arcs: Sequence[TimingEdge],
        divider: Divider,
        register_inputs: Sequence[RegisterInput],
        register_instances: AbstractSet[str],
        register_data: AbstractSet[str],
        register_clocks: AbstractSet[str],
    ) -> TimingGraph: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...
    @staticmethod
    def build(
        sdf: SDFFile, *, base: Sequence[TimingEdge], traverse_registers: bool
    ) -> TimingGraph: ...
    @property
    def divider(self) -> Divider: ...
    def pins(self) -> list[str]: ...
    def arcs(self) -> list[TimingEdge]: ...
    def edges(self) -> list[TimingEdge]: ...
    def successors(self, pin: str) -> list[TimingEdge]: ...
    def predecessors(self, pin: str) -> list[TimingEdge]: ...
    def startpoints(self) -> list[str]: ...
    def endpoints(self) -> list[str]: ...
    def primary_inputs(self) -> list[str]: ...
    def primary_outputs(self) -> list[str]: ...
    def register_inputs(self) -> list[RegisterInput]: ...
    def within(self, prefix: str) -> TimingGraph: ...
    def combinational(self) -> TimingGraph: ...
    def disabled(self, pairs: Sequence[tuple[str, str]]) -> TimingGraph: ...
    def loops(self) -> tuple[frozenset[str], ...]: ...
    def nearest_path(
        self, source: str, targets: Sequence[str], *, reverse: bool
    ) -> list[str] | None: ...
    def convergence_pin(self, sources: Sequence[str]) -> str | None: ...
    def lightest_path(
        self,
        source: str,
        sink: str,
        weight: Callable[[TimingEdge], Decimal | None],
    ) -> tuple[Decimal, list[TimingEdge]] | None: ...
    def find_paths(self, source: str, sink: str) -> list[list[TimingEdge]]: ...
    def extreme_path(
        self,
        source: str,
        sink: str,
        *,
        through: str | None,
        corner: Corner,
        edge: EdgeSelect,
        slowest: bool,
    ) -> tuple[Decimal, list[TimingEdge]] | None: ...
    def arrivals(
        self,
        seeds: Sequence[tuple[str, Decimal]],
        *,
        corner: Corner,
        edge: EdgeSelect,
        slowest: bool,
    ) -> Arrivals: ...
    def endpoint_pairs(
        self,
        *,
        sources: Sequence[str] | None,
        sinks: Sequence[str] | None,
        corner: Corner,
        edge: EdgeSelect,
    ) -> list[tuple[str, str, Decimal | None, int]]: ...
    def register_input_timing(
        self,
        source: str,
        clock: str,
        register: RegisterInput,
        *,
        late: Corner,
        early: Corner,
    ) -> tuple[Decimal | None, Decimal | None] | None: ...

@final
class SDFFile:
    __match_args__: Final = ("header", "cells")
    header: SDFHeader
    cells: dict[str, dict[str, list[_Entry]]]
    def __new__(
        cls,
        header: SDFHeader = ...,
        cells: dict[str, dict[str, list[_Entry]]] = ...,
    ) -> SDFFile: ...
    def replace(
        self,
        *,
        header: SDFHeader = ...,
        cells: dict[str, dict[str, list[_Entry]]] = ...,
    ) -> SDFFile: ...
    def to_dict(self) -> dict[str, Any]: ...
    @classmethod
    def from_dict(cls, data: Mapping[str, Any]) -> SDFFile: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Timescale:
    __match_args__: Final = ("value", "unit")
    def __new__(cls, value: Number, unit: TimeUnit) -> Timescale: ...
    @classmethod
    def parse(cls, text: str) -> Timescale: ...
    @property
    def value(self) -> int: ...
    @property
    def unit(self) -> TimeUnit: ...
    @property
    def femtoseconds(self) -> int: ...
    def replace(self, *, value: Number = ..., unit: TimeUnit = ...) -> Timescale: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...

@final
class Values:
    __match_args__: Final = ("min", "typ", "max")
    def __new__(
        cls,
        min: Number | None = None,  # noqa: A002
        typ: Number | None = None,
        max: Number | None = None,  # noqa: A002
    ) -> Values: ...
    @classmethod
    def uniform(cls, value: Number) -> Values: ...
    @property
    def min(self) -> Decimal | None: ...
    @property
    def typ(self) -> Decimal | None: ...
    @property
    def max(self) -> Decimal | None: ...
    def at(self, corner: Corner) -> Decimal | None: ...
    def is_empty(self) -> bool: ...
    def to_dict(self) -> dict[str, Decimal | None]: ...
    def map(self, fn: Callable[[Decimal], Number]) -> Values: ...
    def __add__(self, other: Values, /) -> Values: ...
    def __sub__(self, other: Values, /) -> Values: ...
    def __neg__(self) -> Values: ...
    def __mul__(self, scalar: Number, /) -> Values: ...
    def __rmul__(self, scalar: Number, /) -> Values: ...
    def approx_eq(self, other: Values, tolerance: Number = ...) -> bool: ...
    def replace(
        self,
        *,
        min: Number | None = ...,  # noqa: A002
        typ: Number | None = ...,
        max: Number | None = ...,  # noqa: A002
    ) -> Values: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...

@final
class PulseLimits:
    __match_args__: Final = ("reject", "error")
    def __new__(cls, reject: Values, error: Values | None = None) -> PulseLimits: ...
    @property
    def reject(self) -> Values: ...
    @property
    def error(self) -> Values | None: ...
    def map(self, fn: Callable[[Decimal], Number]) -> PulseLimits: ...
    def approx_eq(self, other: PulseLimits, tolerance: Number = ...) -> bool: ...
    def replace(
        self, *, reject: Values = ..., error: Values | None = ...
    ) -> PulseLimits: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...

@final
class DelayValues:
    __match_args__: Final = ("rvalues", "limits")
    def __new__(
        cls,
        rvalues: Sequence[Values],
        limits: Sequence[PulseLimits | None] | None = None,
    ) -> DelayValues: ...
    @classmethod
    def of(cls, *rvalues: Values) -> DelayValues: ...
    @classmethod
    def padded(
        cls,
        rvalues: Sequence[Values],
        limits: Sequence[PulseLimits | None] | None = None,
    ) -> DelayValues: ...
    @property
    def rvalues(self) -> tuple[Values, ...]: ...
    @property
    def limits(self) -> tuple[PulseLimits | None, ...] | None: ...
    def for_transition(self, transition: Transition) -> Values: ...
    def scalar(self, *, corner: Corner = ..., edge: EdgeSelect = ...) -> Decimal: ...
    def aligned(
        self, other: DelayValues
    ) -> tuple[tuple[Values, ...], tuple[Values, ...]]: ...
    def __add__(self, other: DelayValues, /) -> DelayValues: ...
    def __sub__(self, other: DelayValues, /) -> DelayValues: ...
    def map(self, fn: Callable[[Decimal], Number]) -> DelayValues: ...
    def __mul__(self, scalar: Number, /) -> DelayValues: ...
    def approx_eq(self, other: DelayValues, tolerance: Number = ...) -> bool: ...
    def to_list(self) -> list[dict[str, Decimal | None]]: ...
    def replace(
        self,
        *,
        rvalues: Sequence[Values] = ...,
        limits: Sequence[PulseLimits | None] | None = ...,
    ) -> DelayValues: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...

@final
class Cond:
    __match_args__: Final = ("equation", "name")
    def __new__(
        cls,
        equation: str,
        name: str | None = None,
    ) -> Cond: ...
    @property
    def equation(self) -> str: ...
    @property
    def name(self) -> str | None: ...
    def replace(
        self,
        *,
        equation: str = ...,
        name: str | None = ...,
    ) -> Cond: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class CondElse:
    __match_args__: Final = ()
    def __new__(
        cls,
    ) -> CondElse: ...
    def replace(self) -> CondElse: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class PortSpec:
    __match_args__: Final = ("port", "edge")
    def __new__(
        cls,
        port: str,
        edge: EdgeType | None = None,
    ) -> PortSpec: ...
    @property
    def port(self) -> str: ...
    @property
    def edge(self) -> EdgeType | None: ...
    def replace(
        self,
        *,
        port: str = ...,
        edge: EdgeType | None = ...,
    ) -> PortSpec: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class TimingPortSpec:
    __match_args__: Final = ("port", "edge", "cond")
    def __new__(
        cls,
        port: str,
        edge: EdgeType | None = None,
        cond: Cond | None = None,
    ) -> TimingPortSpec: ...
    @property
    def port(self) -> str: ...
    @property
    def edge(self) -> EdgeType | None: ...
    @property
    def cond(self) -> Cond | None: ...
    def replace(
        self,
        *,
        port: str = ...,
        edge: EdgeType | None = ...,
        cond: Cond | None = ...,
    ) -> TimingPortSpec: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Retain:
    __match_args__: Final = ("delay",)
    def __new__(
        cls,
        delay: DelayValues,
    ) -> Retain: ...
    @property
    def delay(self) -> DelayValues: ...
    def map(self, fn: Callable[[Decimal], Number]) -> Retain: ...
    def replace(
        self,
        *,
        delay: DelayValues = ...,
    ) -> Retain: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class ArcKey:
    __match_args__: Final = ("type", "pins", "cond", "mode", "scond", "ccond", "name")
    def __new__(
        cls,
        type: EntryType,  # noqa: A002
        pins: Sequence[PortSpec | TimingPortSpec],
        cond: Cond | CondElse | None,
        mode: DelayMode | None,
        scond: Cond | None = None,
        ccond: Cond | None = None,
        name: str | None = None,
    ) -> ArcKey: ...
    @property
    def type(self) -> EntryType: ...
    @property
    def pins(self) -> tuple[PortSpec | TimingPortSpec, ...]: ...
    @property
    def cond(self) -> Cond | CondElse | None: ...
    @property
    def mode(self) -> DelayMode | None: ...
    @property
    def scond(self) -> Cond | None: ...
    @property
    def ccond(self) -> Cond | None: ...
    @property
    def name(self) -> str | None: ...
    def replace(
        self,
        *,
        type: EntryType = ...,  # noqa: A002
        pins: Sequence[PortSpec | TimingPortSpec] = ...,
        cond: Cond | CondElse | None = ...,
        mode: DelayMode | None = ...,
        scond: Cond | None = ...,
        ccond: Cond | None = ...,
        name: str | None = ...,
    ) -> ArcKey: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Iopath:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        input: PortSpec,  # noqa: A002
        output: PortSpec,
        retain: Sequence[Retain] = (),
    ) -> Iopath: ...
    @property
    def mode(self) -> DelayMode: ...
    @property
    def delay(self) -> DelayValues: ...
    @property
    def cond(self) -> Cond | CondElse | None: ...
    @property
    def input(self) -> PortSpec: ...
    @property
    def output(self) -> PortSpec: ...
    @property
    def retain(self) -> tuple[Retain, ...]: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        input: PortSpec = ...,  # noqa: A002
        output: PortSpec = ...,
        retain: Sequence[Retain] = ...,
    ) -> Iopath: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Port:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        port: PortSpec,
    ) -> Port: ...
    @property
    def mode(self) -> DelayMode: ...
    @property
    def delay(self) -> DelayValues: ...
    @property
    def cond(self) -> Cond | CondElse | None: ...
    @property
    def port(self) -> PortSpec: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        port: PortSpec = ...,
    ) -> Port: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Interconnect:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        source: PortSpec,
        load: PortSpec,
    ) -> Interconnect: ...
    @property
    def mode(self) -> DelayMode: ...
    @property
    def delay(self) -> DelayValues: ...
    @property
    def cond(self) -> Cond | CondElse | None: ...
    @property
    def source(self) -> PortSpec: ...
    @property
    def load(self) -> PortSpec: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        source: PortSpec = ...,
        load: PortSpec = ...,
    ) -> Interconnect: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Device:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        output: PortSpec | None,
    ) -> Device: ...
    @property
    def mode(self) -> DelayMode: ...
    @property
    def delay(self) -> DelayValues: ...
    @property
    def cond(self) -> Cond | CondElse | None: ...
    @property
    def output(self) -> PortSpec | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        output: PortSpec | None = ...,
    ) -> Device: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class NetDelay:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        net: str,
    ) -> NetDelay: ...
    @property
    def mode(self) -> DelayMode: ...
    @property
    def delay(self) -> DelayValues: ...
    @property
    def cond(self) -> Cond | CondElse | None: ...
    @property
    def net(self) -> str: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        net: str = ...,
    ) -> NetDelay: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class PathPulse:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        path: tuple[str, str] | None,
        reject: Values,
        error: Values | None = None,
    ) -> PathPulse: ...
    @property
    def path(self) -> tuple[str, str] | None: ...
    @property
    def reject(self) -> Values: ...
    @property
    def error(self) -> Values | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        path: tuple[str, str] | None = ...,
        reject: Values = ...,
        error: Values | None = ...,
    ) -> PathPulse: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class PathPulsePercent:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        path: tuple[str, str] | None,
        reject: Values,
        error: Values | None = None,
    ) -> PathPulsePercent: ...
    @property
    def path(self) -> tuple[str, str] | None: ...
    @property
    def reject(self) -> Values: ...
    @property
    def error(self) -> Values | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        path: tuple[str, str] | None = ...,
        reject: Values = ...,
        error: Values | None = ...,
    ) -> PathPulsePercent: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Setup:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        limit: Values,
    ) -> Setup: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def reference(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Setup: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Hold:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        limit: Values,
    ) -> Hold: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def reference(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Hold: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Recovery:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        limit: Values,
    ) -> Recovery: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def reference(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Recovery: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Removal:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        limit: Values,
    ) -> Removal: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def reference(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Removal: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class SetupHold:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        scond: Cond | None = None,
        ccond: Cond | None = None,
        setup: Values,
        hold: Values,
    ) -> SetupHold: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def reference(self) -> TimingPortSpec: ...
    @property
    def scond(self) -> Cond | None: ...
    @property
    def ccond(self) -> Cond | None: ...
    @property
    def setup(self) -> Values: ...
    @property
    def hold(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        scond: Cond | None = ...,
        ccond: Cond | None = ...,
        setup: Values = ...,
        hold: Values = ...,
    ) -> SetupHold: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Recrem:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        scond: Cond | None = None,
        ccond: Cond | None = None,
        recovery: Values,
        removal: Values,
    ) -> Recrem: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def reference(self) -> TimingPortSpec: ...
    @property
    def scond(self) -> Cond | None: ...
    @property
    def ccond(self) -> Cond | None: ...
    @property
    def recovery(self) -> Values: ...
    @property
    def removal(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        scond: Cond | None = ...,
        ccond: Cond | None = ...,
        recovery: Values = ...,
        removal: Values = ...,
    ) -> Recrem: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Skew:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        stamp: TimingPortSpec,
        check: TimingPortSpec,
        limit: Values,
    ) -> Skew: ...
    @property
    def stamp(self) -> TimingPortSpec: ...
    @property
    def check(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        stamp: TimingPortSpec = ...,
        check: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Skew: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class BidirectSkew:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        first: TimingPortSpec,
        second: TimingPortSpec,
        first_limit: Values,
        second_limit: Values,
    ) -> BidirectSkew: ...
    @property
    def first(self) -> TimingPortSpec: ...
    @property
    def second(self) -> TimingPortSpec: ...
    @property
    def first_limit(self) -> Values: ...
    @property
    def second_limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        first: TimingPortSpec = ...,
        second: TimingPortSpec = ...,
        first_limit: Values = ...,
        second_limit: Values = ...,
    ) -> BidirectSkew: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class NoChange:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        control: TimingPortSpec,
        data: TimingPortSpec,
        setup: Values,
        hold: Values,
    ) -> NoChange: ...
    @property
    def control(self) -> TimingPortSpec: ...
    @property
    def data(self) -> TimingPortSpec: ...
    @property
    def setup(self) -> Values: ...
    @property
    def hold(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        control: TimingPortSpec = ...,
        data: TimingPortSpec = ...,
        setup: Values = ...,
        hold: Values = ...,
    ) -> NoChange: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Width:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: TimingPortSpec,
        limit: Values,
    ) -> Width: ...
    @property
    def port(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Width: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Period:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: TimingPortSpec,
        limit: Values,
    ) -> Period: ...
    @property
    def port(self) -> TimingPortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[TimingPortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Period: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class PathConstraint:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        ports: Sequence[str],
        rise: Values,
        fall: Values,
        name: str | None = None,
    ) -> PathConstraint: ...
    @property
    def ports(self) -> tuple[str, ...]: ...
    @property
    def rise(self) -> Values: ...
    @property
    def fall(self) -> Values: ...
    @property
    def name(self) -> str | None: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        ports: Sequence[str] = ...,
        rise: Values = ...,
        fall: Values = ...,
        name: str | None = ...,
    ) -> PathConstraint: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class ConstraintPath:
    __match_args__: Final = ()
    def __new__(
        cls,
        *,
        start: str,
        end: str,
    ) -> ConstraintPath: ...
    @property
    def start(self) -> str: ...
    @property
    def end(self) -> str: ...
    def replace(
        self,
        *,
        start: str = ...,
        end: str = ...,
    ) -> ConstraintPath: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class SumConstraint:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        paths: Sequence[ConstraintPath],
        rise: Values,
        fall: Values | None = None,
    ) -> SumConstraint: ...
    @property
    def paths(self) -> tuple[ConstraintPath, ...]: ...
    @property
    def rise(self) -> Values: ...
    @property
    def fall(self) -> Values | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        paths: Sequence[ConstraintPath] = ...,
        rise: Values = ...,
        fall: Values | None = ...,
    ) -> SumConstraint: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class DiffConstraint:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        paths: Sequence[ConstraintPath],
        rise: Values,
        fall: Values | None = None,
    ) -> DiffConstraint: ...
    @property
    def paths(self) -> tuple[ConstraintPath, ...]: ...
    @property
    def rise(self) -> Values: ...
    @property
    def fall(self) -> Values | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        paths: Sequence[ConstraintPath] = ...,
        rise: Values = ...,
        fall: Values | None = ...,
    ) -> DiffConstraint: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class PeriodConstraint:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: str,
        limit: Values,
        exception: Sequence[str] = (),
    ) -> PeriodConstraint: ...
    @property
    def port(self) -> str: ...
    @property
    def limit(self) -> Values: ...
    @property
    def exception(self) -> tuple[str, ...]: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: str = ...,
        limit: Values = ...,
        exception: Sequence[str] = ...,
    ) -> PeriodConstraint: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class SkewConstraint:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: PortSpec,
        limit: Values,
    ) -> SkewConstraint: ...
    @property
    def port(self) -> PortSpec: ...
    @property
    def limit(self) -> Values: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: PortSpec = ...,
        limit: Values = ...,
    ) -> SkewConstraint: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Arrival:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: str,
        earliest_rise: Values,
        latest_rise: Values,
        earliest_fall: Values,
        latest_fall: Values,
        reference: PortSpec | None = None,
    ) -> Arrival: ...
    @property
    def port(self) -> str: ...
    @property
    def earliest_rise(self) -> Values: ...
    @property
    def latest_rise(self) -> Values: ...
    @property
    def earliest_fall(self) -> Values: ...
    @property
    def latest_fall(self) -> Values: ...
    @property
    def reference(self) -> PortSpec | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: str = ...,
        earliest_rise: Values = ...,
        latest_rise: Values = ...,
        earliest_fall: Values = ...,
        latest_fall: Values = ...,
        reference: PortSpec | None = ...,
    ) -> Arrival: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Departure:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: str,
        earliest_rise: Values,
        latest_rise: Values,
        earliest_fall: Values,
        latest_fall: Values,
        reference: PortSpec | None = None,
    ) -> Departure: ...
    @property
    def port(self) -> str: ...
    @property
    def earliest_rise(self) -> Values: ...
    @property
    def latest_rise(self) -> Values: ...
    @property
    def earliest_fall(self) -> Values: ...
    @property
    def latest_fall(self) -> Values: ...
    @property
    def reference(self) -> PortSpec | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: str = ...,
        earliest_rise: Values = ...,
        latest_rise: Values = ...,
        earliest_fall: Values = ...,
        latest_fall: Values = ...,
        reference: PortSpec | None = ...,
    ) -> Departure: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Slack:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: str,
        rise_setup: Values,
        fall_setup: Values,
        rise_hold: Values,
        fall_hold: Values,
        period: Number | None = None,
    ) -> Slack: ...
    @property
    def port(self) -> str: ...
    @property
    def rise_setup(self) -> Values: ...
    @property
    def fall_setup(self) -> Values: ...
    @property
    def rise_hold(self) -> Values: ...
    @property
    def fall_hold(self) -> Values: ...
    @property
    def period(self) -> Decimal | None: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: str = ...,
        rise_setup: Values = ...,
        fall_setup: Values = ...,
        rise_hold: Values = ...,
        fall_hold: Values = ...,
        period: Number | None = ...,
    ) -> Slack: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class WaveformEdge:
    __match_args__: Final = ("edge", "offsets")
    def __new__(
        cls,
        edge: EdgeType,
        offsets: Sequence[Number],
    ) -> WaveformEdge: ...
    @property
    def edge(self) -> EdgeType: ...
    @property
    def offsets(self) -> tuple[Decimal, ...]: ...
    def replace(
        self,
        *,
        edge: EdgeType = ...,
        offsets: Sequence[Number] = ...,
    ) -> WaveformEdge: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Waveform:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        port: str,
        period: Number,
        edges: Sequence[WaveformEdge],
    ) -> Waveform: ...
    @property
    def port(self) -> str: ...
    @property
    def period(self) -> Decimal: ...
    @property
    def edges(self) -> tuple[WaveformEdge, ...]: ...
    @property
    def pins(self) -> tuple[PortSpec, ...]: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        port: str = ...,
        period: Number = ...,
        edges: Sequence[WaveformEdge] = ...,
    ) -> Waveform: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class Label:
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    def __new__(
        cls,
        *,
        name: str,
        mode: DelayMode,
        delay: DelayValues,
    ) -> Label: ...
    @property
    def name(self) -> str: ...
    @property
    def mode(self) -> DelayMode: ...
    @property
    def delay(self) -> DelayValues: ...
    @property
    def key(self) -> ArcKey: ...
    def replace(
        self,
        *,
        name: str = ...,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
    ) -> Label: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...

@final
class SDFHeader:
    __match_args__: Final = (
        "sdfversion",
        "design",
        "vendor",
        "program",
        "version",
        "divider",
        "date",
        "voltage",
        "process",
        "temperature",
        "timescale",
    )
    def __new__(
        cls,
        sdfversion: str | None = None,
        design: str | None = None,
        vendor: str | None = None,
        program: str | None = None,
        version: str | None = None,
        divider: Divider | None = None,
        date: str | None = None,
        voltage: str | None = None,
        process: str | None = None,
        temperature: str | None = None,
        timescale: Timescale | None = None,
    ) -> SDFHeader: ...
    @property
    def sdfversion(self) -> str | None: ...
    @property
    def design(self) -> str | None: ...
    @property
    def vendor(self) -> str | None: ...
    @property
    def program(self) -> str | None: ...
    @property
    def version(self) -> str | None: ...
    @property
    def divider(self) -> Divider | None: ...
    @property
    def date(self) -> str | None: ...
    @property
    def voltage(self) -> str | None: ...
    @property
    def process(self) -> str | None: ...
    @property
    def temperature(self) -> str | None: ...
    @property
    def timescale(self) -> Timescale | None: ...
    @property
    def effective_timescale(self) -> Timescale: ...
    @property
    def effective_divider(self) -> Divider: ...
    def merged(self, later: SDFHeader) -> SDFHeader: ...
    def to_dict(self) -> dict[HeaderField, str]: ...
    @classmethod
    def from_dict(
        cls, data: Mapping[HeaderField, str] | Mapping[str, str]
    ) -> SDFHeader: ...
    def replace(
        self,
        *,
        sdfversion: str | None = ...,
        design: str | None = ...,
        vendor: str | None = ...,
        program: str | None = ...,
        version: str | None = ...,
        divider: Divider | None = ...,
        date: str | None = ...,
        voltage: str | None = ...,
        process: str | None = ...,
        temperature: str | None = ...,
        timescale: Timescale | None = ...,
    ) -> SDFHeader: ...
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[()], dict[str, object]]: ...
