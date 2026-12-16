"""The Rust searches agree with path enumeration and with the NetworkX copy."""

import pickle
import random
from decimal import Decimal

import networkx as nx
import pytest
from conftest import DATA_DIR

from sdf_toolkit.analysis.paths import (
    critical_path,
    earliest_arrivals,
    fastest_path,
    latest_arrivals,
)
from sdf_toolkit.core.enums import Corner, EdgeSelect
from sdf_toolkit.core.pathgraph import TimingGraph, TimingLoopError
from sdf_toolkit.parser.parser import parse_sdf, parse_sdf_file


@pytest.fixture(scope="module")
def sky130() -> TimingGraph:
    return TimingGraph(
        parse_sdf_file(DATA_DIR / "sky130_lc_iobuf.sdf"), traverse_registers=False
    )


def _random_graph(seed: int) -> TimingGraph:
    rng = random.Random(seed)
    pins = [f"n{i}" for i in range(10)]
    arcs = " ".join(
        f"(INTERCONNECT {a} {b} ({rng.randint(0, 5)}) ({rng.randint(0, 5)}))"
        for i, a in enumerate(pins)
        for b in pins[i + 1 :]
        if rng.random() < 0.4
    )
    return TimingGraph(
        parse_sdf(
            '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "T") (INSTANCE)'
            f" (DELAY (ABSOLUTE (INTERCONNECT n0 n9 (9)) {arcs}))))"
        )
    )


@pytest.mark.parametrize("seed", range(10))
@pytest.mark.parametrize(
    ("analysis", "edge", "extreme"),
    [
        pytest.param(critical_path, EdgeSelect.WORST, max, id="critical-worst"),
        pytest.param(critical_path, EdgeSelect.RISE, max, id="critical-rise"),
        pytest.param(fastest_path, EdgeSelect.BEST, min, id="fastest-best"),
    ],
)
def test_extreme_path_is_the_extreme_of_every_path(
    seed: int, analysis, edge: EdgeSelect, extreme
) -> None:
    graph = _random_graph(seed)
    pins = sorted(graph.nodes())
    for source in pins:
        for sink in pins:
            scalars = [
                graph.compose_delay(path).scalar(corner=Corner.MAX, edge=edge)
                for path in graph.find_paths(source, sink)
            ]
            found = analysis(graph, source, sink, corner=Corner.MAX, edge=edge)
            assert (None if found is None else found.scalar) == (
                extreme(scalars) if scalars else None
            )


def test_arrival_order_is_topological(sky130: TimingGraph) -> None:
    seeds = dict.fromkeys(sorted(sky130.startpoints()), Decimal(0))
    arrivals = latest_arrivals(sky130, seeds)
    position = {pin: i for i, pin in enumerate(arrivals.order)}
    assert set(arrivals.times) <= set(position)
    assert all(position[arc.source] < position[arc.sink] for arc in sky130.edges())


def test_a_graph_from_arcs_is_searched_as_one_from_an_sdf(sky130: TimingGraph) -> None:
    graph = TimingGraph.from_arcs(
        sky130.edges(), divider=sky130.divider, pins=["lone", *sky130.graph]
    )
    seeds = dict.fromkeys(sorted(sky130.startpoints()), Decimal(0))
    assert latest_arrivals(graph, seeds).times == latest_arrivals(sky130, seeds).times
    assert latest_arrivals(graph, {"lone": Decimal(3)}).order == ("lone",)
    assert graph.register_inputs() == []


def test_a_graph_survives_a_pickle(sky130: TimingGraph) -> None:
    copied = pickle.loads(pickle.dumps(sky130))  # noqa: S301
    assert copied.edges() == sky130.edges()
    assert list(copied.graph) == list(sky130.graph)
    assert copied.register_inputs() == sky130.register_inputs()
    assert copied.startpoints() == sky130.startpoints()


@pytest.mark.parametrize("analysis", [latest_arrivals, earliest_arrivals])
def test_arrivals_survive_a_pickle(sky130: TimingGraph, analysis) -> None:
    arrivals = analysis(sky130, {p: Decimal("1.50") for p in sky130.startpoints()})
    copied = pickle.loads(pickle.dumps(arrivals))  # noqa: S301
    assert copied == arrivals
    assert [copied.path(p) for p in copied.times] == [
        arrivals.path(p) for p in arrivals.times
    ]


@pytest.mark.parametrize(
    ("source", "sink"), [("a", "c"), ("b", "c"), ("a", "b")], ids=str
)
def test_a_loop_in_the_cone_still_raises(source: str, sink: str) -> None:
    graph = TimingGraph(
        parse_sdf(
            '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "T") (INSTANCE)'
            " (DELAY (ABSOLUTE (INTERCONNECT a b (1)) (INTERCONNECT b a (1))"
            " (INTERCONNECT b c (1))))))"
        )
    )
    for _ in range(2):
        with pytest.raises(TimingLoopError) as info:
            critical_path(graph, source, sink)
        assert set(info.value.cycle) == {"a", "b"}


@pytest.mark.parametrize(
    "derive",
    [
        pytest.param(lambda g: g, id="built"),
        pytest.param(lambda g: g.within("Inst_A_IOBUF"), id="within"),
        pytest.param(lambda g: g.combinational(), id="combinational"),
    ],
)
def test_every_graph_is_frozen(sky130: TimingGraph, derive) -> None:
    graph = derive(sky130).graph
    assert nx.is_frozen(graph)
    with pytest.raises(nx.NetworkXError, match="Frozen"):
        graph.add_edge("x", "y")


@pytest.mark.parametrize("pin", ["NOPE", "ab", ""])
@pytest.mark.parametrize("arcs", [TimingGraph.successors, TimingGraph.predecessors])
def test_the_arcs_of_an_unknown_pin_raise(arcs, pin: str) -> None:
    graph = TimingGraph(
        parse_sdf(
            '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "T") (INSTANCE)'
            " (DELAY (ABSOLUTE (INTERCONNECT a b (1))))))"
        )
    )
    with pytest.raises(nx.NodeNotFound, match=f"Node '{pin}' not in graph"):
        arcs(graph, pin)
