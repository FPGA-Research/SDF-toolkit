"""Timing graph of an SDF file and the longest-path searches over it.

Nodes are pins named by instance path, the file's divider and port.  Each
IOPATH, INTERCONNECT and (with ``traverse_registers``) setup check becomes one
arc of a directed multigraph that Rust holds and searches.
{attr}`TimingGraph.graph` gives a ``networkx.MultiDiGraph`` copy with each
arc's {class}`TimingEdge` under {data}`ARC_ATTR`.  INTERCONNECT ports are
scoped to the enclosing cell's instance as IEEE 1497 defines, so an
interconnect from ``a/Y`` to ``b/A`` inside instance ``u0`` joins ``u0/a/Y`` to
``u0/b/A``.  ``(INSTANCE *)`` names no concrete pins and is rejected.

Delay entries apply in the order {attr}`SDFFile.cells` holds them, with
ABSOLUTE and INCREMENT meaning what IEEE 1497 gives them.  That order is file
order within one cell instance, but the parser groups cells by cell type, so
across cell types it follows the first block of each type.  An IOPATH or
INTERCONNECT arc is identified by its {class}`ArcKey` over qualified pins
without the mode.  An ABSOLUTE entry sets the arc's delay, replacing any
earlier one, and an INCREMENT adds to the delay the arc holds at that point.
A setup check arc has the {class}`ArcKey` of its check over qualified pins,
and a later check with the same key replaces the earlier one.  Arcs with
different keys, such as edge or COND variants, stay parallel.

A PORT entry acts on every INTERCONNECT arc entering its pin and a DEVICE
entry on every IOPATH arc into its output, or every IOPATH arc of the
instance when the DEVICE names no output.  ABSOLUTE replaces the delay of
those arcs and INCREMENT adds to it, on the arcs that exist when the entry
applies; a later ABSOLUTE INTERCONNECT or IOPATH entry replaces the result
again.  A PORT on a pin that no INTERCONNECT enters sits before every path
that starts at that pin, so it changes no path.  A DEVICE with no IOPATH arc
raises, since SDF does not name the cell inputs it times, and a PORT or DEVICE
under COND raises, since IEEE 1497 conditions only IOPATH delays.

Given the {class}`~sdf_toolkit.io.yosys.NetIndex` of the netlist the SDF times,
each net adds a zero-delay INTERCONNECT arc from its driver to each sink before
any entry applies.  An SDF that writes its routing as PORT delays alone, such
as a Libero one, then joins its cells into paths.

The path analysis over this graph, such as
{func}`~sdf_toolkit.analysis.paths.critical_path`, lives in
{mod}`sdf_toolkit.analysis.paths`.  {meth}`TimingGraph.from_arcs` gives arcs
that come from elsewhere than an SDF file to the same analysis.

{meth}`TimingGraph.startpoints` and {meth}`TimingGraph.endpoints` add the
clock and data pins of every register, a cell with a SETUP or SETUPHOLD check,
to the pins no arc enters or leaves.  A register clock pin launches a path and
its data pin captures one whether or not ``traverse_registers`` adds the arc
between them, so register feedback leaves the default ends of
{func}`~sdf_toolkit.analysis.paths.batch_endpoint_analysis` non-empty.

{meth}`TimingGraph.find_paths` enumerates every simple path, loops included.

A register is an instance with a SETUP, HOLD or SETUPHOLD check, and every
pin such a check names is a pin of the graph.
{meth}`TimingGraph.register_inputs` lists each register data pin with its
clock pin and the limits of all its checks, {meth}`TimingGraph.combinational`
drops the arcs that cross a register, and
{meth}`TimingGraph.register_input_timing` turns the worst check into the
setup and hold requirement at a pin that feeds the register.

The structural searches, {meth}`TimingGraph.within`,
{meth}`TimingGraph.nearest_path` and {meth}`TimingGraph.convergence_pin`,
break ties by the order the graph holds its pins and arcs, which follows the
entries, or by pin name, never by the order of a Python set, so their results
do not depend on ``PYTHONHASHSEED``.
"""

import copy
import functools
import operator
from collections.abc import Callable, Iterable, Iterator
from dataclasses import dataclass
from decimal import Decimal
from typing import Self

import networkx as nx

from sdf_toolkit import _native
from sdf_toolkit.core.enums import Corner, Divider, EntryType
from sdf_toolkit.core.identifiers import sdf_escape, sdf_unescape, split_path
from sdf_toolkit.core.sdffile import SDFFile
from sdf_toolkit.core.values import (
    DelayValues,
    Values,
)
from sdf_toolkit.errors import SDFToolkitError
from sdf_toolkit.io.yosys import CellPin, ModulePin, NetIndex, NetPin

ARC_ATTR = "arc"
"""Edge attribute of the backing graph that holds each arc's {class}`TimingEdge`."""


class TimingGraphError(SDFToolkitError, ValueError):
    """The SDF data cannot form a timing graph, or the graph cannot be analysed."""


class WildcardInstanceError(TimingGraphError):
    """A cell uses ``(INSTANCE *)``, which names no concrete pins."""


class IncrementWithoutBaseError(TimingGraphError):
    """An INCREMENT delay has no earlier delay for its arc to add to."""


class UnplacedDeviceDelayError(TimingGraphError):
    """A DEVICE delay has no IOPATH arc to apply to."""


class ConditionalPinDelayError(TimingGraphError):
    """A PORT or DEVICE delay carries a COND, which IEEE 1497 gives only IOPATH."""


class NetDelayError(TimingGraphError):
    """A NETDELAY names a net, and the graph has no net to find its loads by."""


class NetlistMismatchError(TimingGraphError):
    """An SDF instance names no cell of the netlist that supplies the nets."""


class TimingLoopError(TimingGraphError):
    """A longest-path search met a loop, which it does not support.

    Attributes
    ----------
    cycle : tuple[str, ...]
        The pins of one cycle, in arc order.
    source : str | None
        The source of the search, or None when the whole graph has no
        startpoint or no endpoint.
    sink : str | None
        The sink of the search, or None as for *source*.
    """

    def __init__(
        self,
        cycle: tuple[str, ...],
        *,
        source: str | None = None,
        sink: str | None = None,
        seeds: int | None = None,
    ) -> None:
        self.cycle = cycle
        self.source = source
        self.sink = sink
        loop = " -> ".join((*cycle, cycle[0]))
        if seeds is not None:
            where = f"the paths from the {seeds} seed pins pass through it"
        elif source is None:
            where = (
                "every pin of the timing graph lies on or after it, so the graph "
                "has no startpoint or no endpoint"
            )
        else:
            where = f"the paths from {source} to {sink} pass through it"
        super().__init__(
            f"Longest-path search does not support loops, and {where}: {loop}. "
            "Choose ends whose paths avoid the loop, disable an arc of it with "
            "TimingGraph.disabled, or build the graph with traverse_registers="
            "False if the loop closes through a register's setup arc."
        )


@dataclass(frozen=True, slots=True)
class TimingEdge:
    """A directed timing arc between two pins.

    Attributes
    ----------
    source : str
        Fully-qualified source pin name (e.g., ``"B1/C1/i"``).
    sink : str
        Fully-qualified sink pin name (e.g., ``"B1/C1/z"``).
    delay : DelayValues
        Delay of the arc after every entry that sets or adds to it.
    entry_type : EntryType
        The SDF entry type (IOPATH, INTERCONNECT, etc.).
    cell_type : str
        The cell type from the SDF file.
    instance : str
        The instance name from the SDF file.
    """

    source: str
    sink: str
    delay: DelayValues
    entry_type: EntryType
    cell_type: str
    instance: str


def _qualify_pin(instance: str, pin: str, divider: str) -> str:
    """Prefix *pin* with *instance* and *divider*; a top-level pin stays as is."""
    if instance:
        return f"{instance}{divider}{pin}"
    return pin


@dataclass(frozen=True, slots=True)
class RegisterInput:
    """The setup and hold checks between a register data pin and its clock pin.

    A register is an instance with a SETUP, HOLD or SETUPHOLD check.  Every
    such check between the same two pins, whatever its edges or conditions,
    belongs to one RegisterInput; a later check with the same arc key
    replaces the earlier one, as it does for the arcs ``traverse_registers``
    adds.

    Attributes
    ----------
    data : str
        Qualified data pin, the first port of the checks.
    clock : str
        Qualified clock pin, the reference port of the checks.
    setup : tuple[Values, ...]
        The limit of each SETUP check and the setup limit of each SETUPHOLD,
        in file order.
    hold : tuple[Values, ...]
        The limit of each HOLD check and the hold limit of each SETUPHOLD,
        in file order.
    """

    data: str
    clock: str
    setup: tuple[Values, ...]
    hold: tuple[Values, ...]


@dataclass(frozen=True, slots=True)
class RegisterInputTiming:
    """The setup and hold requirement a pin that feeds a register input meets.

    Attributes
    ----------
    setup : Decimal | None
        Latest data arrival plus the largest setup limit, less the earliest
        clock arrival, or None if a term has no value.
    hold : Decimal | None
        Largest hold limit plus the latest clock arrival, less the earliest
        data arrival, or None if a term has no value.
    """

    setup: Decimal | None
    hold: Decimal | None


def _bit_select(port: str, bit: int | None) -> str:
    """Write *port*, or its bit *bit*, as an SDF port_spec."""
    name = sdf_escape(port)
    return name if bit is None else f"{name}[{bit}]"


@dataclass(frozen=True, slots=True)
class _NetlistNames:
    """Graph pin names of netlist pins, spelled as the SDF spells each instance."""

    spelled: dict[str, str]
    divider: str

    @classmethod
    def of(cls, sdf: SDFFile, *, nets: NetIndex, divider: str) -> "_NetlistNames":
        """Match each SDF instance to the netlist cell with its bare name."""
        spelled = {
            sdf_unescape(instance): instance
            for instances in sdf.cells.values()
            for instance in instances
            if instance not in ("", "*")
        }
        unknown = sorted(set(spelled) - set(nets.cells))
        if unknown:
            msg = (
                f"SDF instances {unknown[:5]} ({len(unknown)} in all) name no cell "
                f"of module {nets.module}. Index the netlist the SDF was written for."
            )
            raise NetlistMismatchError(msg)
        return cls(spelled=spelled, divider=divider)

    def instance(self, cell: str) -> str:
        return self.spelled[cell] if cell in self.spelled else sdf_escape(cell)

    def pin(self, pin: NetPin) -> str:
        match pin:
            case CellPin(cell=cell, port=port, bit=bit):
                return _qualify_pin(
                    self.instance(cell), _bit_select(port, bit), self.divider
                )
            case ModulePin(port=port, bit=bit):
                return _bit_select(port, bit)


_ZERO_DELAY = DelayValues.of(Values.uniform(Decimal(0)))


def _zero_arc(
    *, entry_type: EntryType, source: str, sink: str, cell_type: str, instance: str
) -> TimingEdge:
    return TimingEdge(
        source=source,
        sink=sink,
        delay=_ZERO_DELAY,
        entry_type=entry_type,
        cell_type=cell_type,
        instance=instance,
    )


def _net_arcs(nets: NetIndex, *, names: _NetlistNames) -> Iterator[TimingEdge]:
    """Yield a zero-delay INTERCONNECT arc from each net driver to each sink."""
    for bit, loads in nets.sinks.items():
        if bit not in nets.drivers:
            continue
        source = names.pin(nets.drivers[bit])
        for load in loads:
            yield _zero_arc(
                entry_type=EntryType.INTERCONNECT,
                source=source,
                sink=names.pin(load),
                cell_type=nets.module,
                instance="",
            )


def _zero_delay_arcs(
    nets: NetIndex, *, names: _NetlistNames, cell_types: frozenset[str]
) -> Iterator[TimingEdge]:
    """Yield a zero-delay IOPATH from each input to each output of *cell_types*."""
    missing = sorted(cell_types - set(nets.cells.values()))
    if missing:
        msg = (
            f"Zero-delay cell types {missing} have no cell in module "
            f"{nets.module}. Name cell types as the netlist spells them."
        )
        raise NetlistMismatchError(msg)
    inputs: dict[str, list[CellPin]] = {}
    outputs: dict[str, list[CellPin]] = {}
    for pins, by_cell in (
        ((p for loads in nets.sinks.values() for p in loads), inputs),
        (nets.drivers.values(), outputs),
    ):
        for pin in pins:
            if isinstance(pin, CellPin) and nets.cells[pin.cell] in cell_types:
                by_cell.setdefault(pin.cell, []).append(pin)
    for cell, cell_outputs in outputs.items():
        for source in inputs.get(cell, []):
            for sink in cell_outputs:
                yield _zero_arc(
                    entry_type=EntryType.IOPATH,
                    source=names.pin(source),
                    sink=names.pin(sink),
                    cell_type=nets.cells[cell],
                    instance=names.instance(cell),
                )


class TimingGraph:
    """Directed multigraph of timing arcs built from an SDF file.

    Parameters
    ----------
    sdf : SDFFile
        The parsed SDF file to build the graph from.
    traverse_registers : bool, optional
        When True, the SETUP/SETUPHOLD timing checks add one data-pin to
        clock-pin edge per check key, whose delay is the setup time of the
        last check with that key.
        Sequential cells then become traversable: a path can continue
        from a register's data input through its clock pin and on through
        the cell's clock-to-output IOPATH. By default True, which makes
        registers traversable so timing paths may cross sequential cells.
        A register whose output feeds back to its data input then closes a
        loop, which the longest-path functions reject.
    nets : NetIndex, optional
        The nets of the netlist the SDF times.  Each net adds a zero-delay
        INTERCONNECT arc from its driver to each sink, which an INTERCONNECT
        entry replaces and a PORT entry acts on, so an SDF that writes its
        routing as PORT delays alone gets connected paths.
    zero_delay_cells : frozenset[str], optional
        Cell types that pass every input to every output in zero time, such
        as a Libero ``INV_BA`` the SDF gives no IOPATH.  An ABSOLUTE IOPATH
        replaces the zero arc it names.  Needs *nets*.

    Raises
    ------
    WildcardInstanceError
        If a cell uses ``(INSTANCE *)``.
    IncrementWithoutBaseError
        If an INCREMENT delay has no earlier delay for its arc to add to.
    UnplacedDeviceDelayError
        If a DEVICE delay has no IOPATH arc to apply to.
    ConditionalPinDelayError
        If a PORT or DEVICE delay carries a COND.
    NetDelayError
        If the file has a NETDELAY entry.
    NetlistMismatchError
        If *nets* is given and an SDF instance names no cell of it, or a
        *zero_delay_cells* type has no cell in it.
    TimingGraphError
        If *zero_delay_cells* is given without *nets*.
    """

    def __init__(
        self,
        sdf: SDFFile,
        traverse_registers: bool = True,
        *,
        nets: NetIndex | None = None,
        zero_delay_cells: frozenset[str] = frozenset(),
    ) -> None:
        divider = sdf.header.effective_divider
        if nets is None and zero_delay_cells:
            msg = (
                f"Zero-delay cell types {sorted(zero_delay_cells)} need the "
                "netlist to find their pins. Pass nets=NetIndex.of(...) as well."
            )
            raise TimingGraphError(msg)
        base: list[TimingEdge] = []
        if nets is not None:
            names = _NetlistNames.of(sdf, nets=nets, divider=divider)
            base += _net_arcs(nets, names=names)
            base += _zero_delay_arcs(nets, names=names, cell_types=zero_delay_cells)
        self._native = _native.TimingGraph.build(
            sdf, base=base, traverse_registers=traverse_registers
        )
        self._graph: nx.MultiDiGraph | None = None

    @classmethod
    def from_arcs(
        cls,
        arcs: Iterable[TimingEdge],
        *,
        divider: Divider,
        pins: Iterable[str] = (),
    ) -> Self:
        """Return the graph of *arcs* that come from elsewhere than an SDF file.

        *pins* come first in the graph and need no arc.  The graph has no
        register checks, so {meth}`register_inputs` is empty.
        """
        graph = cls.__new__(cls)
        graph._native = _native.TimingGraph(  # noqa: SLF001
            pins=list(pins),
            arcs=list(arcs),
            divider=divider,
            register_inputs=(),
            register_instances=frozenset(),
            register_data=frozenset(),
            register_clocks=frozenset(),
        )
        graph._graph = None  # noqa: SLF001
        return graph

    @property
    def divider(self) -> Divider:
        """The hierarchy divider of the pin names."""
        return self._native.divider

    @property
    def graph(self) -> nx.MultiDiGraph:
        """A NetworkX copy, built on first use, with each TimingEdge under ARC_ATTR.

        The searches of this class do not run on it.  It is frozen: networkx
        raises on any change to it.
        """
        if self._graph is None:
            graph = nx.MultiDiGraph()
            graph.add_nodes_from(self._native.pins())
            for arc in self._native.arcs():
                graph.add_edge(arc.source, arc.sink, **{ARC_ATTR: arc})
            self._graph = nx.freeze(graph)
        return self._graph

    def nodes(self) -> set[str]:
        """Return all fully-qualified pin names in the graph."""
        return set(self._native.pins())

    def startpoints(self) -> set[str]:
        """Return the pins no arc enters and the register clock pins in the graph."""
        return set(self._native.startpoints())

    def endpoints(self) -> set[str]:
        """Return the pins no arc leaves and the register data pins in the graph."""
        return set(self._native.endpoints())

    def primary_inputs(self) -> list[str]:
        """Return the top-level pins no arc enters, in graph order.

        A top-level pin has no instance path, so its name holds no unescaped
        divider.
        """
        return self._native.primary_inputs()

    def primary_outputs(self) -> list[str]:
        """Return the top-level pins no arc leaves, in graph order."""
        return self._native.primary_outputs()

    def within(self, instance: str) -> Self:
        r"""Return a copy that keeps only the pins inside *instance*.

        A pin is inside *instance* when its name starts with *instance* and
        the divider, so ``within("u0")`` keeps ``u0/a/Y`` but not ``u01/Y``,
        and *instance* is written as in the graph, escapes included.  The
        copy keeps every arc between two kept pins, so its searches, forward
        and reverse, never leave *instance*.  Pins and arcs keep the order of
        this graph, so every search on the copy breaks ties as it would here.
        This graph is unchanged.

        Raises
        ------
        TimingGraphError
            If *instance* is empty or ends in an unescaped divider.
        SDFNameError
            If *instance* ends in a backslash that escapes nothing.

        Examples
        --------
        >>> from sdf_toolkit.parser.parser import parse_sdf
        >>> sdf = parse_sdf(
        ...     '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "TOP") (INSTANCE)'
        ...     " (DELAY (ABSOLUTE (INTERCONNECT u0/a/Y u0/b/A (1))"
        ...     " (INTERCONNECT u0/b/A u01/c/A (1))))))"
        ... )
        >>> sorted(TimingGraph(sdf).within("u0").nodes())
        ['u0/a/Y', 'u0/b/A']
        """
        sdf_unescape(instance)
        if not instance or split_path(instance, self.divider)[-1] == "":
            msg = (
                f"within() takes an instance path such as 'u0{self.divider}u1', "
                f"got {instance!r}. Pass the path without a trailing divider."
            )
            raise TimingGraphError(msg)
        return self._derived(self._native.within(f"{instance}{self.divider}"))

    def nearest_path(
        self, source: str, targets: Iterable[str], *, reverse: bool = False
    ) -> list[str] | None:
        """Return the fewest-arc path from *source* to the nearest of *targets*.

        The search is breadth first and visits the neighbours of each pin in
        the order the graph holds its arcs, which is the order of the
        entries (see the module notes).  The first target it reaches wins, so
        of several targets the same number of arcs away the one reached
        through the earliest arcs is chosen, along the path that reached it.
        With *reverse* the search follows arcs backwards, towards the pins
        that drive *source*.

        Parameters
        ----------
        source : str
            The pin to start from.
        targets : Iterable[str]
            The pins the path may end at.
        reverse : bool, optional
            Search against the arcs, by default False.

        Returns
        -------
        list[str] | None
            The pins of the path, *source* first and the target last; just
            ``[source]`` when *source* is a target.  None if no target can
            be reached.

        Raises
        ------
        TimingGraphError
            If *targets* is empty.
        networkx.NodeNotFound
            If *source* or a target is not a pin of the graph.

        Examples
        --------
        >>> from sdf_toolkit.parser.parser import parse_sdf
        >>> sdf = parse_sdf(
        ...     '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "TOP") (INSTANCE)'
        ...     " (DELAY (ABSOLUTE (INTERCONNECT a b (1)) (INTERCONNECT b c (1))"
        ...     " (INTERCONNECT a d (5))))))"
        ... )
        >>> g = TimingGraph(sdf)
        >>> g.nearest_path("a", ["c", "d"])
        ['a', 'd']
        >>> g.nearest_path("c", ["a"], reverse=True)
        ['c', 'b', 'a']
        """
        return self._native.nearest_path(source, list(targets), reverse=reverse)

    def convergence_pin(self, sources: Iterable[str]) -> str | None:
        """Return the earliest pin that every one of *sources* reaches.

        A pin reached from every source, counting each source as reaching
        itself, is common.  Of the common pins, the candidates are those of
        the strongly connected components of the common pins that no arc
        enters from another such component, the earliest common region.
        The chosen candidate has the fewest arcs on the longest of its
        fewest-arc paths from the sources.  Ties go to the candidate that
        reaches the most pins, then to the smallest pin name, so the choice
        depends on neither the order of *sources* nor the hash seed.  A
        single source is its own convergence pin.

        Parameters
        ----------
        sources : Iterable[str]
            The pins that converge; repeats count once.

        Returns
        -------
        str | None
            The convergence pin, or None if no pin is reached from every
            source.

        Raises
        ------
        TimingGraphError
            If *sources* is empty.
        networkx.NodeNotFound
            If a source is not a pin of the graph.

        Examples
        --------
        >>> from sdf_toolkit.parser.parser import parse_sdf
        >>> sdf = parse_sdf(
        ...     '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "TOP") (INSTANCE)'
        ...     " (DELAY (ABSOLUTE (INTERCONNECT a m (1)) (INTERCONNECT b m (1))"
        ...     " (INTERCONNECT m y (1))))))"
        ... )
        >>> TimingGraph(sdf).convergence_pin(["a", "b"])
        'm'
        """
        return self._native.convergence_pin(list(sources))

    def lightest_path(
        self,
        source: str,
        sink: str,
        weight: Callable[[TimingEdge], Decimal | None],
    ) -> tuple[Decimal, list[TimingEdge]] | None:
        """Return the path whose arc weights sum least, with that sum.

        *weight* gives each arc its cost, or None to leave the arc out; of
        parallel arcs the lightest counts.  Unlike
        {func}`~sdf_toolkit.analysis.paths.fastest_path`, which composes each
        transition along the path, this sums whatever number *weight* gives,
        such as each arc's own worst transition.

        Parameters
        ----------
        source : str
            The pin to start from.
        sink : str
            The pin to end at.
        weight : Callable[[TimingEdge], Decimal | None]
            The cost of an arc; never negative.

        Returns
        -------
        tuple[Decimal, list[TimingEdge]] | None
            The summed weight and the arcs of the path, ``(0, [])`` when
            *source* is *sink*, or None if no path joins them.

        Raises
        ------
        TimingGraphError
            If *weight* gives a negative cost to an arc the search meets.
        networkx.NodeNotFound
            If *source* or *sink* is not a pin of the graph.

        Examples
        --------
        >>> from sdf_toolkit.core.enums import Corner
        >>> from sdf_toolkit.parser.parser import parse_sdf
        >>> sdf = parse_sdf(
        ...     '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "TOP") (INSTANCE)'
        ...     " (DELAY (ABSOLUTE (INTERCONNECT a b (1) (4))"
        ...     " (INTERCONNECT b c (4) (1)) (INTERCONNECT a c (3) (3))))))"
        ... )
        >>> total, arcs = TimingGraph(sdf).lightest_path(
        ...     "a", "c", lambda arc: arc.delay.scalar(corner=Corner.MAX)
        ... )
        >>> total, [arc.sink for arc in arcs]
        (Decimal('3'), ['c'])
        """
        return self._native.lightest_path(source, sink, weight)

    def register_inputs(self) -> list[RegisterInput]:
        """Return each register data pin with its clock pin and check limits.

        One item per data and clock pin pair of a SETUP, HOLD or SETUPHOLD
        check, in the order the first check of each pair appears, whether or
        not ``traverse_registers`` added arcs for them.  A graph from
        {meth}`within` keeps the pairs whose two pins are inside its instance.
        """
        return self._native.register_inputs()

    def combinational(self) -> Self:
        """Return a copy without the arcs that cross a register.

        The copy drops the setup arcs ``traverse_registers`` adds and every
        IOPATH of a register, an instance with a SETUP, HOLD or SETUPHOLD
        check, so no path in it passes a clock edge.  Every pin stays, and
        pins and arcs keep the order of this graph.

        Examples
        --------
        >>> from sdf_toolkit.parser.parser import parse_sdf
        >>> sdf = parse_sdf(
        ...     '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "DFF") (INSTANCE ff)'
        ...     " (DELAY (ABSOLUTE (IOPATH CLK Q (1))))"
        ...     " (TIMINGCHECK (SETUP D (posedge CLK) (1)))))"
        ... )
        >>> [(a.source, a.sink) for a in TimingGraph(sdf).edges()]
        [('ff/CLK', 'ff/Q'), ('ff/D', 'ff/CLK')]
        >>> TimingGraph(sdf).combinational().edges()
        []
        """
        return self._derived(self._native.combinational())

    def disabled(self, arcs: Iterable[tuple[str, str]]) -> Self:
        """Return a copy without the arcs between each (source, sink) pin pair.

        This is SDC ``set_disable_timing -from -to`` on graph pins; every pin
        stays.  Raises TimingGraphError if a pair has no arc.
        """
        return self._derived(self._native.disabled(list(arcs)))

    def loops(self) -> tuple[frozenset[str], ...]:
        """Return the pins of each strongly connected component with a cycle.

        The components follow the order the graph holds its pins.  A
        longest-path search raises TimingLoopError while its cone meets one.
        """
        return self._native.loops()

    def register_input_timing(
        self,
        source: str,
        clock: str,
        register: RegisterInput,
        *,
        late: Corner = Corner.MAX,
        early: Corner = Corner.MIN,
    ) -> RegisterInputTiming | None:
        """Return the setup and hold requirement at *source* for *register*.

        Data runs from *source* to the register's data pin along paths that
        cross no register ({meth}`combinational`).  The clock runs from
        *clock* to the register's clock pin along any path but a setup arc,
        so it may pass clock buffers, clock gates and the clock-to-output
        arc of a clock divider.  A late arrival is the longest path at
        *late* over every transition, and an early arrival the shortest path
        at *early* over every transition.  Each limit is the largest at
        *late* over the register's checks, so of the edge and condition
        variants the worst counts.  Then

        - setup = late data + largest setup limit - early clock
        - hold = largest hold limit + late clock - early data

        A pin that is its own target arrives at zero.

        Parameters
        ----------
        source : str
            The pin the data starts at.
        clock : str
            The pin the clock starts at.
        register : RegisterInput
            The register input, from {meth}`register_inputs`.
        late : Corner, optional
            Corner of late arrivals and of the limits, by default MAX.
        early : Corner, optional
            Corner of early arrivals, by default MIN.

        Returns
        -------
        RegisterInputTiming | None
            The requirements, or None if *source* does not reach the data
            pin or *clock* does not reach the clock pin.

        Raises
        ------
        TimingLoopError
            If a data or clock path passes through a loop.
        networkx.NodeNotFound
            If *source*, *clock* or a register pin is not a pin of the graph.

        Examples
        --------
        >>> from sdf_toolkit.parser.parser import parse_sdf
        >>> sdf = parse_sdf(
        ...     '(DELAYFILE (DIVIDER /) (CELL (CELLTYPE "TOP") (INSTANCE)'
        ...     " (DELAY (ABSOLUTE (INTERCONNECT d ff/D (1:2:3))"
        ...     " (INTERCONNECT c ff/CLK (0.5:0.5:0.5)))))"
        ...     ' (CELL (CELLTYPE "DFF") (INSTANCE ff)'
        ...     " (TIMINGCHECK (SETUP D (posedge CLK) (0.1:0.1:0.2))"
        ...     " (HOLD D (posedge CLK) (0.05:0.05:0.1)))))"
        ... )
        >>> g = TimingGraph(sdf, traverse_registers=False)
        >>> (register,) = g.register_inputs()
        >>> g.register_input_timing("d", "c", register)
        RegisterInputTiming(setup=Decimal('2.7'), hold=Decimal('-0.4'))
        """
        found = self._native.register_input_timing(
            source, clock, register, late=late, early=early
        )
        if found is None:
            return None
        setup, hold = found
        return RegisterInputTiming(setup=setup, hold=hold)

    def _derived(self, native: _native.TimingGraph) -> Self:
        derived = copy.copy(self)
        derived._native = native  # noqa: SLF001
        derived._graph = None  # noqa: SLF001
        return derived

    def edges(self) -> list[TimingEdge]:
        """Return every arc in the graph."""
        return self._native.edges()

    def successors(self, node: str) -> list[TimingEdge]:
        """Return the arcs leaving *node*.

        Raises networkx.NodeNotFound if *node* is not a pin of the graph.
        """
        return self._native.successors(node)

    def predecessors(self, node: str) -> list[TimingEdge]:
        """Return the arcs entering *node*.

        Raises networkx.NodeNotFound if *node* is not a pin of the graph.
        """
        return self._native.predecessors(node)

    def find_paths(self, source: str, sink: str) -> list[list[TimingEdge]]:
        """Return every simple path from *source* to *sink* as its arcs.

        Each choice among parallel arcs is its own path.  The count grows
        exponentially with reconvergence; use
        {func}`~sdf_toolkit.analysis.paths.critical_path` for the slowest path
        of a large cone.

        Raises
        ------
        networkx.NodeNotFound
            If *source* or *sink* is not a pin of the graph.
        """
        return self._native.find_paths(source, sink)

    def compose_delay(self, path: list[TimingEdge]) -> DelayValues:
        """Sum the delays along *path* transition by transition.

        Raises
        ------
        ValueError
            If the path is empty.
        """
        if not path:
            raise ValueError("Cannot compose delay for an empty path.")

        return functools.reduce(operator.add, (edge.delay for edge in path))

    def compose(self, source: str, sink: str) -> list[DelayValues]:
        """Return the composed delay of every path from *source* to *sink*."""
        return [self.compose_delay(p) for p in self.find_paths(source, sink)]
