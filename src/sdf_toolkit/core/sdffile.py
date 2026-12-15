"""The SDF file, its header, LABEL entries, and the dictionary form of each entry.

{class}`SDFFile` keeps each cell instance's entries as a list in file order.
{func}`entry_to_dict` and {func}`entry_from_dict` sit in this module because
{meth}`SDFFile.to_dict` and {meth}`SDFFile.from_dict` call them and they
dispatch over every member of {data}`Entry`, LABEL included.
"""

from collections.abc import Callable, Iterable, Mapping
from typing import Any

from sdf_toolkit._native import Label as Label
from sdf_toolkit._native import SDFFile as SDFFile
from sdf_toolkit._native import SDFHeader as SDFHeader
from sdf_toolkit._native import field_values
from sdf_toolkit.core.checks import (
    BidirectSkew,
    Hold,
    NoChange,
    Period,
    Recovery,
    Recrem,
    Removal,
    Setup,
    SetupHold,
    Skew,
    TimingCheck,
    Width,
)
from sdf_toolkit.core.delays import (
    ArcKey,
    Cond,
    CondElse,
    DelayEntry,
    Device,
    Interconnect,
    Iopath,
    NetDelay,
    PathPulse,
    PathPulsePercent,
    Port,
    PortSpec,
    PulseEntry,
    Retain,
    TimingPortSpec,
)
from sdf_toolkit.core.enums import DelayMode, EdgeType, EntryType
from sdf_toolkit.core.timingenv import (
    Arrival,
    ConstraintPath,
    Departure,
    DiffConstraint,
    PathConstraint,
    PeriodConstraint,
    SkewConstraint,
    Slack,
    SumConstraint,
    TimingEnvEntry,
    Waveform,
    WaveformEdge,
)
from sdf_toolkit.core.values import (
    DelayValues,
    Number,
    PulseLimits,
    Values,
)

Entry = DelayEntry | PulseEntry | TimingCheck | TimingEnvEntry | Label

DEFAULT_DIVIDER = SDFHeader().effective_divider


# Cell type -> instance -> entries in file order.
CellsDict = dict[str, dict[str, list[Entry]]]


def group_by_key(entries: Iterable[Entry]) -> dict[ArcKey, list[Entry]]:
    """Group *entries* by arc, keeping file order within each group."""
    groups: dict[ArcKey, list[Entry]] = {}
    for entry in entries:
        groups.setdefault(entry.key, []).append(entry)
    return groups


def _delay_labels(delay: DelayValues, name: str = "delay") -> list[tuple[str, Values]]:
    labels = [(f"{name}[{i}]", v) for i, v in enumerate(delay.rvalues)]
    for i, limits in enumerate(delay.limits or ()):
        if limits is not None:
            labels.append((f"{name}[{i}].reject", limits.reject))
            if limits.error is not None:
                labels.append((f"{name}[{i}].error", limits.error))
    return labels


def labelled_values(entry: Entry) -> list[tuple[str, Values]]:
    """Return every value triple of *entry*, labelled by the field it fills.

    Delay rvalues read ``delay[i]`` in file order; checks read ``limit`` or
    their two named limits; a path constraint reads ``rise`` and ``fall``.
    """
    match entry:
        case Iopath():
            return _delay_labels(entry.delay) + [
                label
                for k, retain in enumerate(entry.retain)
                for label in _delay_labels(retain.delay, f"retain[{k}]")
            ]
        case Port() | Interconnect() | Device() | NetDelay() | Label():
            return _delay_labels(entry.delay)
        case PathPulse() | PathPulsePercent():
            error = [] if entry.error is None else [("error", entry.error)]
            return [("reject", entry.reject), *error]
        case Setup() | Hold() | Recovery() | Removal() | Skew() | Width() | Period():
            return [("limit", entry.limit)]
        case SetupHold():
            return [("setup", entry.setup), ("hold", entry.hold)]
        case Recrem():
            return [("recovery", entry.recovery), ("removal", entry.removal)]
        case BidirectSkew():
            return [
                ("first_limit", entry.first_limit),
                ("second_limit", entry.second_limit),
            ]
        case NoChange():
            return [("setup", entry.setup), ("hold", entry.hold)]
        case PathConstraint():
            return [("rise", entry.rise), ("fall", entry.fall)]
        case SumConstraint() | DiffConstraint():
            fall = [] if entry.fall is None else [("fall", entry.fall)]
            return [("rise", entry.rise), *fall]
        case PeriodConstraint() | SkewConstraint():
            return [("limit", entry.limit)]
        case Arrival() | Departure():
            return [
                ("earliest_rise", entry.earliest_rise),
                ("latest_rise", entry.latest_rise),
                ("earliest_fall", entry.earliest_fall),
                ("latest_fall", entry.latest_fall),
            ]
        case Slack():
            return [
                ("rise_setup", entry.rise_setup),
                ("fall_setup", entry.fall_setup),
                ("rise_hold", entry.rise_hold),
                ("fall_hold", entry.fall_hold),
            ]
        case Waveform():
            # Offsets and the period are plain numbers, not triples.
            return []


def entry_to_dict(entry: Entry) -> dict[str, Any]:
    """Return *entry* as a JSON-ready dictionary tagged with its ``type``.

    A ``CONDELSE`` becomes an empty mapping, so it stays distinct from an
    absent condition, which becomes None.
    """
    return {"type": str(entry.type), **_plain_fields(field_values(entry).items())}


def _plain(value: object) -> object:
    match value:
        case Values():
            return value.to_dict()
        case PulseLimits(reject=reject, error=error):
            return {
                "reject": reject.to_dict(),
                "error": None if error is None else error.to_dict(),
            }
        case DelayValues(rvalues=rvalues, limits=limits):
            return {
                "rvalues": tuple(v.to_dict() for v in rvalues),
                "limits": None if limits is None else tuple(map(_plain, limits)),
            }
        case tuple():
            return tuple(map(_plain, value))
        case (
            Cond()
            | CondElse()
            | PortSpec()
            | TimingPortSpec()
            | Retain()
            | ArcKey()
            | ConstraintPath()
            | WaveformEdge()
        ):
            return _plain_fields(field_values(value).items())
        case _:
            return value


def _plain_fields(items: Iterable[tuple[str, Any]]) -> dict[str, Any]:
    return {name: _plain(value) for name, value in items}


def _optional[T, R](fn: Callable[[T], R]) -> Callable[[T | None], R | None]:
    return lambda value: None if value is None else fn(value)


def _values(data: Mapping[str, Number | None]) -> Values:
    return Values(min=data["min"], typ=data["typ"], max=data["max"])


def _pulse_limits(data: Mapping[str, Any]) -> PulseLimits:
    return PulseLimits(
        reject=_values(data["reject"]),
        error=_optional(_values)(data["error"]),
    )


def _delay(data: Mapping[str, Any]) -> DelayValues:
    limits = data["limits"]
    return DelayValues(
        rvalues=tuple(_values(v) for v in data["rvalues"]),
        limits=None
        if limits is None
        else tuple(_optional(_pulse_limits)(lim) for lim in limits),
    )


def _port(data: Mapping[str, Any]) -> PortSpec:
    return PortSpec(port=data["port"], edge=_optional(EdgeType)(data["edge"]))


def _cond(data: Mapping[str, Any]) -> Cond:
    return Cond(equation=data["equation"], name=data["name"])


def _timing_port(data: Mapping[str, Any]) -> TimingPortSpec:
    return TimingPortSpec(
        port=data["port"],
        edge=_optional(EdgeType)(data["edge"]),
        cond=_optional(_cond)(data["cond"]),
    )


def _delay_cond(data: Mapping[str, Any] | None) -> Cond | CondElse | None:
    if data is None:
        return None
    return _cond(data) if data else CondElse()


def _pulse_path(data: list[str] | None) -> tuple[str, str] | None:
    if data is None:
        return None
    source, sink = data
    return (source, sink)


type _Converter = Callable[[Any], Any]

_OPT_VALUES = _optional(_values)
_OPT_COND = _optional(_cond)
_OPT_PORT = _optional(_port)

_CONVERTERS: dict[str, _Converter] = {
    "mode": DelayMode,
    "delay": _delay,
    "cond": _delay_cond,
    "scond": _OPT_COND,
    "ccond": _OPT_COND,
    "error": _OPT_VALUES,
    "path": _pulse_path,
    "ports": tuple,
    "exception": tuple,
    "paths": lambda ps: tuple(
        ConstraintPath(start=p["start"], end=p["end"]) for p in ps
    ),
    "retain": lambda rs: tuple(Retain(delay=_delay(r["delay"])) for r in rs),
    "edges": lambda es: tuple(
        WaveformEdge(edge=EdgeType(e["edge"]), offsets=tuple(e["offsets"])) for e in es
    ),
    **dict.fromkeys(("input", "output", "source", "load"), _port),
    **dict.fromkeys(
        ("data", "reference", "stamp", "check", "first", "second", "control"),
        _timing_port,
    ),
    **dict.fromkeys(
        (
            "limit",
            "setup",
            "hold",
            "recovery",
            "removal",
            "first_limit",
            "second_limit",
            "rise",
            "fall",
            "earliest_rise",
            "latest_rise",
            "earliest_fall",
            "latest_fall",
            "rise_setup",
            "fall_setup",
            "rise_hold",
            "fall_hold",
            "reject",
        ),
        _values,
    ),
}

_DELAY = ("mode", "delay", "cond")
_PULSE = ("path", "reject", "error")
_LIMIT = ("data", "reference", "limit")
_ONE_PORT = ("port", "limit")
_PATH_SET = ("paths", "rise", "fall")
_EDGE_ENV = (
    "reference",
    "port",
    "earliest_rise",
    "latest_rise",
    "earliest_fall",
    "latest_fall",
)

type _Schema = tuple[Callable[..., Entry], tuple[str, ...], dict[str, _Converter]]

_ENTRY_SCHEMAS: dict[EntryType, _Schema] = {
    EntryType.IOPATH: (Iopath, (*_DELAY, "input", "output", "retain"), {}),
    EntryType.PORT: (Port, (*_DELAY, "port"), {"port": _port}),
    EntryType.INTERCONNECT: (Interconnect, (*_DELAY, "source", "load"), {}),
    EntryType.DEVICE: (Device, (*_DELAY, "output"), {"output": _OPT_PORT}),
    EntryType.NETDELAY: (NetDelay, (*_DELAY, "net"), {}),
    EntryType.PATHPULSE: (PathPulse, _PULSE, {}),
    EntryType.PATHPULSEPERCENT: (PathPulsePercent, _PULSE, {}),
    EntryType.SETUP: (Setup, _LIMIT, {}),
    EntryType.HOLD: (Hold, _LIMIT, {}),
    EntryType.RECOVERY: (Recovery, _LIMIT, {}),
    EntryType.REMOVAL: (Removal, _LIMIT, {}),
    EntryType.SETUPHOLD: (
        SetupHold,
        ("data", "reference", "setup", "hold", "scond", "ccond"),
        {},
    ),
    EntryType.RECREM: (
        Recrem,
        ("data", "reference", "recovery", "removal", "scond", "ccond"),
        {},
    ),
    EntryType.SKEW: (Skew, ("stamp", "check", "limit"), {}),
    EntryType.BIDIRECTSKEW: (
        BidirectSkew,
        ("first", "second", "first_limit", "second_limit"),
        {},
    ),
    EntryType.NOCHANGE: (NoChange, ("control", "data", "setup", "hold"), {}),
    EntryType.WIDTH: (Width, _ONE_PORT, {"port": _timing_port}),
    EntryType.PERIOD: (Period, _ONE_PORT, {"port": _timing_port}),
    EntryType.PATHCONSTRAINT: (PathConstraint, ("name", "ports", "rise", "fall"), {}),
    EntryType.SUM: (SumConstraint, _PATH_SET, {"fall": _OPT_VALUES}),
    EntryType.DIFF: (DiffConstraint, _PATH_SET, {"fall": _OPT_VALUES}),
    EntryType.PERIODCONSTRAINT: (PeriodConstraint, ("port", "limit", "exception"), {}),
    EntryType.SKEWCONSTRAINT: (SkewConstraint, ("port", "limit"), {"port": _port}),
    EntryType.ARRIVAL: (Arrival, _EDGE_ENV, {"reference": _OPT_PORT}),
    EntryType.DEPARTURE: (Departure, _EDGE_ENV, {"reference": _OPT_PORT}),
    EntryType.SLACK: (
        Slack,
        ("port", "rise_setup", "fall_setup", "rise_hold", "fall_hold", "period"),
        {},
    ),
    EntryType.LABEL: (Label, ("name", "mode", "delay"), {}),
    EntryType.WAVEFORM: (Waveform, ("port", "period", "edges"), {}),
}


def entry_from_dict(data: Mapping[str, Any]) -> Entry:
    """Rebuild an entry from {func}`entry_to_dict` output.

    Raises
    ------
    ValueError
        If ``type`` is unknown or a value is not valid SDF.
    KeyError
        If a field the entry type needs is missing.
    """
    cls, names, overrides = _ENTRY_SCHEMAS[EntryType(data["type"])]
    return cls(
        **{
            k: fn(data[k]) if (fn := overrides.get(k, _CONVERTERS.get(k))) else data[k]
            for k in names
        }
    )
