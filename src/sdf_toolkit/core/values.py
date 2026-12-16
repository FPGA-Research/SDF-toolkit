"""Exact delay numbers, the timescale, and the rvalue containers.

Every number is an exact {class}`decimal.Decimal`: the parser reads it from
the text of the file, so sums and differences of delays carry no binary
rounding.  A constructor also takes an ``int`` or a ``float``; a float becomes
the decimal its shortest ``repr`` writes, so ``Values(min=0.1)`` holds
``Decimal("0.1")``.

An SDF delay is an ordered list of rvalues. The position of an rvalue in the
list selects the signal transition it times, and each rvalue is a
``(min:typ:max)`` triple whose positions select the process corner. The model
keeps both axes explicit: {class}`DelayValues` holds the rvalues in file order
and {class}`Values` holds one triple, so a consumer chooses a transition and a
corner instead of reading a field whose meaning depends on the rvalue count.
"""

from decimal import Decimal

from sdf_toolkit import _native
from sdf_toolkit._native import DelayValues as DelayValues
from sdf_toolkit._native import PulseLimits as PulseLimits
from sdf_toolkit._native import Timescale as Timescale
from sdf_toolkit._native import Values as Values
from sdf_toolkit.core.enums import TimeUnit
from sdf_toolkit.errors import SDFToolkitError


class SDFModelError(SDFToolkitError, ValueError):
    """A value breaks an IEEE 1497 rule the model checks on construction."""


class MissingDelayError(SDFToolkitError, ValueError):
    """No delay value exists for the requested corner and edge selection."""


class UnalignableDelayError(SDFModelError):
    """Two delays share no rvalue form, since only one gives the X transitions."""


Number = Decimal | int | float
"""A number a model constructor accepts; it is stored as a {class}`~decimal.Decimal`."""


def to_decimal(value: Number) -> Decimal:
    """Return *value* as an exact decimal.

    A float becomes the decimal its shortest ``repr`` writes, which is the
    number a literal such as ``0.1`` was written as.

    Raises
    ------
    TypeError
        If *value* is not a Decimal, int or float, or is a bool.

    Examples
    --------
    >>> to_decimal(0.1)
    Decimal('0.1')
    >>> to_decimal(3)
    Decimal('3')
    """
    match value:
        case bool():
            msg = f"An SDF number cannot be the bool {value!r}"
            raise TypeError(msg)
        case Decimal():
            return value
        case int():
            return Decimal(value)
        case float():
            return Decimal(repr(value))
        case _:
            msg = f"An SDF number is a Decimal, int or float, got {value!r}"
            raise TypeError(msg)


def format_number(value: Decimal) -> str:
    """Write *value* as Python writes the float of the same value.

    Trailing zeros go, a whole number keeps one decimal place, and very
    large or small magnitudes use exponent form, so a value read from text
    with at most 15 significant digits is written as ``repr(float(text))``.
    Digits past what a float holds are kept.

    Examples
    --------
    >>> format_number(Decimal("0.050"))
    '0.05'
    >>> format_number(Decimal("3"))
    '3.0'
    >>> format_number(Decimal("1E-5"))
    '1e-05'
    >>> format_number(Decimal("0.12345678901234567890"))
    '0.1234567890123456789'
    """
    return _native.format_number(value) if value.is_finite() else repr(float(value))


def format_whole(value: Decimal) -> str:
    """Write *value* as an integer when it has no fractional part.

    Examples
    --------
    >>> format_whole(Decimal("1.000"))
    '1'
    >>> format_whole(Decimal("1.800"))
    '1.8'
    """
    if value.is_finite() and value == value.to_integral_value():
        return str(int(value))
    return format_number(value)


DEFAULT_TIMESCALE = Timescale(value=1, unit=TimeUnit.NS)


DEFAULT_TOLERANCE = Decimal("1e-9")
"""Default absolute tolerance of the ``approx_eq`` methods and of diff."""
