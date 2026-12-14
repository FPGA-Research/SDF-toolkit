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


def _optional_decimal(value: Number | None) -> Decimal | None:
    return None if value is None else to_decimal(value)


# Python's float repr switches to exponent form outside these decimal-point
# positions, and format_number follows it so written files keep their text.
_REPR_FIXED_POINTS = range(-3, 17)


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
    if not value.is_finite():
        return repr(float(value))
    sign, digit_tuple, special = value.as_tuple()
    exponent = int(special)
    digits = "".join(map(str, digit_tuple)).rstrip("0")
    if not digits:
        return "-0.0" if sign else "0.0"
    exponent += len(digit_tuple) - len(digits)
    point = len(digits) + exponent
    if point in _REPR_FIXED_POINTS:
        if point <= 0:
            text = f"0.{'0' * -point}{digits}"
        elif point >= len(digits):
            text = f"{digits}{'0' * (point - len(digits))}.0"
        else:
            text = f"{digits[:point]}.{digits[point:]}"
    else:
        mantissa = digits[0] if len(digits) == 1 else f"{digits[0]}.{digits[1:]}"
        text = f"{mantissa}e{point - 1:+03d}"
    return f"-{text}" if sign else text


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


def _require_non_negative(owner: object, field: str, values: Values | None) -> None:
    """Reject a negative corner in a field the grammar types ``value``.

    OVI SDF 3.0 p.3-28 and p.4-7 let an ``rvalue`` be negative but limit a
    ``value`` to zero or positive.

    Raises
    ------
    SDFModelError
        If any present corner of *values* is below zero.
    """
    if values is None:
        return
    corners = (values.min, values.typ, values.max)
    if any(v is not None and v < 0 for v in corners):
        triple = ":".join("" if v is None else format_whole(v) for v in corners)
        msg = (
            f"{owner} {field} ({triple}) is negative, but SDF types it as a value, "
            "which is zero or positive"
        )
        raise SDFModelError(msg)
