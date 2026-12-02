"""How SDF entries become timing-graph arcs."""

from collections.abc import Callable, Mapping
from decimal import Decimal
from typing import cast

import pytest

from sdf_toolkit.analysis.paths import critical_path
from sdf_toolkit.core.builder import CellBuilder, SDFBuilder
from sdf_toolkit.core.delays import Cond, PortSpec, TimingPortSpec
from sdf_toolkit.core.enums import DelayMode, Divider, EdgeType, EntryType
from sdf_toolkit.core.pathgraph import (
    ARC_ATTR,
    ConditionalPinDelayError,
    IncrementWithoutBaseError,
    NetDelayError,
    NetlistMismatchError,
    TimingEdge,
    TimingGraph,
    TimingGraphError,
    UnplacedDeviceDelayError,
    WildcardInstanceError,
)
from sdf_toolkit.core.values import DelayValues, Values
from sdf_toolkit.io.yosys import NetIndex, NetlistError, YosysJson
from sdf_toolkit.parser.parser import parse_sdf

_A, _Y, _Z = PortSpec("A"), PortSpec("Y"), PortSpec("Z")
_ABS, _INC = DelayMode.ABSOLUTE, DelayMode.INCREMENT


def _d(value: float) -> DelayValues:
    return DelayValues.of(Values.uniform(value))


def _builder(divider: Divider = Divider.SLASH) -> SDFBuilder:
    return SDFBuilder().set_header(divider=divider)


def _delay(graph: TimingGraph, source: str, sink: str) -> Decimal:
    cp = critical_path(graph, source, sink)
    assert cp is not None
    assert cp.scalar is not None
    return cp.scalar


class TestInterconnectScope:
    @pytest.mark.parametrize("divider", list(Divider))
    def test_pins_are_scoped_to_the_cell_instance(self, divider: Divider) -> None:
        sep = str(divider)
        sdf = (
            _builder(divider)
            .add_cell("SUB", "u0")
            .add_interconnect(
                source=PortSpec(f"a{sep}Y"), load=PortSpec(f"b{sep}A"), delay=_d(1.0)
            )
            .build()
        )
        (edge,) = TimingGraph(sdf).edges()
        assert (edge.source, edge.sink) == (f"u0{sep}a{sep}Y", f"u0{sep}b{sep}A")

    def test_top_level_pins_stay_as_written(self) -> None:
        sdf = (
            _builder()
            .add_cell("TOP", "")
            .add_interconnect(source=PortSpec("a/Y"), load=PortSpec("b/A"), delay=_d(1))
            .build()
        )
        assert TimingGraph(sdf).nodes() == {"a/Y", "b/A"}

    @pytest.mark.parametrize(
        "add",
        [
            pytest.param(
                lambda c: c.add_iopath(input=_A, output=_Y, delay=_d(1)), id="iopath"
            ),
            pytest.param(
                lambda c: c.add_interconnect(source=_A, load=_Y, delay=_d(1)),
                id="interconnect",
            ),
            pytest.param(
                lambda c: c.add_setup(
                    data=TimingPortSpec("D"),
                    reference=TimingPortSpec("CLK"),
                    limit=Values.uniform(1),
                ),
                id="setup",
            ),
            pytest.param(lambda c: c.add_port(port=_A, delay=_d(1)), id="port"),
        ],
    )
    def test_wildcard_instance_raises(
        self, add: Callable[[CellBuilder], CellBuilder]
    ) -> None:
        sdf = add(_builder().add_cell("BUF", "*")).build()
        with pytest.raises(WildcardInstanceError, match=r"BUF.*INSTANCE \*"):
            TimingGraph(sdf)


class TestTopLevelIopath:
    def test_empty_instance_leaves_pins_unqualified(self) -> None:
        sdf = (
            _builder()
            .add_cell("TOP", "")
            .add_iopath(input=_A, output=_Y, delay=_d(2.0))
            .build()
        )
        assert _delay(TimingGraph(sdf), "A", "Y") == 2.0


def _wired_buffer(builder: SDFBuilder) -> CellBuilder:
    """``src/Y -> u/A`` (0.5) and ``u`` IOPATH ``A -> Y`` (1.0), open on ``u``."""
    builder.add_cell("TOP", "").add_interconnect(
        source=PortSpec("src/Y"), load=PortSpec("u/A"), delay=_d(0.5)
    )
    return builder.add_cell("BUF", "u").add_iopath(input=_A, output=_Y, delay=_d(1.0))


def _port(mode: DelayMode, value: float) -> Callable[[CellBuilder], CellBuilder]:
    return lambda c: c.add_port(port=_A, delay=_d(value), mode=mode)


def _device(
    mode: DelayMode, value: float, output: PortSpec | None = _Y
) -> Callable[[CellBuilder], CellBuilder]:
    return lambda c: c.add_device(output=output, delay=_d(value), mode=mode)


class TestPinDelays:
    """PORT acts on the 0.5 wire into ``u/A``, DEVICE on the 1.0 IOPATH."""

    @pytest.mark.parametrize(
        ("adds", "expected"),
        [
            pytest.param([], 1.5, id="none"),
            pytest.param([_port(_ABS, 0.25)], 1.25, id="port-absolute"),
            pytest.param([_port(_INC, 0.25)], 1.75, id="port-increment"),
            pytest.param(
                [_port(_ABS, 0.25), _port(_INC, 0.5)],
                1.75,
                id="port-absolute-increment",
            ),
            pytest.param(
                [_port(_INC, 0.5), _port(_ABS, 0.25)], 1.25, id="port-later-absolute"
            ),
            pytest.param(
                [_port(_ABS, 0.25), _port(_ABS, 0.75)], 1.75, id="port-two-absolutes"
            ),
            pytest.param([_device(_ABS, 0.125)], 0.625, id="device-absolute"),
            pytest.param([_device(_INC, 0.125)], 1.625, id="device-increment"),
            pytest.param(
                [_device(_ABS, 0.125, output=None)], 0.625, id="device-all-outputs"
            ),
            pytest.param(
                [_device(_ABS, 0.25), _device(_INC, 0.5)],
                1.25,
                id="device-absolute-increment",
            ),
        ],
    )
    def test_pin_delay_sets_or_adds_in_file_order(
        self, adds: list[Callable[[CellBuilder], CellBuilder]], expected: float
    ) -> None:
        cell = _wired_buffer(_builder())
        for add in adds:
            add(cell)
        assert _delay(TimingGraph(cell.build()), "src/Y", "u/Y") == expected

    def test_later_interconnect_replaces_an_earlier_port(self) -> None:
        builder = _builder()
        builder.add_cell("BUF", "u").add_iopath(input=_A, output=_Y, delay=_d(1.0))
        _port(_ABS, 0.25)(builder.add_cell("BUF", "u"))
        builder.add_cell("TOP", "").add_interconnect(
            source=PortSpec("src/Y"), load=PortSpec("u/A"), delay=_d(0.5)
        )
        assert _delay(TimingGraph(builder.build()), "src/Y", "u/Y") == 1.5

    def test_later_iopath_replaces_an_earlier_device(self) -> None:
        sdf = (
            _builder()
            .add_cell("BUF", "u")
            .add_device(output=_Y, delay=_d(0.25))
            .add_iopath(input=_A, output=_Y, delay=_d(1.0))
            .build()
        )
        assert _delay(TimingGraph(sdf), "u/A", "u/Y") == 1.0

    @pytest.mark.parametrize(
        "add",
        [
            pytest.param(
                lambda c: c.add_port(port=_A, delay=_d(0.25), cond=Cond("B")), id="port"
            ),
            pytest.param(
                lambda c: c.add_device(output=_Y, delay=_d(0.25), cond=Cond("B")),
                id="device",
            ),
        ],
    )
    def test_conditional_pin_delay_raises(
        self, add: Callable[[CellBuilder], CellBuilder]
    ) -> None:
        sdf = add(_wired_buffer(_builder())).build()
        with pytest.raises(ConditionalPinDelayError, match="COND"):
            TimingGraph(sdf)

    @pytest.mark.parametrize(
        ("mode", "expected"), [(_ABS, (0.5, 0.5)), (_INC, (1.5, 2.5))]
    )
    def test_device_without_output_covers_every_output(
        self, mode: DelayMode, expected: tuple[float, float]
    ) -> None:
        sdf = (
            _builder()
            .add_cell("DUAL", "u")
            .add_iopath(input=_A, output=_Y, delay=_d(1.0))
            .add_iopath(input=_A, output=_Z, delay=_d(2.0))
            .add_device(output=None, delay=_d(0.5), mode=mode)
            .build()
        )
        graph = TimingGraph(sdf)
        assert (_delay(graph, "u/A", "u/Y"), _delay(graph, "u/A", "u/Z")) == expected

    @pytest.mark.parametrize(
        "modes",
        [
            pytest.param([_ABS], id="absolute"),
            pytest.param([_ABS, _INC], id="absolute-increment"),
        ],
    )
    def test_port_on_an_undriven_pin_sits_before_the_path(
        self, modes: list[DelayMode]
    ) -> None:
        cell = _builder().add_cell("BUF", "u")
        for mode in modes:
            _port(mode, 0.25)(cell)
        cell.add_iopath(input=_A, output=_Y, delay=_d(1.0))
        assert _delay(TimingGraph(cell.build()), "u/A", "u/Y") == 1.0

    @pytest.mark.parametrize(
        ("add", "named"),
        [
            pytest.param(_port(_INC, 0.25), "PORT 'u/A'", id="port"),
            pytest.param(_device(_INC, 0.25), "DEVICE", id="device"),
        ],
    )
    def test_increment_before_any_arc_raises(
        self, add: Callable[[CellBuilder], CellBuilder], named: str
    ) -> None:
        cell = add(_builder().add_cell("BUF", "u"))
        cell.add_iopath(input=_A, output=_Y, delay=_d(1.0))
        with pytest.raises(IncrementWithoutBaseError, match=named):
            TimingGraph(cell.build())

    @pytest.mark.parametrize(
        ("output", "named"),
        [pytest.param(_Y, "'u/Y'", id="output"), pytest.param(None, "'u'", id="all")],
    )
    def test_device_without_iopath_raises(
        self, output: PortSpec | None, named: str
    ) -> None:
        sdf = _builder().add_cell("LUT", "u").add_device(output=output, delay=_d(1))
        with pytest.raises(UnplacedDeviceDelayError, match=named):
            TimingGraph(sdf.build())


_KINDS: dict[str, Callable[[CellBuilder, DelayMode, float], CellBuilder]] = {
    "iopath": lambda c, mode, v: c.add_iopath(
        input=_A, output=_Y, delay=_d(v), mode=mode
    ),
    "interconnect": lambda c, mode, v: c.add_interconnect(
        source=PortSpec("src/Y"), load=PortSpec("u/A"), delay=_d(v), mode=mode
    ),
    "port": lambda c, mode, v: c.add_port(port=_A, delay=_d(v), mode=mode),
}


def _increment_graph(kind: str, modes: list[tuple[DelayMode, float]]) -> TimingGraph:
    """The wired buffer with the *kind* arc built from *modes* entries in order."""
    builder = _builder()
    if kind != "interconnect":
        builder.add_cell("TOP", "").add_interconnect(
            source=PortSpec("src/Y"), load=PortSpec("u/A"), delay=_d(0.5)
        )
    if kind != "iopath":
        builder.add_cell("BUF", "u").add_iopath(input=_A, output=_Y, delay=_d(1.0))
    cell = (
        builder.add_cell("TOP", "")
        if kind == "interconnect"
        else builder.add_cell("BUF", "u")
    )
    for mode, value in modes:
        _KINDS[kind](cell, mode, value)
    return TimingGraph(builder.build())


class TestIncrement:
    @pytest.mark.parametrize(
        ("kind", "base_path"),
        [("iopath", 0.5), ("interconnect", 1.0), ("port", 1.0)],
    )
    @pytest.mark.parametrize(
        ("modes", "added"),
        [
            pytest.param([(_ABS, 2.0)], 2.0, id="absolute"),
            pytest.param([(_ABS, 2.0), (_INC, 0.25)], 2.25, id="increment"),
            pytest.param(
                [(_ABS, 2.0), (_INC, 0.25), (_INC, 0.5)], 2.75, id="two-increments"
            ),
            pytest.param([(_ABS, 2.0), (_INC, -0.5)], 1.5, id="negative-increment"),
        ],
    )
    def test_increment_adds_to_the_absolute_base(
        self,
        kind: str,
        base_path: float,
        modes: list[tuple[DelayMode, float]],
        added: float,
    ) -> None:
        graph = _increment_graph(kind, modes)
        assert _delay(graph, "src/Y", "u/Y") == base_path + added

    @pytest.mark.parametrize("kind", ["iopath", "interconnect"])
    @pytest.mark.parametrize(
        "modes",
        [
            pytest.param([(_INC, 0.25)], id="no-base"),
            pytest.param([(_INC, 0.25), (_ABS, 2.0)], id="base-after"),
        ],
    )
    def test_increment_without_base_raises(
        self, kind: str, modes: list[tuple[DelayMode, float]]
    ) -> None:
        with pytest.raises(IncrementWithoutBaseError, match="INCREMENT"):
            _increment_graph(kind, modes)

    def test_increment_matches_on_condition(self) -> None:
        sdf = (
            _builder()
            .add_cell("BUF", "u")
            .add_iopath(input=_A, output=_Y, delay=_d(1.0), cond=Cond("B"))
            .add_iopath(input=_A, output=_Y, delay=_d(0.5), mode=_INC, cond=Cond("!B"))
            .build()
        )
        with pytest.raises(IncrementWithoutBaseError, match="COND"):
            TimingGraph(sdf)


class TestEdgeAttributes:
    def test_each_edge_stores_one_timing_edge(self) -> None:
        sdf = _wired_buffer(_builder()).build()
        graph = TimingGraph(sdf)
        for u, v, attrs in graph.graph.edges(data=True):
            assert set(attrs) == {ARC_ATTR}
            arc = attrs[ARC_ATTR]
            assert isinstance(arc, TimingEdge)
            assert (arc.source, arc.sink) == (u, v)

    @pytest.mark.parametrize(
        ("setup", "expected"),
        [
            pytest.param(Values.uniform(0.07), Decimal("0.07"), id="with-setup"),
            pytest.param(Values(), None, id="setup-omitted"),
        ],
    )
    def test_setuphold_edge_carries_setup_half(
        self, setup: Values, expected: Decimal | None
    ) -> None:
        sdf = (
            _builder()
            .add_cell("DFF", "ff")
            .add_setuphold(
                data=TimingPortSpec("D"),
                reference=TimingPortSpec("CLK"),
                setup=setup,
                hold=Values.uniform(-0.03),
            )
            .build()
        )
        graph = TimingGraph(sdf)
        (edge,) = graph.edges()
        assert edge.entry_type == EntryType.SETUPHOLD
        cp = critical_path(graph, "ff/D", "ff/CLK")
        assert (None if cp is None else cp.scalar) == expected


def _setup(cell: CellBuilder, data: TimingPortSpec, limit: float) -> None:
    cell.add_setup(
        data=data, reference=TimingPortSpec("CLK"), limit=Values.uniform(limit)
    )


def _setuphold(cell: CellBuilder, data: TimingPortSpec, limit: float) -> None:
    cell.add_setuphold(
        data=data,
        reference=TimingPortSpec("CLK"),
        setup=Values.uniform(limit),
        hold=Values.uniform(0.0),
    )


class TestRegisterArcs:
    @pytest.mark.parametrize("add", [_setup, _setuphold], ids=["setup", "setuphold"])
    @pytest.mark.parametrize(
        ("checks", "expected"),
        [
            pytest.param(
                [("ff", "D", 1.0), ("ff", "D", 2.0)],
                [("ff/D", 2.0)],
                id="repeat-later-wins",
            ),
            pytest.param(
                [("ff", "D", 2.0), ("ff", "D", 1.0)],
                [("ff/D", 1.0)],
                id="repeat-later-wins-when-smaller",
            ),
            pytest.param(
                [("ff0", "D", 1.0), ("ff1", "D", 2.0)],
                [("ff0/D", 1.0), ("ff1/D", 2.0)],
                id="two-instances",
            ),
            pytest.param(
                [("ff", "D", 1.0), ("ff", "posedge D", 2.0)],
                [("ff/D", 1.0), ("ff/D", 2.0)],
                id="edge-variant",
            ),
        ],
    )
    def test_repeated_check_collapses_later_wins(
        self,
        add: Callable[[CellBuilder, TimingPortSpec, float], None],
        checks: list[tuple[str, str, float]],
        expected: list[tuple[str, float]],
    ) -> None:
        builder = _builder()
        for instance, data, limit in checks:
            edge, _, port = data.rpartition(" ")
            spec = TimingPortSpec(port, edge=EdgeType(edge) if edge else None)
            add(builder.add_cell("DFF", instance), spec, limit)
        arcs = sorted(
            (arc.source, arc.delay.rvalues[0].max)
            for arc in TimingGraph(builder.build()).edges()
        )
        assert arcs == expected


def _buffer_sdf(extra: str) -> str:
    return (
        '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "BUF") (INSTANCE u) '
        f"(DELAY (ABSOLUTE (IOPATH A Y (1)))) {extra}))"
    )


class TestEntriesWithoutArcs:
    @pytest.mark.parametrize(
        "extra",
        [
            pytest.param("(DELAY (PATHPULSE A Y (0.1) (0.2)))", id="pathpulse"),
            pytest.param("(DELAY (PATHPULSEPERCENT (10)))", id="pathpulsepercent"),
            pytest.param(
                "(TIMINGCHECK (RECREM A (posedge Y) (1) (2) (SCOND A)))", id="recrem"
            ),
            pytest.param(
                "(TIMINGENV (ARRIVAL A (1) (2) (3) (4))"
                " (WAVEFORM A 10 (posedge 0) (negedge 5)))",
                id="timingenv",
            ),
            pytest.param("(LABEL (ABSOLUTE (tpd (1))))", id="label"),
        ],
    )
    def test_entry_leaves_the_arcs_unchanged(self, extra: str) -> None:
        base = TimingGraph(parse_sdf(_buffer_sdf("")))
        assert TimingGraph(parse_sdf(_buffer_sdf(extra))).edges() == base.edges()

    def test_netdelay_raises(self) -> None:
        sdf = parse_sdf(_buffer_sdf("(DELAY (ABSOLUTE (NETDELAY n1 (1))))"))
        with pytest.raises(NetDelayError, match="NETDELAY n1"):
            TimingGraph(sdf)


def _cell(cell_type: str, **connections: tuple[str, list[int | str]]) -> object:
    return {
        "hide_name": 0,
        "type": cell_type,
        "parameters": {},
        "attributes": {},
        "port_directions": {port: d for port, (d, _) in connections.items()},
        "connections": {port: bits for port, (_, bits) in connections.items()},
    }


def _module(
    ports: Mapping[str, object] | None = None, cells: Mapping[str, object] | None = None
) -> dict[str, object]:
    return {
        "attributes": {},
        "ports": ports or {},
        "cells": cells or {},
        "netnames": {},
    }


def _design(cells: dict[str, object], **ports: dict[str, object]) -> YosysJson:
    library = {
        "BUF": _module(
            {
                "A": {"direction": "input", "bits": [2]},
                "Y": {"direction": "output", "bits": [3]},
            }
        ),
        "INV_BA": _module(
            {
                "A": {"direction": "input", "bits": [2]},
                "Y": {"direction": "output", "bits": [3]},
            }
        ),
        "BUS": _module(
            {
                "P": {"direction": "input", "bits": [2, 3], "offset": 1},
                "Y": {"direction": "output", "bits": [4]},
            }
        ),
    }
    top = _module(ports, cells)
    return cast("YosysJson", {"creator": "test", "modules": {"top": top, **library}})


def _chain(load: str, load_type: str, load_input: str) -> YosysJson:
    """``u0.Y`` drives input *load_input* of the cell *load* on bit 3."""
    input_bits: list[int | str] = [3] if load_type == "BUF" else ["0", 3]
    return _design(
        {
            "u0": _cell("BUF", A=("input", [2]), Y=("output", [3])),
            load: _cell(
                load_type, **{load_input: ("input", input_bits)}, Y=("output", [4])
            ),
        }
    )


class TestNetArcs:
    @pytest.mark.parametrize(
        ("load", "load_type", "load_input", "instance", "pin"),
        [
            pytest.param("u1", "BUF", "A", "u1", "A", id="bare"),
            pytest.param("g[0].u1", "BUF", "A", r"g\[0\]\.u1", "A", id="escaped"),
            pytest.param("u1", "BUS", "P", "u1", "P[2]", id="declared-bus-index"),
        ],
    )
    def test_net_joins_driver_to_port_delayed_sink(
        self, load: str, load_type: str, load_input: str, instance: str, pin: str
    ) -> None:
        sdf = parse_sdf(
            "(DELAYFILE (DIVIDER /)"
            ' (CELL (CELLTYPE "BUF") (INSTANCE u0) (DELAY (ABSOLUTE (IOPATH A Y (1)))))'
            f' (CELL (CELLTYPE "{load_type}") (INSTANCE {instance})'
            f" (DELAY (ABSOLUTE (PORT {pin} (2)) (IOPATH {pin} Y (3))))))"
        )
        nets = NetIndex.of(_chain(load, load_type, load_input), top="top")
        assert _delay(TimingGraph(sdf, nets=nets), "u0/A", f"{instance}/Y") == 6

    def test_interconnect_replaces_the_net_arc(self) -> None:
        sdf = parse_sdf(
            "(DELAYFILE (DIVIDER /)"
            ' (CELL (CELLTYPE "top") (INSTANCE)'
            " (DELAY (ABSOLUTE (INTERCONNECT u0/Y u1/A (5))))))"
        )
        nets = NetIndex.of(_chain("u1", "BUF", "A"), top="top")
        arcs = [
            (e.source, e.sink, e.delay.rvalues[0].max)
            for e in TimingGraph(sdf, nets=nets).edges()
        ]
        assert arcs == [("u0/Y", "u1/A", Decimal(5))]

    def test_module_input_bit_drives_its_sinks(self) -> None:
        design = _design(
            {"u0": _cell("BUF", A=("input", [9]), Y=("output", [3]))},
            d={"direction": "input", "bits": [8, 9]},
            q={"direction": "output", "bits": [3]},
        )
        sdf = parse_sdf('(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "BUF") (INSTANCE u0)))')
        graph = TimingGraph(sdf, nets=NetIndex.of(design, top="top"))
        assert {(e.source, e.sink) for e in graph.edges()} == {
            ("d[1]", "u0/A"),
            ("u0/Y", "q"),
        }

    @pytest.mark.parametrize(
        ("zero_delay_cells", "delay"),
        [
            pytest.param(frozenset({"INV_BA"}), Decimal(4), id="listed"),
            pytest.param(frozenset(), None, id="unlisted"),
        ],
    )
    def test_zero_delay_cell_passes_inputs_to_outputs(
        self, zero_delay_cells: frozenset[str], delay: Decimal | None
    ) -> None:
        design = _design(
            {
                "u0": _cell("BUF", A=("input", [2]), Y=("output", [3])),
                "inv": _cell("INV_BA", A=("input", [3]), Y=("output", [4])),
                "u2": _cell("BUF", A=("input", [4]), Y=("output", [5])),
            }
        )
        sdf = parse_sdf(
            "(DELAYFILE (DIVIDER /)"
            ' (CELL (CELLTYPE "BUF") (INSTANCE u0) (DELAY (ABSOLUTE (IOPATH A Y (1)))))'
            ' (CELL (CELLTYPE "BUF") (INSTANCE u2) (DELAY (ABSOLUTE (IOPATH A Y (3)))))'
            ")"
        )
        graph = TimingGraph(
            sdf,
            nets=NetIndex.of(design, top="top"),
            zero_delay_cells=zero_delay_cells,
        )
        path = critical_path(graph, "u0/A", "u2/Y")
        assert (None if path is None else path.scalar) == delay

    @pytest.mark.parametrize(
        ("with_nets", "error"),
        [
            pytest.param(True, NetlistMismatchError, id="type-not-in-netlist"),
            pytest.param(False, TimingGraphError, id="no-nets"),
        ],
    )
    def test_zero_delay_cell_misuse_raises(
        self, with_nets: bool, error: type[Exception]
    ) -> None:
        sdf = parse_sdf("(DELAYFILE (DIVIDER /))")
        nets = NetIndex.of(_chain("u1", "BUF", "A"), top="top") if with_nets else None
        with pytest.raises(error, match="INV_BA"):
            TimingGraph(sdf, nets=nets, zero_delay_cells=frozenset({"INV_BA"}))

    def test_sdf_instance_outside_the_netlist_raises(self) -> None:
        sdf = parse_sdf('(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "BUF") (INSTANCE v9)))')
        nets = NetIndex.of(_chain("u1", "BUF", "A"), top="top")
        with pytest.raises(NetlistMismatchError, match="v9"):
            TimingGraph(sdf, nets=nets)

    @pytest.mark.parametrize(
        ("cells", "match"),
        [
            pytest.param(
                {
                    "u0": _cell("BUF", Y=("output", [3])),
                    "u1": _cell("BUF", Y=("output", [3])),
                },
                "driven by both",
                id="two-drivers",
            ),
            pytest.param(
                {
                    "u0": {
                        **cast("dict[str, object]", _cell("BUF")),
                        "connections": {"A": [2]},
                    }
                },
                "no direction for port A",
                id="no-direction",
            ),
            pytest.param(
                {"u0": _cell("BUF", A=("inout", [2]))}, "is inout", id="inout"
            ),
            pytest.param(
                {"u0": _cell("MYSTERY", A=("input", [2]))},
                "Cell type MYSTERY has no module",
                id="unknown-cell-type",
            ),
        ],
    )
    def test_malformed_netlist_raises(
        self, cells: dict[str, object], match: str
    ) -> None:
        with pytest.raises(NetlistError, match=match):
            NetIndex.of(_design(cells), top="top")
