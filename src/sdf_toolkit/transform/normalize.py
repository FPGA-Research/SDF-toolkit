"""Timescale-aware delay normalization for SDF files."""

from collections.abc import Callable
from decimal import Decimal
from typing import Any

from sdf_toolkit._native import field_values
from sdf_toolkit.core.delays import PathPulsePercent, Retain
from sdf_toolkit.core.sdffile import Entry, SDFFile
from sdf_toolkit.core.timingenv import WaveformEdge
from sdf_toolkit.core.values import DelayValues, Timescale, Values


def normalize_delays(sdf: SDFFile, target: Timescale) -> SDFFile:
    """Return a copy of *sdf* with every value rescaled to *target*.

    A file without a TIMESCALE is in the IEEE 1497 default of 1 ns.  Delays,
    check limits and path-constraint values all scale by the ratio of the
    source timescale to *target*, computed per value as
    ``value * source_fs / target_fs`` in exact decimal arithmetic; the ratio
    of two timescales is a power of ten, so the result is exact.

    Parameters
    ----------
    sdf : SDFFile
        The original SDF file. It is not modified.
    target : Timescale
        The timescale to rescale to.

    Returns
    -------
    SDFFile
        A new SDFFile whose header names *target* as its timescale.

    Examples
    --------
    >>> from sdf_toolkit.core.builder import SDFBuilder
    >>> from sdf_toolkit.transform.normalize import normalize_delays
    >>> from sdf_toolkit.core.values import DelayValues, Timescale, Values
    >>> from sdf_toolkit.core.delays import PortSpec
    >>> sdf = (
    ...     SDFBuilder()
    ...     .set_header(timescale=Timescale.parse("1ps"))
    ...     .add_cell("BUF", "b0")
    ...     .add_iopath(
    ...         input=PortSpec("A"),
    ...         output=PortSpec("Y"),
    ...         delay=DelayValues.of(Values(min=1.0, typ=2.0, max=3.0)),
    ...     )
    ...     .build()
    ... )
    >>> result = normalize_delays(sdf, Timescale.parse("1ns"))
    >>> str(result.header.timescale)
    '1ns'
    >>> result.cells["BUF"]["b0"][0].delay.rvalues[0].max
    Decimal('0.003')
    """
    source_fs = sdf.header.effective_timescale.femtoseconds
    target_fs = target.femtoseconds

    def rescale(value: Decimal) -> Decimal:
        return value * source_fs / target_fs

    return SDFFile(
        header=sdf.header.replace(timescale=target),
        cells={
            cell_type: {
                instance: [_scaled(entry, rescale) for entry in entries]
                for instance, entries in instances.items()
            }
            for cell_type, instances in sdf.cells.items()
        },
    )


def _scaled(entry: Entry, rescale: Callable[[Decimal], Decimal]) -> Entry:
    """Return *entry* with *rescale* applied to every value in time units.

    The limits of a PATHPULSEPERCENT are percentages of the path delay.
    """
    if isinstance(entry, PathPulsePercent):
        return entry
    fields: dict[str, Any] = {
        name: _rescaled(value, rescale) for name, value in field_values(entry).items()
    }
    return entry.replace(**fields)


def _rescaled(value: object, rescale: Callable[[Decimal], Decimal]) -> object:
    match value:
        case Decimal():
            return rescale(value)
        case Values() | DelayValues() | Retain():
            return value.map(rescale)
        case WaveformEdge():
            return value.replace(offsets=tuple(map(rescale, value.offsets)))
        case tuple():
            return tuple(_rescaled(item, rescale) for item in value)
        case _:
            return value
