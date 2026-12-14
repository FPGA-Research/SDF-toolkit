"""SDF parser front end over the Rust ``sdf`` crate.

The Rust parser runs with the GIL released, then the binding wraps each
entry of its model in the pyclass of its kind inside an {class}`SDFFile`.  The
cyclic collector stays off for the wrap, which allocates one Python object
per entry and a dict and list per cell instance.
"""

import gc
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from sdf_toolkit import _native
from sdf_toolkit.core.sdffile import SDFFile
from sdf_toolkit.parser.standard import SDFStandard


def _read_sdf(filepath: Path | str) -> str:
    """Read an SDF file from disk."""
    try:
        return Path(filepath).read_text()
    except OSError as e:
        raise OSError(f"Error reading SDF file {filepath}: {e!s}") from e


@contextmanager
def deferred_cyclic_gc() -> Iterator[None]:
    """Hold the cyclic collector off for the duration of a parse.

    The model is a tree, so reference counting frees it and a generation pass
    walks the live heap for nothing.  The collector is process-wide, and a
    caller that had already disabled it keeps it disabled.
    """
    enabled = gc.isenabled()
    gc.disable()
    try:
        yield
    finally:
        if enabled:
            gc.enable()


def parse_sdf(
    input_text: str,
    *,
    standard: SDFStandard | None = None,
    loose_cond: bool = False,
) -> SDFFile:
    """Parse SDF text into an {class}`SDFFile`.

    Parameters
    ----------
    input_text : str
        The raw SDF file content.
    standard : SDFStandard | None
        The standard whose construct rules the text must meet.  None applies
        the IEEE 1497 rules and skips the SDFVERSION check; an explicit
        standard also rejects an SDFVERSION that names the other one.
    loose_cond : bool
        Let a delay ``COND`` or ``CONDELSE`` wrap any number of entries of
        any delay type.  Both standards allow exactly one ``IOPATH``.

    Returns
    -------
    SDFFile
        The parsed SDF file object.

    Raises
    ------
    SDFParseError
        If the text does not match the SDF grammar, or uses a construct the
        rules forbid ({class}`StandardViolationError`).
    StandardMismatchError
        If the SDFVERSION names a standard other than *standard*.
    ValueError
        If the text breaks a rule the model checks.
    """
    with deferred_cyclic_gc():
        return _native.parse_sdf(
            input_text,
            standard=None if standard is None else str(standard),
            loose_cond=loose_cond,
        )


def parse_sdf_file(
    filepath: Path | str,
    *,
    standard: SDFStandard | None = None,
    loose_cond: bool = False,
) -> SDFFile:
    """Parse an SDF file from disk.

    Parameters
    ----------
    filepath : Path | str
        Path of the SDF file to read.
    standard : SDFStandard | None
        The standard to hold the file to, as in {func}`parse_sdf`.
    loose_cond : bool
        Accept a loose delay ``COND``, as in {func}`parse_sdf`.

    Returns
    -------
    SDFFile
        The parsed SDF file object.
    """
    return parse_sdf(_read_sdf(filepath), standard=standard, loose_cond=loose_cond)
