"""The SDF file, its header, LABEL entries, and the dictionary form of each entry.

{class}`SDFFile` keeps each cell instance's entries as a list in file order.
{func}`entry_to_dict` and {func}`entry_from_dict` sit in this module because
{meth}`SDFFile.to_dict` and {meth}`SDFFile.from_dict` call them and they
dispatch over every member of {data}`Entry`, LABEL included.
"""

from collections.abc import Callable, Iterable, Mapping
from inspect import signature
from typing import Any, get_args

from sdf_toolkit._native import Label as Label
from sdf_toolkit._native import SDFFile as SDFFile
from sdf_toolkit._native import SDFHeader as SDFHeader
from sdf_toolkit._native import field_values
from sdf_toolkit.core.checks import (
    TimingCheck,
)
from sdf_toolkit.core.delays import (
    ArcKey,
    Cond,
    CondElse,
    DelayEntry,
    PortSpec,
    PulseEntry,
    Retain,
    TimingPortSpec,
)
from sdf_toolkit.core.enums import EntryType
from sdf_toolkit.core.timingenv import (
    ConstraintPath,
    TimingEnvEntry,
    WaveformEdge,
)
from sdf_toolkit.core.values import (
    DelayValues,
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


def _delay_labels(delay: DelayValues, name: str) -> list[tuple[str, Values]]:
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
    return [
        label
        for name, value in field_values(entry).items()
        for label in _field_labels(name, value)
    ]


def _field_labels(name: str, value: object) -> list[tuple[str, Values]]:
    match value:
        case Values():
            return [(name, value)]
        case DelayValues():
            return _delay_labels(value, name)
        case Retain():
            return _delay_labels(value.delay, name)
        case tuple():
            return [
                label
                for k, item in enumerate(value)
                for label in _field_labels(f"{name}[{k}]", item)
            ]
        case _:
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


def _parameters(cls: Callable[..., object]) -> tuple[str, ...]:
    return tuple(signature(cls).parameters)


_PART_CLASSES: dict[frozenset[object], Callable[..., object]] = {
    frozenset(_parameters(cls)): cls
    for cls in (
        Values,
        PulseLimits,
        DelayValues,
        PortSpec,
        TimingPortSpec,
        Cond,
        CondElse,
        Retain,
        ConstraintPath,
        WaveformEdge,
    )
}

_ENTRY_CLASSES: dict[EntryType, tuple[Callable[..., Entry], tuple[str, ...]]] = {
    cls.type: (cls, _parameters(cls)) for cls in get_args(Entry)
}


def _part(data: object) -> object:
    match data:
        case Mapping():
            cls = _PART_CLASSES.get(frozenset(data))
            if cls is None:
                msg = f"no SDF value has the keys {sorted(map(str, data))}"
                raise ValueError(msg)
            return cls(**{str(name): _part(value) for name, value in data.items()})
        case list() | tuple():
            return tuple(map(_part, data))
        case _:
            return data


def entry_from_dict(data: Mapping[str, Any]) -> Entry:
    """Rebuild an entry from {func}`entry_to_dict` output.

    Raises
    ------
    ValueError
        If ``type`` is unknown or a value is not valid SDF.
    TypeError
        If a field holds another kind of value than the entry type takes.
    KeyError
        If a field the entry type needs is missing.
    """
    cls, names = _ENTRY_CLASSES[EntryType(data["type"])]
    return cls(**{name: _part(data[name]) for name in names})
