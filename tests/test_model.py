"""Tests for model.py: header, values, delay transitions, entries and JSON form."""

import copy
import pickle
from decimal import Decimal

import pytest

from sdf_toolkit.core.checks import (
    BidirectSkew,
    Hold,
    NoChange,
    Period,
    Recrem,
    Setup,
    SetupHold,
    Skew,
    Width,
)
from sdf_toolkit.core.delays import (
    ArcKey,
    Cond,
    CondElse,
    Device,
    Interconnect,
    Iopath,
    NetDelay,
    PathPulse,
    PathPulsePercent,
    Port,
    PortSpec,
    Retain,
    TimingPortSpec,
)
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
from sdf_toolkit.core.sdffile import (
    Entry,
    Label,
    SDFFile,
    SDFHeader,
    entry_from_dict,
    entry_to_dict,
)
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
    Waveform,
    WaveformEdge,
)
from sdf_toolkit.core.values import (
    DelayValues,
    MissingDelayError,
    PulseLimits,
    SDFModelError,
    Timescale,
    Values,
)


def _v(value: float) -> Values:
    return Values.uniform(value)


def _delay(count: int) -> DelayValues:
    """A delay whose n-th rvalue is n + 1, so positions are readable."""
    return DelayValues(rvalues=tuple(_v(i + 1) for i in range(count)))


class TestSDFHeader:
    def test_to_dict_filters_none(self):
        header = SDFHeader(sdfversion="2.1", design="top")
        assert header.to_dict() == {
            HeaderField.SDFVERSION: "2.1",
            HeaderField.DESIGN: "top",
        }

    def test_to_dict_writes_typed_fields_as_sdf(self):
        header = SDFHeader(divider=Divider.SLASH, timescale=Timescale.parse("10ps"))
        assert header.to_dict() == {
            HeaderField.DIVIDER: "/",
            HeaderField.TIMESCALE: "10ps",
        }

    def test_from_dict_round_trip(self):
        header = SDFHeader(
            sdfversion="3.0", divider=Divider.SLASH, timescale=Timescale.parse("1ns")
        )
        assert SDFHeader.from_dict(header.to_dict()) == header

    @pytest.mark.parametrize(
        ("header", "timescale", "divider"),
        [
            (SDFHeader(), Timescale(value=1, unit=TimeUnit.NS), Divider.DOT),
            (
                SDFHeader(timescale=Timescale.parse("100ps"), divider=Divider.SLASH),
                Timescale(value=100, unit=TimeUnit.PS),
                Divider.SLASH,
            ),
        ],
    )
    def test_effective_fields_apply_spec_defaults(self, header, timescale, divider):
        assert header.effective_timescale == timescale
        assert header.effective_divider == divider

    def test_merged_later_fields_win(self):
        merged = SDFHeader(design="a", vendor="v").merged(SDFHeader(design="b"))
        assert merged == SDFHeader(design="b", vendor="v")


class TestTimescale:
    @pytest.mark.parametrize(
        ("text", "value", "unit", "femtoseconds"),
        [
            ("1ns", 1, TimeUnit.NS, 1_000_000),
            ("10 ps", 10, TimeUnit.PS, 10_000),
            ("100us", 100, TimeUnit.US, 100_000_000_000),
            ("1.0fs", 1, TimeUnit.FS, 1),
        ],
    )
    def test_parse(self, text, value, unit, femtoseconds):
        timescale = Timescale.parse(text)
        assert (timescale.value, timescale.unit) == (value, unit)
        assert timescale.femtoseconds == femtoseconds

    @pytest.mark.parametrize("text", ["", "ns", "2ns", "1 parsec", "1ns trailing"])
    def test_parse_rejects(self, text):
        with pytest.raises(ValueError, match="timescale"):
            Timescale.parse(text)

    def test_str(self):
        assert str(Timescale.parse("10 ps")) == "10ps"


class TestValues:
    def test_to_dict(self):
        v = Values(min=1.0, typ=2.0, max=3.0)
        assert v.to_dict() == {"min": 1.0, "typ": 2.0, "max": 3.0}

    def test_to_dict_with_nones(self):
        assert Values(typ=5.0).to_dict() == {"min": None, "typ": 5.0, "max": None}

    @pytest.mark.parametrize(
        ("corner", "expected"),
        [(Corner.MIN, 1.0), (Corner.TYP, 2.0), (Corner.MAX, 3.0)],
    )
    def test_at(self, corner, expected):
        assert Values(min=1.0, typ=2.0, max=3.0).at(corner) == expected

    def test_frozen(self):
        v = Values(min=1.0)
        with pytest.raises(AttributeError):
            v.min = 2.0  # type: ignore[misc]


_LIMITED = DelayValues(
    rvalues=(_v(1), Values(typ=2)),
    limits=(PulseLimits(reject=_v(0.5), error=Values(max=Decimal("0.80"))), None),
)


_VALUE_OBJECTS = [
    Timescale(value=10, unit=TimeUnit.PS),
    Values(min=0.1, typ=None, max=Decimal("0.30")),
    PulseLimits(reject=_v(0.5)),
    _LIMITED,
]


class TestValueClasses:
    @pytest.mark.parametrize(
        ("value", "text"),
        [
            (_VALUE_OBJECTS[0], "Timescale(value=10, unit=<TimeUnit.PS: 'ps'>)"),
            (
                _VALUE_OBJECTS[1],
                "Values(min=Decimal('0.1'), typ=None, max=Decimal('0.30'))",
            ),
            (
                _VALUE_OBJECTS[2],
                "PulseLimits(reject=Values(min=Decimal('0.5'), typ=Decimal('0.5'), "
                "max=Decimal('0.5')), error=None)",
            ),
            (
                DelayValues.of(Values(typ=1)),
                "DelayValues(rvalues=(Values(min=None, typ=Decimal('1'), max=None),),"
                " limits=None)",
            ),
        ],
    )
    def test_repr_matches_the_dataclass_form(self, value, text):
        assert repr(value) == text

    @pytest.mark.parametrize("value", _VALUE_OBJECTS)
    @pytest.mark.parametrize(
        "clone",
        [pickle.dumps, copy.copy, copy.deepcopy],
        ids=["pickle", "copy", "deepcopy"],
    )
    def test_copies_equal_the_original(self, value, clone):
        copied = clone(value)
        restored = pickle.loads(copied) if isinstance(copied, bytes) else copied
        assert restored == value
        assert hash(restored) == hash(value)

    @pytest.mark.parametrize(
        ("value", "changes", "expected"),
        [
            (
                _VALUE_OBJECTS[0],
                {"unit": TimeUnit.NS},
                Timescale(value=10, unit=TimeUnit.NS),
            ),
            (_VALUE_OBJECTS[1], {"min": None}, Values(max=Decimal("0.30"))),
            (_VALUE_OBJECTS[1], {"typ": 2}, Values(0.1, 2, Decimal("0.30"))),
            (
                _VALUE_OBJECTS[2],
                {"error": _v(1)},
                PulseLimits(reject=_v(0.5), error=_v(1)),
            ),
            (
                _LIMITED,
                {"limits": None},
                DelayValues(rvalues=(_v(1), Values(typ=2))),
            ),
        ],
    )
    def test_replace_sets_only_the_given_fields(self, value, changes, expected):
        assert value.replace(**changes) == expected

    @pytest.mark.parametrize(
        ("value", "fields"),
        [
            (_VALUE_OBJECTS[0], (10, TimeUnit.PS)),
            (_VALUE_OBJECTS[1], (Decimal("0.1"), None, Decimal("0.30"))),
            (_VALUE_OBJECTS[2], (_v(0.5), None)),
            (_LIMITED, (_LIMITED.rvalues, _LIMITED.limits)),
        ],
    )
    def test_positional_pattern_reads_the_fields_in_order(self, value, fields):
        match value:
            case Timescale(a, b) | PulseLimits(a, b) | DelayValues(a, b):
                assert (a, b) == fields
            case Values(a, b, c):
                assert (a, b, c) == fields
            case _:
                pytest.fail(f"no class pattern matched {value!r}")

    @pytest.mark.parametrize(
        ("delay", "matched"),
        [
            (DelayValues.of(_v(1), _v(2)), True),
            (DelayValues.of(_v(1)), False),
            (_LIMITED, False),
        ],
        ids=["two-rvalues", "one-rvalue", "limited"],
    )
    def test_keyword_pattern_on_rvalues_tuple(self, delay, matched):
        match delay:
            case DelayValues(rvalues=(fast, slow), limits=None):
                assert (fast, slow) == (_v(1), _v(2))
                assert matched
            case _:
                assert not matched

    @pytest.mark.parametrize("value", [float("nan"), float("inf"), Decimal("NaN")])
    @pytest.mark.parametrize(
        "build",
        [lambda v: Values(min=v), lambda v: Values(1, 2, 3).map(lambda _: v)],
        ids=["construct", "map"],
    )
    def test_a_non_finite_number_is_rejected(self, value, build):
        with pytest.raises(SDFModelError, match="finite"):
            build(value)


_ARC_KEY = ArcKey(
    type=EntryType.SETUP,
    pins=(PortSpec("A", EdgeType.POSEDGE), TimingPortSpec("D", cond=Cond("EN"))),
    cond=CondElse(),
    mode=None,
)


_MODEL_OBJECTS = [
    Cond("A&B", name="n"),
    CondElse(),
    PortSpec("A", EdgeType.POSEDGE),
    TimingPortSpec("D", cond=Cond("EN")),
    Retain(_LIMITED),
    _ARC_KEY,
    ConstraintPath(start="a", end="b"),
    WaveformEdge(EdgeType.NEGEDGE, (Decimal("4.5"), 5)),
    SDFHeader(design="d", divider=Divider.SLASH, timescale=Timescale(10, TimeUnit.PS)),
]


class TestModelClasses:
    @pytest.mark.parametrize(
        ("model", "text"),
        [
            (PortSpec("a\\.b"), "PortSpec(port='a\\\\.b', edge=None)"),
            (
                _ARC_KEY,
                "ArcKey(type=<EntryType.SETUP: 'setup'>, pins=(PortSpec(port='A', "
                "edge=<EdgeType.POSEDGE: 'posedge'>), TimingPortSpec(port='D', "
                "edge=None, cond=Cond(equation='EN', name=None))), cond=CondElse(), "
                "mode=None, scond=None, ccond=None, name=None)",
            ),
        ],
    )
    def test_repr_matches_the_dataclass_form(self, model, text):
        assert repr(model) == text

    @pytest.mark.parametrize("model", _MODEL_OBJECTS, ids=lambda m: type(m).__name__)
    @pytest.mark.parametrize(
        "clone",
        [pickle.dumps, copy.copy, copy.deepcopy],
        ids=["pickle", "copy", "deepcopy"],
    )
    def test_copies_equal_the_original(self, model, clone):
        copied = clone(model)
        restored = pickle.loads(copied) if isinstance(copied, bytes) else copied
        assert restored == model
        assert hash(restored) == hash(model)

    @pytest.mark.parametrize(
        ("model", "changes", "expected"),
        [
            (
                PortSpec("A"),
                {"edge": EdgeType.NEGEDGE},
                PortSpec("A", EdgeType.NEGEDGE),
            ),
            (
                _ARC_KEY,
                {"pins": (), "name": "n"},
                ArcKey(EntryType.SETUP, (), CondElse(), None, name="n"),
            ),
        ],
    )
    def test_replace_sets_only_the_given_fields(self, model, changes, expected):
        assert model.replace(**changes) == expected

    @pytest.mark.parametrize("model", _MODEL_OBJECTS, ids=lambda m: type(m).__name__)
    def test_replace_rejects_an_unknown_field(self, model):
        with pytest.raises(TypeError, match="unknown_field"):
            model.replace(unknown_field=1)

    def test_positional_pattern_reads_the_fields_in_order(self):
        match TimingPortSpec("D", EdgeType.POSEDGE, Cond("EN")):
            case TimingPortSpec(port, edge, Cond(equation)):
                assert (port, edge, equation) == ("D", EdgeType.POSEDGE, "EN")
            case _:
                pytest.fail("no class pattern matched")


class TestDelayValuesCount:
    @pytest.mark.parametrize("count", [1, 2, 3, 6, 12])
    def test_valid_counts(self, count):
        assert len(_delay(count).rvalues) == count

    @pytest.mark.parametrize("count", [0, 4, 5, 7, 11, 13])
    def test_invalid_counts_raise(self, count):
        with pytest.raises(ValueError, match="rvalues"):
            _delay(count)

    @pytest.mark.parametrize(
        ("count", "padded"), [(1, 1), (3, 3), (4, 6), (5, 6), (7, 12), (11, 12)]
    )
    def test_padded_fills_trailing_empty_rvalues(self, count, padded):
        given = tuple(_v(i + 1) for i in range(count))
        delay = DelayValues.padded(given, (PulseLimits(reject=_v(0)),) * count)
        assert delay.rvalues == given + (Values(),) * (padded - count)
        assert delay.limits is not None
        assert delay.limits[count:] == (None,) * (padded - count)

    @pytest.mark.parametrize("count", [0, 13])
    def test_padded_rejects_counts_it_cannot_fill(self, count):
        with pytest.raises(ValueError, match="rvalues"):
            DelayValues.padded(tuple(_v(i) for i in range(count)))


# Expected rvalue position (1-based) per transition for each count, per
# IEEE 1497: 2 values are rise, fall; 3 add turn-off; 6 and 12 list
# the transitions in order.
_TRANSITION_TABLE: dict[int, dict[Transition, int]] = {
    1: dict.fromkeys(list(Transition)[:6], 1),
    2: {
        Transition.T01: 1,
        Transition.T10: 2,
        Transition.T0Z: 1,
        Transition.TZ1: 1,
        Transition.T1Z: 2,
        Transition.TZ0: 2,
    },
    3: {
        Transition.T01: 1,
        Transition.T10: 2,
        Transition.T0Z: 3,
        Transition.TZ1: 1,
        Transition.T1Z: 3,
        Transition.TZ0: 2,
    },
    6: {t: i + 1 for i, t in enumerate(list(Transition)[:6])},
    12: {t: i + 1 for i, t in enumerate(Transition)},
}


class TestForTransition:
    @pytest.mark.parametrize(
        ("count", "transition", "position"),
        [
            (count, transition, position)
            for count, table in _TRANSITION_TABLE.items()
            for transition, position in table.items()
        ],
    )
    def test_expansion(self, count, transition, position):
        assert _delay(count).for_transition(transition) == _v(position)

    @pytest.mark.parametrize("count", [1, 2, 3, 6])
    @pytest.mark.parametrize(
        "transition",
        [Transition.T0X, Transition.TX1, Transition.TXZ, Transition.TZX],
    )
    def test_x_transition_needs_twelve(self, count, transition):
        with pytest.raises(ValueError, match="12 rvalues"):
            _delay(count).for_transition(transition)


class TestScalar:
    @pytest.mark.parametrize(
        ("edge", "expected"),
        [
            (EdgeSelect.RISE, 1.0),
            (EdgeSelect.FALL, 2.0),
            (EdgeSelect.WORST, 3.0),
            (EdgeSelect.BEST, 1.0),
        ],
    )
    def test_edge_selection(self, edge, expected):
        assert _delay(3).scalar(corner=Corner.MAX, edge=edge) == expected

    @pytest.mark.parametrize(
        ("delay", "corner", "edge"),
        [
            (DelayValues.of(Values()), Corner.MAX, EdgeSelect.WORST),
            (DelayValues.of(Values(min=1.0)), Corner.MAX, EdgeSelect.WORST),
            (DelayValues.of(Values(max=1.0), Values()), Corner.MAX, EdgeSelect.FALL),
            (DelayValues.of(Values(max=1.0)), Corner.TYP, EdgeSelect.BEST),
        ],
    )
    def test_missing_value_raises(self, delay, corner, edge):
        with pytest.raises(MissingDelayError):
            delay.scalar(corner=corner, edge=edge)

    def test_missing_delay_error_is_value_error(self):
        assert issubclass(MissingDelayError, ValueError)


_PIN_A = PortSpec("A")
_PIN_Y = PortSpec("Y")
_POS_CLK = TimingPortSpec("CLK", edge=EdgeType.POSEDGE)
_PATH_AB = ConstraintPath(start="a", end="b")
_DATA_EN = TimingPortSpec("D", cond=Cond("EN == 1'b1", name="en"))

_ENTRIES: list[Entry] = [
    Iopath(
        input=PortSpec("A", edge=EdgeType.POSEDGE),
        output=_PIN_Y,
        mode=DelayMode.ABSOLUTE,
        delay=_delay(2),
        cond=Cond("B == 1'b0"),
    ),
    Iopath(
        input=_PIN_A,
        output=_PIN_Y,
        mode=DelayMode.INCREMENT,
        delay=_delay(6),
        cond=CondElse(),
    ),
    Port(port=_PIN_A, mode=DelayMode.ABSOLUTE, delay=_delay(1)),
    Interconnect(
        source=PortSpec("u1.Y"),
        load=PortSpec("u2.A"),
        mode=DelayMode.ABSOLUTE,
        delay=_delay(3),
    ),
    Device(output=None, mode=DelayMode.ABSOLUTE, delay=_delay(12)),
    Iopath(
        input=_PIN_A,
        output=_PIN_Y,
        mode=DelayMode.ABSOLUTE,
        delay=_delay(1),
        retain=(Retain(_delay(2)),),
    ),
    NetDelay(net="n1", mode=DelayMode.INCREMENT, delay=_delay(1)),
    PathPulse(path=("A", "Y"), reject=_v(1), error=_v(2)),
    PathPulsePercent(path=None, reject=_v(10)),
    Setup(data=_DATA_EN, reference=_POS_CLK, limit=_v(1)),
    SetupHold(data=_DATA_EN, reference=_POS_CLK, setup=_v(1), hold=_v(2)),
    Width(port=_POS_CLK, limit=Values(min=1.0, max=2.0)),
    Hold(data=_DATA_EN, reference=_POS_CLK, limit=_v(-1)),
    Recrem(
        data=TimingPortSpec("RST"),
        reference=_POS_CLK,
        recovery=_v(1),
        removal=_v(2),
        scond=Cond("EN"),
    ),
    Skew(stamp=_POS_CLK, check=_DATA_EN, limit=_v(1)),
    BidirectSkew(
        first=_POS_CLK, second=_DATA_EN, first_limit=_v(1), second_limit=_v(2)
    ),
    NoChange(control=_POS_CLK, data=_DATA_EN, setup=_v(1), hold=_v(2)),
    Period(port=_POS_CLK, limit=_v(4)),
    PathConstraint(ports=("a.Y", "b.A"), rise=_v(1), fall=_v(2)),
    Label(name="tpd", mode=DelayMode.INCREMENT, delay=_delay(2)),
    SumConstraint(paths=(_PATH_AB, _PATH_AB), rise=_v(-1)),
    DiffConstraint(paths=(_PATH_AB, _PATH_AB), rise=_v(1), fall=_v(2)),
    PeriodConstraint(port="clk", limit=_v(1), exception=("u1", "")),
    SkewConstraint(port=_PIN_A, limit=_v(1)),
    Arrival(
        port="a",
        earliest_rise=_v(1),
        latest_rise=_v(2),
        earliest_fall=_v(1),
        latest_fall=_v(2),
        reference=PortSpec("clk", EdgeType.POSEDGE),
    ),
    Departure(
        port="y",
        earliest_rise=_v(1),
        latest_rise=_v(2),
        earliest_fall=_v(1),
        latest_fall=_v(2),
    ),
    Slack(
        port="a",
        rise_setup=_v(1),
        fall_setup=_v(1),
        rise_hold=_v(-1),
        fall_hold=_v(1),
        period=10,
    ),
    Waveform(
        port="clk",
        period=10,
        edges=(
            WaveformEdge(EdgeType.POSEDGE, (0,)),
            WaveformEdge(EdgeType.NEGEDGE, (5,)),
        ),
    ),
]


class TestEntries:
    @pytest.mark.parametrize("entry", _ENTRIES, ids=lambda e: str(e.type))
    def test_dict_round_trip(self, entry):
        assert entry_from_dict(entry_to_dict(entry)) == entry

    @pytest.mark.parametrize(
        ("change", "error"),
        [
            pytest.param({"limit": None}, TypeError, id="value-of-another-kind"),
            pytest.param({"limit": {"max": 1}}, ValueError, id="value-without-a-key"),
            pytest.param(
                {"limit": {"min": 1, "typ": 1, "max": 1, "avg": 1}},
                ValueError,
                id="value-with-an-unknown-key",
            ),
            pytest.param({"type": "bogus"}, ValueError, id="unknown-type"),
        ],
    )
    def test_from_dict_rejects_a_malformed_field(self, change, error):
        data = entry_to_dict(Width(port=TimingPortSpec("clk"), limit=_v(1)))
        with pytest.raises(error):
            entry_from_dict({**data, **change})

    @pytest.mark.parametrize("entry", _ENTRIES, ids=lambda e: str(e.type))
    def test_from_dict_needs_every_field(self, entry):
        data = entry_to_dict(entry)
        for name in data:
            with pytest.raises(KeyError, match=name):
                entry_from_dict({k: v for k, v in data.items() if k != name})

    @pytest.mark.parametrize("entry", _ENTRIES, ids=lambda e: str(e.type))
    @pytest.mark.parametrize(
        "clone",
        [pickle.dumps, copy.copy, copy.deepcopy],
        ids=["pickle", "copy", "deepcopy"],
    )
    def test_copies_equal_the_original(self, entry, clone):
        copied = clone(entry)
        restored = pickle.loads(copied) if isinstance(copied, bytes) else copied
        assert restored == entry
        assert hash(restored) == hash(entry)

    @pytest.mark.parametrize(
        ("entry", "changes"),
        [
            (PathPulse(path=None, reject=_v(1)), {"reject": _v(-1)}),
            (
                SetupHold(data=_DATA_EN, reference=_POS_CLK, setup=_v(1), hold=_v(1)),
                {"scond": Cond("S")},
            ),
            (
                NoChange(control=_POS_CLK, data=_DATA_EN, setup=_v(1), hold=_v(1)),
                {"control": _DATA_EN},
            ),
            (Width(port=_POS_CLK, limit=_v(1)), {"limit": _v(-1)}),
            (
                PathConstraint(ports=("a", "b"), rise=_v(1), fall=_v(1)),
                {"ports": ("a",)},
            ),
            (
                DiffConstraint(paths=(_PATH_AB, _PATH_AB), rise=_v(1)),
                {"paths": (_PATH_AB,) * 3},
            ),
            (
                Departure(
                    port="y",
                    earliest_rise=_v(1),
                    latest_rise=_v(1),
                    earliest_fall=_v(1),
                    latest_fall=_v(1),
                ),
                {"reference": _PIN_A},
            ),
            (
                Slack(
                    port="a",
                    rise_setup=_v(1),
                    fall_setup=_v(1),
                    rise_hold=_v(1),
                    fall_hold=_v(1),
                ),
                {"period": -1},
            ),
            (
                BidirectSkew(
                    first=_POS_CLK,
                    second=_DATA_EN,
                    first_limit=_v(1),
                    second_limit=_v(1),
                ),
                {"second_limit": _v(-1)},
            ),
        ],
        ids=lambda v: type(v).__name__,
    )
    def test_replace_runs_the_constructor_checks(self, entry, changes):
        with pytest.raises(SDFModelError, match="negative|needs|takes|must"):
            entry.replace(**changes)

    def test_key_separates_edges(self):
        rise = Iopath(
            input=PortSpec("CLK", edge=EdgeType.POSEDGE),
            output=_PIN_Y,
            mode=DelayMode.ABSOLUTE,
            delay=_delay(1),
        )
        fall = Iopath(
            input=PortSpec("CLK", edge=EdgeType.NEGEDGE),
            output=_PIN_Y,
            mode=DelayMode.ABSOLUTE,
            delay=_delay(1),
        )
        assert rise.key != fall.key

    def test_key_ignores_values(self):
        first = Setup(data=_DATA_EN, reference=_POS_CLK, limit=_v(1))
        second = Setup(data=_DATA_EN, reference=_POS_CLK, limit=_v(9))
        assert first.key == second.key

    def test_check_key_keeps_data_port_cond(self):
        entry = Setup(data=_DATA_EN, reference=_POS_CLK, limit=_v(1))
        assert entry.key == ArcKey(
            type=EntryType.SETUP, pins=(_DATA_EN, _POS_CLK), cond=None, mode=None
        )
        assert str(entry.key) == "SETUP (COND EN == 1'b1 D) (posedge CLK)"

    def test_key_separates_scond(self):
        data = TimingPortSpec("D")
        plain = SetupHold(data=data, reference=_POS_CLK, setup=_v(1), hold=_v(2))
        stamped = SetupHold(
            data=data,
            reference=_POS_CLK,
            setup=_v(1),
            hold=_v(2),
            scond=Cond(equation="EN"),
        )
        assert plain.key != stamped.key
        assert str(stamped.key) == "SETUPHOLD D (posedge CLK) SCOND(EN)"

    def test_entries_are_frozen(self):
        entry = Width(port=_POS_CLK, limit=_v(1))
        with pytest.raises(AttributeError):
            entry.limit = _v(2)  # type: ignore[misc]


class TestSDFFile:
    def test_cells_is_the_dict_callers_change_in_place(self):
        sdf = SDFFile()
        sdf.cells.setdefault("INV", {})["u1"] = [_ENTRIES[2]]
        assert sdf.cells is sdf.cells
        assert sdf == SDFFile(cells={"INV": {"u1": [_ENTRIES[2]]}})

    @pytest.mark.parametrize(
        "derive",
        [copy.copy, lambda f: f.replace(header=SDFHeader(design="d"))],
        ids=["copy", "replace"],
    )
    def test_shallow_copies_share_cells(self, derive):
        sdf = SDFFile(cells={"INV": {}})
        assert derive(sdf).cells is sdf.cells

    def test_deep_copies_equal_the_original(self):
        sdf = SDFFile(
            header=SDFHeader(design="d"), cells={"INV": {"u1": list(_ENTRIES)}}
        )
        for restored in (copy.deepcopy(sdf), pickle.loads(pickle.dumps(sdf))):
            assert restored == sdf
            assert restored.cells is not sdf.cells

    def test_is_unhashable(self):
        with pytest.raises(TypeError, match="unhashable"):
            hash(SDFFile())

    def test_to_dict_from_dict_round_trip(self):
        sdf = SDFFile(
            header=SDFHeader(sdfversion="3.0", timescale=Timescale.parse("1ps")),
            cells={"INV": {"inst1": list(_ENTRIES)}},
        )
        assert SDFFile.from_dict(sdf.to_dict()) == sdf

    def test_to_dict_layout(self):
        sdf = SDFFile(
            header=SDFHeader(sdfversion="2.1"),
            cells={"INV": {"inst1": [_ENTRIES[2]]}},
        )
        d = sdf.to_dict()
        assert d["header"] == {"sdfversion": "2.1"}
        assert d["cells"]["INV"]["inst1"][0]["type"] == "port"
