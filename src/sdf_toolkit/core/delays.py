"""DELAY and pulse-limit entries, with the port and condition types every entry shares.

Each entry kind is its own frozen dataclass with only the fields its SDF
construct has. {attr}`Iopath.key` and its siblings return an {class}`ArcKey`
built from the construct itself, so merge and diff match entries by the arc
they time rather than by a generated name.
"""

from dataclasses import dataclass
from typing import ClassVar

from sdf_toolkit._native import ArcKey as ArcKey
from sdf_toolkit._native import Cond as Cond
from sdf_toolkit._native import CondElse as CondElse
from sdf_toolkit._native import PortSpec as PortSpec
from sdf_toolkit._native import Retain as Retain
from sdf_toolkit._native import TimingPortSpec as TimingPortSpec
from sdf_toolkit.core.enums import DelayMode, EntryType
from sdf_toolkit.core.values import DelayValues, Values, _require_non_negative


@dataclass(frozen=True, kw_only=True)
class _DelayEntry:
    """Fields every ``DELAY`` entry carries."""

    mode: DelayMode
    delay: DelayValues
    cond: Cond | CondElse | None = None

    type: ClassVar[EntryType]

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """Ports of the entry in SDF order."""
        raise NotImplementedError

    @property
    def key(self) -> ArcKey:
        """Arc identity of the entry."""
        return ArcKey(type=self.type, pins=self.pins, cond=self.cond, mode=self.mode)


@dataclass(frozen=True, kw_only=True)
class Iopath(_DelayEntry):
    """An ``IOPATH`` delay from an input port to an output port.

    *retain* holds the ``RETAIN`` entries in file order.
    """

    input: PortSpec
    output: PortSpec
    retain: tuple[Retain, ...] = ()

    type: ClassVar[EntryType] = EntryType.IOPATH

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """Input then output port."""
        return (self.input, self.output)


@dataclass(frozen=True, kw_only=True)
class Port(_DelayEntry):
    """A ``PORT`` delay on an input port, with its driver left implicit."""

    port: PortSpec

    type: ClassVar[EntryType] = EntryType.PORT

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """The one port."""
        return (self.port,)


@dataclass(frozen=True, kw_only=True)
class Interconnect(_DelayEntry):
    """An ``INTERCONNECT`` delay from a source port to a load port."""

    source: PortSpec
    load: PortSpec

    type: ClassVar[EntryType] = EntryType.INTERCONNECT

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """Source then load port."""
        return (self.source, self.load)


@dataclass(frozen=True, kw_only=True)
class Device(_DelayEntry):
    """A ``DEVICE`` delay; without an output port it applies to every output."""

    output: PortSpec | None

    type: ClassVar[EntryType] = EntryType.DEVICE

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """The output port, if the entry names one."""
        return () if self.output is None else (self.output,)


@dataclass(frozen=True, kw_only=True)
class NetDelay(_DelayEntry):
    """A ``NETDELAY`` from every source to every load of the net *net*."""

    net: str

    type: ClassVar[EntryType] = EntryType.NETDELAY

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """The net, which takes no edge."""
        return (PortSpec(port=self.net),)


@dataclass(frozen=True, kw_only=True)
class _PulseEntry:
    """A ``DELAY`` deltype that sets how pulses propagate on a path.

    Without *path* the entry covers every IOPATH of the cell.  It sits
    beside ``ABSOLUTE`` and ``INCREMENT`` blocks, so it has no mode.

    Raises
    ------
    SDFModelError
        If a limit is negative.
    """

    path: tuple[str, str] | None
    reject: Values
    error: Values | None = None

    type: ClassVar[EntryType]

    def __post_init__(self) -> None:
        """Reject a negative limit."""
        _require_non_negative(self.key, "reject limit", self.reject)
        _require_non_negative(self.key, "error limit", self.error)

    @property
    def pins(self) -> tuple[PortSpec, ...]:
        """Input then output port, if the entry names a path."""
        if self.path is None:
            return ()
        return tuple(PortSpec(port=p) for p in self.path)

    @property
    def key(self) -> ArcKey:
        """Arc identity of the entry."""
        return ArcKey(type=self.type, pins=self.pins, cond=None, mode=None)


@dataclass(frozen=True, kw_only=True)
class PathPulse(_PulseEntry):
    """A ``PATHPULSE``: pulse rejection and X limits as times."""

    type: ClassVar[EntryType] = EntryType.PATHPULSE


@dataclass(frozen=True, kw_only=True)
class PathPulsePercent(_PulseEntry):
    """A ``PATHPULSEPERCENT``: the limits as percentages of the path delay."""

    type: ClassVar[EntryType] = EntryType.PATHPULSEPERCENT


DelayEntry = Iopath | Port | Interconnect | Device | NetDelay


PulseEntry = PathPulse | PathPulsePercent
