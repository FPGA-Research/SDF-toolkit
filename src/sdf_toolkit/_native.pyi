from collections.abc import Callable, Mapping, Sequence
from collections.abc import Set as AbstractSet
from decimal import Decimal
from typing import Any, ClassVar, Final, Self, final, type_check_only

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
    "format_number",
    "parse_sdf",
]

type _Model = (
    _Entry
    | Cond
    | CondElse
    | PortSpec
    | TimingPortSpec
    | Retain
    | ArcKey
    | ConstraintPath
    | WaveformEdge
    | SDFHeader
)

def emit_sdf(timings: SDFFile, *, uppercase_celltype: bool) -> str: ...
def parse_sdf(text: str, *, standard: str | None, loose_cond: bool) -> SDFFile: ...
def format_number(value: Decimal) -> str: ...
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

@type_check_only
class _Frozen:
    def __eq__(self, other: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __getnewargs_ex__(self) -> tuple[tuple[object, ...], dict[str, object]]: ...

@type_check_only
class _EntryBase(_Frozen):
    __match_args__: Final = ()
    type: ClassVar[EntryType]
    key: Final[ArcKey]

@type_check_only
class _PortEntry(_EntryBase):
    pins: Final[tuple[PortSpec, ...]]

@type_check_only
class _TimingEntry(_EntryBase):
    pins: Final[tuple[TimingPortSpec, ...]]

@type_check_only
class _DelayEntry(_PortEntry):
    mode: Final[DelayMode]
    delay: Final[DelayValues]
    cond: Final[Cond | CondElse | None]

@type_check_only
class _PathPulse(_PortEntry):
    def __new__(
        cls,
        *,
        path: tuple[str, str] | None,
        reject: Values,
        error: Values | None = None,
    ) -> Self: ...
    path: Final[tuple[str, str] | None]
    reject: Final[Values]
    error: Final[Values | None]
    def replace(
        self,
        *,
        path: tuple[str, str] | None = ...,
        reject: Values = ...,
        error: Values | None = ...,
    ) -> Self: ...

@type_check_only
class _LimitCheck(_TimingEntry):
    def __new__(
        cls,
        *,
        data: TimingPortSpec,
        reference: TimingPortSpec,
        limit: Values,
    ) -> Self: ...
    data: Final[TimingPortSpec]
    reference: Final[TimingPortSpec]
    limit: Final[Values]
    def replace(
        self,
        *,
        data: TimingPortSpec = ...,
        reference: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Self: ...

@type_check_only
class _CondPairCheck(_TimingEntry):
    data: Final[TimingPortSpec]
    reference: Final[TimingPortSpec]
    scond: Final[Cond | None]
    ccond: Final[Cond | None]

@type_check_only
class _OnePortCheck(_TimingEntry):
    def __new__(cls, *, port: TimingPortSpec, limit: Values) -> Self: ...
    port: Final[TimingPortSpec]
    limit: Final[Values]
    def replace(self, *, port: TimingPortSpec = ..., limit: Values = ...) -> Self: ...

@type_check_only
class _PathSetConstraint(_PortEntry):
    def __new__(
        cls,
        *,
        paths: Sequence[ConstraintPath],
        rise: Values,
        fall: Values | None = None,
    ) -> Self: ...
    paths: Final[tuple[ConstraintPath, ...]]
    rise: Final[Values]
    fall: Final[Values | None]
    def replace(
        self,
        *,
        paths: Sequence[ConstraintPath] = ...,
        rise: Values = ...,
        fall: Values | None = ...,
    ) -> Self: ...

@type_check_only
class _EdgeEnv(_PortEntry):
    def __new__(
        cls,
        *,
        port: str,
        earliest_rise: Values,
        latest_rise: Values,
        earliest_fall: Values,
        latest_fall: Values,
        reference: PortSpec | None = None,
    ) -> Self: ...
    port: Final[str]
    earliest_rise: Final[Values]
    latest_rise: Final[Values]
    earliest_fall: Final[Values]
    latest_fall: Final[Values]
    reference: Final[PortSpec | None]
    def replace(
        self,
        *,
        port: str = ...,
        earliest_rise: Values = ...,
        latest_rise: Values = ...,
        earliest_fall: Values = ...,
        latest_fall: Values = ...,
        reference: PortSpec | None = ...,
    ) -> Self: ...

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
    divider: Final[Divider]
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
class Timescale(_Frozen):
    __match_args__: Final = ("value", "unit")
    value: Final[int]
    unit: Final[TimeUnit]
    femtoseconds: Final[int]
    def __new__(cls, value: Number, unit: TimeUnit) -> Timescale: ...
    @classmethod
    def parse(cls, text: str) -> Timescale: ...
    def replace(self, *, value: Number = ..., unit: TimeUnit = ...) -> Timescale: ...

@final
class Values(_Frozen):
    __match_args__: Final = ("min", "typ", "max")
    def __new__(
        cls,
        min: Number | None = None,  # noqa: A002
        typ: Number | None = None,
        max: Number | None = None,  # noqa: A002
    ) -> Values: ...
    @classmethod
    def uniform(cls, value: Number) -> Values: ...
    min: Final[Decimal | None]
    typ: Final[Decimal | None]
    max: Final[Decimal | None]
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

@final
class PulseLimits(_Frozen):
    __match_args__: Final = ("reject", "error")
    def __new__(cls, reject: Values, error: Values | None = None) -> PulseLimits: ...
    reject: Final[Values]
    error: Final[Values | None]
    def map(self, fn: Callable[[Decimal], Number]) -> PulseLimits: ...
    def approx_eq(self, other: PulseLimits, tolerance: Number = ...) -> bool: ...
    def replace(
        self, *, reject: Values = ..., error: Values | None = ...
    ) -> PulseLimits: ...

@final
class DelayValues(_Frozen):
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
    rvalues: Final[tuple[Values, ...]]
    limits: Final[tuple[PulseLimits | None, ...] | None]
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

@final
class Cond(_Frozen):
    __match_args__: Final = ("equation", "name")
    def __new__(
        cls,
        equation: str,
        name: str | None = None,
    ) -> Cond: ...
    equation: Final[str]
    name: Final[str | None]
    def replace(
        self,
        *,
        equation: str = ...,
        name: str | None = ...,
    ) -> Cond: ...

@final
class CondElse(_Frozen):
    __match_args__: Final = ()
    def __new__(
        cls,
    ) -> CondElse: ...
    def replace(self) -> CondElse: ...

@final
class PortSpec(_Frozen):
    __match_args__: Final = ("port", "edge")
    def __new__(
        cls,
        port: str,
        edge: EdgeType | None = None,
    ) -> PortSpec: ...
    port: Final[str]
    edge: Final[EdgeType | None]
    def replace(
        self,
        *,
        port: str = ...,
        edge: EdgeType | None = ...,
    ) -> PortSpec: ...

@final
class TimingPortSpec(_Frozen):
    __match_args__: Final = ("port", "edge", "cond")
    def __new__(
        cls,
        port: str,
        edge: EdgeType | None = None,
        cond: Cond | None = None,
    ) -> TimingPortSpec: ...
    port: Final[str]
    edge: Final[EdgeType | None]
    cond: Final[Cond | None]
    def replace(
        self,
        *,
        port: str = ...,
        edge: EdgeType | None = ...,
        cond: Cond | None = ...,
    ) -> TimingPortSpec: ...

@final
class Retain(_Frozen):
    __match_args__: Final = ("delay",)
    def __new__(
        cls,
        delay: DelayValues,
    ) -> Retain: ...
    delay: Final[DelayValues]
    def map(self, fn: Callable[[Decimal], Number]) -> Retain: ...
    def replace(
        self,
        *,
        delay: DelayValues = ...,
    ) -> Retain: ...

@final
class ArcKey(_Frozen):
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
    type: Final[EntryType]
    pins: Final[tuple[PortSpec | TimingPortSpec, ...]]
    cond: Final[Cond | CondElse | None]
    mode: Final[DelayMode | None]
    scond: Final[Cond | None]
    ccond: Final[Cond | None]
    name: Final[str | None]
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

@final
class Iopath(_DelayEntry):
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
    input: Final[PortSpec]
    output: Final[PortSpec]
    retain: Final[tuple[Retain, ...]]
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

@final
class Port(_DelayEntry):
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        port: PortSpec,
    ) -> Port: ...
    port: Final[PortSpec]
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        port: PortSpec = ...,
    ) -> Port: ...

@final
class Interconnect(_DelayEntry):
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        source: PortSpec,
        load: PortSpec,
    ) -> Interconnect: ...
    source: Final[PortSpec]
    load: Final[PortSpec]
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        source: PortSpec = ...,
        load: PortSpec = ...,
    ) -> Interconnect: ...

@final
class Device(_DelayEntry):
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        output: PortSpec | None,
    ) -> Device: ...
    output: Final[PortSpec | None]
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        output: PortSpec | None = ...,
    ) -> Device: ...

@final
class NetDelay(_DelayEntry):
    def __new__(
        cls,
        *,
        mode: DelayMode,
        delay: DelayValues,
        cond: Cond | CondElse | None = None,
        net: str,
    ) -> NetDelay: ...
    net: Final[str]
    def replace(
        self,
        *,
        mode: DelayMode = ...,
        delay: DelayValues = ...,
        cond: Cond | CondElse | None = ...,
        net: str = ...,
    ) -> NetDelay: ...

@final
class PathPulse(_PathPulse): ...

@final
class PathPulsePercent(_PathPulse): ...

@final
class Setup(_LimitCheck): ...

@final
class Hold(_LimitCheck): ...

@final
class Recovery(_LimitCheck): ...

@final
class Removal(_LimitCheck): ...

@final
class SetupHold(_CondPairCheck):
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
    setup: Final[Values]
    hold: Final[Values]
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

@final
class Recrem(_CondPairCheck):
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
    recovery: Final[Values]
    removal: Final[Values]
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

@final
class Skew(_TimingEntry):
    def __new__(
        cls,
        *,
        stamp: TimingPortSpec,
        check: TimingPortSpec,
        limit: Values,
    ) -> Skew: ...
    stamp: Final[TimingPortSpec]
    check: Final[TimingPortSpec]
    limit: Final[Values]
    def replace(
        self,
        *,
        stamp: TimingPortSpec = ...,
        check: TimingPortSpec = ...,
        limit: Values = ...,
    ) -> Skew: ...

@final
class BidirectSkew(_TimingEntry):
    def __new__(
        cls,
        *,
        first: TimingPortSpec,
        second: TimingPortSpec,
        first_limit: Values,
        second_limit: Values,
    ) -> BidirectSkew: ...
    first: Final[TimingPortSpec]
    second: Final[TimingPortSpec]
    first_limit: Final[Values]
    second_limit: Final[Values]
    def replace(
        self,
        *,
        first: TimingPortSpec = ...,
        second: TimingPortSpec = ...,
        first_limit: Values = ...,
        second_limit: Values = ...,
    ) -> BidirectSkew: ...

@final
class NoChange(_TimingEntry):
    def __new__(
        cls,
        *,
        control: TimingPortSpec,
        data: TimingPortSpec,
        setup: Values,
        hold: Values,
    ) -> NoChange: ...
    control: Final[TimingPortSpec]
    data: Final[TimingPortSpec]
    setup: Final[Values]
    hold: Final[Values]
    def replace(
        self,
        *,
        control: TimingPortSpec = ...,
        data: TimingPortSpec = ...,
        setup: Values = ...,
        hold: Values = ...,
    ) -> NoChange: ...

@final
class Width(_OnePortCheck): ...

@final
class Period(_OnePortCheck): ...

@final
class PathConstraint(_EntryBase):
    def __new__(
        cls,
        *,
        ports: Sequence[str],
        rise: Values,
        fall: Values,
        name: str | None = None,
    ) -> PathConstraint: ...
    ports: Final[tuple[str, ...]]
    rise: Final[Values]
    fall: Final[Values]
    name: Final[str | None]
    def replace(
        self,
        *,
        ports: Sequence[str] = ...,
        rise: Values = ...,
        fall: Values = ...,
        name: str | None = ...,
    ) -> PathConstraint: ...

@final
class ConstraintPath(_Frozen):
    __match_args__: Final = ()
    def __new__(cls, *, start: str, end: str) -> ConstraintPath: ...
    start: Final[str]
    end: Final[str]
    def replace(self, *, start: str = ..., end: str = ...) -> ConstraintPath: ...

@final
class SumConstraint(_PathSetConstraint): ...

@final
class DiffConstraint(_PathSetConstraint): ...

@final
class PeriodConstraint(_PortEntry):
    def __new__(
        cls,
        *,
        port: str,
        limit: Values,
        exception: Sequence[str] = (),
    ) -> PeriodConstraint: ...
    port: Final[str]
    limit: Final[Values]
    exception: Final[tuple[str, ...]]
    def replace(
        self,
        *,
        port: str = ...,
        limit: Values = ...,
        exception: Sequence[str] = ...,
    ) -> PeriodConstraint: ...

@final
class SkewConstraint(_PortEntry):
    def __new__(cls, *, port: PortSpec, limit: Values) -> SkewConstraint: ...
    port: Final[PortSpec]
    limit: Final[Values]
    def replace(
        self, *, port: PortSpec = ..., limit: Values = ...
    ) -> SkewConstraint: ...

@final
class Arrival(_EdgeEnv): ...

@final
class Departure(_EdgeEnv): ...

@final
class Slack(_PortEntry):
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
    port: Final[str]
    rise_setup: Final[Values]
    fall_setup: Final[Values]
    rise_hold: Final[Values]
    fall_hold: Final[Values]
    period: Final[Decimal | None]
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

@final
class WaveformEdge(_Frozen):
    __match_args__: Final = ("edge", "offsets")
    def __new__(cls, edge: EdgeType, offsets: Sequence[Number]) -> WaveformEdge: ...
    edge: Final[EdgeType]
    offsets: Final[tuple[Decimal, ...]]
    def replace(
        self, *, edge: EdgeType = ..., offsets: Sequence[Number] = ...
    ) -> WaveformEdge: ...

@final
class Waveform(_PortEntry):
    def __new__(
        cls, *, port: str, period: Number, edges: Sequence[WaveformEdge]
    ) -> Waveform: ...
    port: Final[str]
    period: Final[Decimal]
    edges: Final[tuple[WaveformEdge, ...]]
    def replace(
        self,
        *,
        port: str = ...,
        period: Number = ...,
        edges: Sequence[WaveformEdge] = ...,
    ) -> Waveform: ...

@final
class Label(_EntryBase):
    def __new__(cls, *, name: str, mode: DelayMode, delay: DelayValues) -> Label: ...
    name: Final[str]
    mode: Final[DelayMode]
    delay: Final[DelayValues]
    def replace(
        self, *, name: str = ..., mode: DelayMode = ..., delay: DelayValues = ...
    ) -> Label: ...

@final
class SDFHeader(_Frozen):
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
    sdfversion: Final[str | None]
    design: Final[str | None]
    vendor: Final[str | None]
    program: Final[str | None]
    version: Final[str | None]
    divider: Final[Divider | None]
    date: Final[str | None]
    voltage: Final[str | None]
    process: Final[str | None]
    temperature: Final[str | None]
    timescale: Final[Timescale | None]
    effective_timescale: Final[Timescale]
    effective_divider: Final[Divider]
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
