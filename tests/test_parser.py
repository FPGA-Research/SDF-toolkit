"""Tests for the parser front end: error handling and public API."""

import gc
import pickle
from contextlib import suppress

import pytest
from conftest import DATA_DIR

from sdf_toolkit.core.enums import EntryType
from sdf_toolkit.parser import SDFParseError
from sdf_toolkit.parser.parser import parse_sdf, parse_sdf_file


class TestParseErrors:
    @pytest.mark.parametrize(
        ("text", "line", "column", "expected"),
        [
            pytest.param("THIS IS NOT VALID SDF", 1, 1, {"LPAR"}, id="no-delayfile"),
            pytest.param("", 1, 1, {"LPAR"}, id="empty"),
            pytest.param(
                "(DELAYFILE\n  (DESIGN 3)", 2, 11, {"QSTRING", "RPAR"}, id="char"
            ),
            pytest.param("(DELAYFILE (DESIGN)", 1, 19, {"LPAR", "RPAR"}, id="eof"),
        ],
    )
    def test_malformed_sdf_raises_parse_error(
        self, text: str, line: int, column: int, expected: set[str]
    ):
        """The error carries a file position, the expected tokens and context."""
        with pytest.raises(SDFParseError, match="SDF parsing failed") as error:
            parse_sdf(text)
        assert (error.value.line, error.value.column) == (line, column)
        assert error.value.expected == expected
        assert "^" in str(error.value)

    def test_parse_error_survives_pickling(self):
        """Its keyword fields must cross a process boundary."""
        with pytest.raises(SDFParseError) as error:
            parse_sdf("(DELAYFILE (CELL")
        restored = pickle.loads(pickle.dumps(error.value))
        assert type(restored) is SDFParseError
        assert str(restored) == str(error.value)
        assert (restored.line, restored.column, restored.expected) == (
            error.value.line,
            error.value.column,
            error.value.expected,
        )


class TestParseFile:
    def test_parse_with_comments(self):
        """SDF files with // comments should parse successfully."""
        sdf_with_comments = """(DELAYFILE
            // This is a comment
            (SDFVERSION "3.0")
            (TIMESCALE 1ps)
            (CELL
                (CELLTYPE "BUF")
                (INSTANCE buf1)
                // Comment inside cell
                (DELAY
                    (ABSOLUTE
                        (IOPATH A Z (1.0:2.0:3.0)(4.0:5.0:6.0))
                    )
                )
            )
        )"""
        result = parse_sdf(sdf_with_comments)
        assert len(result.cells) == 1
        assert "BUF" in result.cells

    @pytest.mark.parametrize(
        "comment_layout",
        [
            pytest.param(
                "/* banner */\n{sdf}",
                id="banner-before-delayfile",
            ),
            pytest.param(
                "/* banner\n   over two lines */\n{sdf}",
                id="multi-line",
            ),
            pytest.param(
                "{sdf}\n/* trailer */",
                id="after-delayfile",
            ),
        ],
    )
    def test_parse_with_block_comments(self, comment_layout: str):
        """C-style ``/* */`` comments are ignored, including before the first token."""
        sdf = """(DELAYFILE
            (SDFVERSION "3.0")
            (TIMESCALE 1ps)
            (CELL
                (CELLTYPE "BUF")
                (INSTANCE buf1)
                (DELAY (ABSOLUTE (IOPATH A Z (1.0:2.0:3.0))))
            )
        )"""
        result = parse_sdf(comment_layout.format(sdf=sdf))
        assert "BUF" in result.cells

    def test_block_comment_is_non_greedy(self):
        """Two comments on one line must not merge and swallow the text between them."""
        sdf = """(DELAYFILE
            (SDFVERSION "3.0")
            (TIMESCALE 1ps)
            (CELL
                (CELLTYPE "BUF") /* a */ (INSTANCE buf1) /* b */
                (DELAY (ABSOLUTE (IOPATH A Z (1.0:2.0:3.0))))
            )
        )"""
        result = parse_sdf(sdf)
        assert "buf1" in result.cells["BUF"]

    def test_parse_file_nonexistent(self):
        with pytest.raises(OSError, match="Error reading SDF file"):
            parse_sdf_file("/nonexistent/path/file.sdf")


class TestModuleLevelFunctions:
    def test_parse_sdf_file(self):
        result = parse_sdf_file(DATA_DIR / "test1.sdf")
        assert hasattr(result, "cells")


def _cell(celltype: str, instance: str) -> str:
    return (
        f'  (CELL (CELLTYPE "{celltype}") (INSTANCE {instance})\n'
        "    (DELAY (ABSOLUTE (PORT A (0.1:0.2:0.3)) (IOPATH A Y (0.4:0.5:0.6)))))\n"
    )


def _sdf(cells: str) -> str:
    return f'(DELAYFILE (SDFVERSION "3.0") (DESIGN "top")\n{cells})\n'


class TestFileOrder:
    def test_header_item_after_cells_wins(self):
        """A DESIGN written after the cells overrides the one before them."""
        text = _sdf(_cell("BUF", "i1") + '  (DESIGN "rewritten")\n')
        assert parse_sdf(text).header.design == "rewritten"

    def test_repeated_instance_appends_in_file_order(self):
        text = _sdf(_cell("BUF", "dup") + _cell("AND2", "other") + _cell("BUF", "dup"))
        entries = parse_sdf(text).cells["BUF"]["dup"]
        assert [entry.type for entry in entries] == [
            EntryType.PORT,
            EntryType.IOPATH,
            EntryType.PORT,
            EntryType.IOPATH,
        ]
        assert entries[:2] == entries[2:]

    @pytest.mark.parametrize(
        ("cells", "instances"),
        [
            pytest.param(
                '  (CELL (CELLTYPE "a)b (CELL x") (INSTANCE i1))\n'
                + _cell("BUF", "i2"),
                {"a)b (CELL x": ["i1"], "BUF": ["i2"]},
                id="paren-in-quoted-celltype",
            ),
            pytest.param(
                _cell("BUF", "i1")
                + "// (CELL (CELLTYPE nope) (INSTANCE nope)\n"
                + _cell("BUF", "i2"),
                {"BUF": ["i1", "i2"]},
                id="cell-in-comment",
            ),
            pytest.param(
                '  (CELL (CELLTYPE "INV_BA") (INSTANCE AFLSDF_INV_738))\n'
                + _cell("BUF", "i2"),
                {"INV_BA": ["AFLSDF_INV_738"], "BUF": ["i2"]},
                id="cell-without-timing",
            ),
        ],
    )
    def test_cell_boundaries(self, cells: str, instances: dict[str, list[str]]):
        """Parentheses in strings and comments do not open or close a cell."""
        parsed = parse_sdf(_sdf(cells)).cells
        assert {k: list(v) for k, v in parsed.items()} == instances


@pytest.mark.parametrize("enabled_before", [True, False])
@pytest.mark.parametrize(
    "text",
    [
        pytest.param(_sdf(_cell("BUF", "i1")), id="success"),
        pytest.param("(DELAYFILE (CELL (CELLTYPE nope))", id="syntax-error"),
    ],
)
def test_parse_leaves_the_collector_as_it_found_it(enabled_before: bool, text: str):
    """The parse holds cyclic collection off, and hands back the prior state."""
    was_enabled = gc.isenabled()
    try:
        gc.enable() if enabled_before else gc.disable()
        with suppress(SDFParseError):
            parse_sdf(text)
        assert gc.isenabled() is enabled_before
    finally:
        gc.enable() if was_enabled else gc.disable()
