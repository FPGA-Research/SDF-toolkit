"""Error raised when SDF text does not match the grammar.

The Rust parser reports a syntax error as {class}`SDFParseError`.  It subclasses
``ValueError`` because the model raises ``ValueError`` for text that matches
the grammar but breaks an IEEE 1497 rule, and one ``except`` covers both.
"""

from functools import partial

from sdf_toolkit.errors import SDFToolkitError


class SDFParseError(SDFToolkitError, ValueError):
    """SDF text does not match the grammar at *line* and *column* (1-based)."""

    def __init__(
        self, message: str, *, line: int, column: int, expected: frozenset[str]
    ) -> None:
        super().__init__(message)
        self.line = line
        self.column = column
        self.expected = expected

    def __reduce__(self) -> tuple[partial["SDFParseError"], tuple[str]]:
        """Pickle the keyword fields too, so the error crosses a process boundary."""
        rebuild = partial(
            type(self), line=self.line, column=self.column, expected=self.expected
        )
        return rebuild, (str(self),)


class UnsupportedConstructError(SDFParseError):
    """SDF text uses a construct the grammar names only to reject it."""


class StandardViolationError(SDFParseError):
    """SDF text uses a construct the rules of the parse forbid.

    The message names the construct, the standard or option that forbids it
    and the switch that reads it.
    """


class StandardMismatchError(SDFToolkitError, ValueError):
    """The SDFVERSION of a file names a standard other than the one asked for."""
