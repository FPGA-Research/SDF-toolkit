mod arcs;
mod arrival;
mod search;

pub use arcs::{CellArcs, GraphError, RegisterInput, TimingArc, TimingArcs, TimingArcsBuilder};
pub use arrival::{EndpointPair, Extreme, ExtremePath, PinArrivals, RegisterInputTiming};

use crate::enums::{Divider, EntryType};
use crate::file::SdfFile;
use crate::number::{Number, decimal_str};
use crate::repr::python_repr;
use crate::values::RvalueCount;
use indexmap::IndexSet;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

pub type PinId = u32;
/// Index of an arc among the arcs of the graph every derived graph shares.
pub type ArcId = u32;

fn id(index: usize) -> u32 {
    u32::try_from(index).expect("a timing graph holds fewer than 2^32 pins and arcs")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoopPlace {
    Between { source: String, sink: String },
    Downstream { seeds: usize },
    WholeGraph,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SearchError {
    #[error("Node {} not in graph", python_repr(pin))]
    UnknownPin { pin: String },
    #[error("Longest-path search does not support loops: {}", cycle.join(" -> "))]
    Loop { cycle: Vec<String>, place: LoopPlace },
    #[error("nearest_path() needs at least one target pin")]
    NoTargets,
    #[error("convergence_pin() needs at least one source pin")]
    NoSources,
    #[error("An arrival pass needs at least one seed pin with its start time.")]
    NoSeeds,
    #[error(
        "No arc joins the pin pairs [{}] ({} in all), so there is nothing to disable. Name pairs from edges().",
        shown_pairs(pairs),
        pairs.len()
    )]
    NoArcToDisable { pairs: Vec<(String, String)> },
    #[error(
        "lightest_path() needs non-negative weights, but the arc {source_pin} -> {sink_pin} weighs {}",
        decimal_str(weight)
    )]
    NegativeWeight {
        source_pin: String,
        sink_pin: String,
        weight: Number,
    },
    #[error(
        "EdgeSelect.BEST takes the smallest transition of each path, and the path maximising that minimum has no \
         longest-path form. Use rank_paths, which enumerates every path, to rank by BEST."
    )]
    BestOfLongest,
    #[error(
        "EdgeSelect.WORST takes the largest transition of each path, and the path minimising that maximum has no \
         shortest-path form. Use rank_paths with descending=False, which enumerates every path, to rank by WORST."
    )]
    WorstOfShortest,
}

fn shown_pairs(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .take(5)
        .map(|(source, sink)| format!("({}, {})", python_repr(source), python_repr(sink)))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Clone, Copy, Debug)]
struct Link {
    pin: PinId,
    arc: ArcId,
}

/// The links of each pin, those to one neighbour side by side in the order the neighbours first appear.
#[derive(Clone, Debug)]
struct Adjacency {
    starts: Vec<u32>,
    links: Vec<Link>,
}

impl Adjacency {
    fn new(pins: usize, arcs: impl Iterator<Item = (PinId, Link)> + Clone) -> Self {
        let mut starts = vec![0; pins + 1];
        for (pin, _) in arcs.clone() {
            starts[pin as usize + 1] += 1;
        }
        for i in 0..pins {
            starts[i + 1] += starts[i];
        }
        let mut next = starts.clone();
        let mut links = vec![Link { pin: 0, arc: 0 }; starts[pins] as usize];
        for (pin, link) in arcs {
            links[next[pin as usize] as usize] = link;
            next[pin as usize] += 1;
        }
        let mut first_seen = vec![0; pins];
        for pin in 0..pins {
            let own = &mut links[starts[pin] as usize..starts[pin + 1] as usize];
            for (i, link) in own.iter().enumerate().rev() {
                first_seen[link.pin as usize] = i;
            }
            own.sort_by_key(|link| first_seen[link.pin as usize]);
        }
        Self { starts, links }
    }

    fn of(&self, pin: PinId) -> &[Link] {
        let pin = pin as usize;
        &self.links[self.starts[pin] as usize..self.starts[pin + 1] as usize]
    }
}

#[derive(Debug, Default)]
struct Registers {
    instances: IndexSet<String>,
    data: IndexSet<String>,
    clocks: IndexSet<String>,
}

/// Directed multigraph of timing arcs, with pins and arcs in the order they were added.
#[derive(Debug)]
pub struct TimingGraph {
    divider: Divider,
    pins: Arc<IndexSet<String>>,
    pool: Arc<Vec<TimingArc>>,
    arcs: Vec<ArcId>,
    outgoing: Adjacency,
    incoming: Adjacency,
    registers: Arc<Registers>,
    register_inputs: Vec<RegisterInput>,
    times_x: bool,
    data_paths: OnceLock<Box<Self>>,
    clock_paths: OnceLock<Box<Self>>,
}

impl TimingGraph {
    /// Hold *pins*, then the pins of the arcs, then the pins of the register checks.
    pub fn new(pins: impl IntoIterator<Item = String>, arcs: TimingArcs, divider: Divider) -> Self {
        let mut held: IndexSet<String> = pins.into_iter().collect();
        for arc in &arcs.arcs {
            for pin in [&arc.source, &arc.sink] {
                if !held.contains(pin) {
                    held.insert(pin.clone());
                }
            }
        }
        for input in &arcs.register_inputs {
            held.insert(input.data.clone());
            held.insert(input.clock.clone());
        }
        let members = (0..id(arcs.arcs.len())).collect();
        Self::assemble(
            divider,
            Arc::new(held),
            Arc::new(arcs.arcs),
            members,
            Arc::new(Registers {
                instances: arcs.register_instances,
                data: arcs.register_data,
                clocks: arcs.register_clocks,
            }),
            arcs.register_inputs,
        )
    }

    pub fn build(file: &SdfFile, base: Vec<TimingArc>, traverse_registers: bool) -> Result<Self, GraphError> {
        let arcs = TimingArcs::build(file, base, traverse_registers)?;
        Ok(Self::new([], arcs, file.header.effective_divider()))
    }

    fn assemble(
        divider: Divider,
        pins: Arc<IndexSet<String>>,
        pool: Arc<Vec<TimingArc>>,
        arcs: Vec<ArcId>,
        registers: Arc<Registers>,
        register_inputs: Vec<RegisterInput>,
    ) -> Self {
        let index = |pin: &String| id(pins.get_index_of(pin).expect("the graph holds the pins of its arcs"));
        let ends: Vec<(PinId, PinId, ArcId)> = arcs
            .iter()
            .map(|&arc| {
                let TimingArc { source, sink, .. } = &pool[arc as usize];
                (index(source), index(sink), arc)
            })
            .collect();
        let outgoing = Adjacency::new(
            pins.len(),
            ends.iter()
                .map(|&(source, sink, arc)| (source, Link { pin: sink, arc })),
        );
        let incoming = Adjacency::new(
            pins.len(),
            ends.iter()
                .map(|&(source, sink, arc)| (sink, Link { pin: source, arc })),
        );
        let times_x = arcs
            .iter()
            .any(|&arc| pool[arc as usize].delay.count() == RvalueCount::Twelve);
        Self {
            divider,
            pins,
            pool,
            arcs,
            outgoing,
            incoming,
            registers,
            register_inputs,
            times_x,
            data_paths: OnceLock::new(),
            clock_paths: OnceLock::new(),
        }
    }

    fn without_arcs(&self, dropped: impl Fn(&TimingArc) -> bool) -> Self {
        let kept = self.arcs.iter().copied().filter(|&arc| !dropped(self.arc(arc)));
        Self::assemble(
            self.divider,
            Arc::clone(&self.pins),
            Arc::clone(&self.pool),
            kept.collect(),
            Arc::clone(&self.registers),
            self.register_inputs.clone(),
        )
    }

    /// Keep the pins whose name starts with *prefix* and the arcs between them.
    pub fn within(&self, prefix: &str) -> Self {
        let inside = |pin: &String| pin.starts_with(prefix);
        let arcs = self.arcs.iter().copied().filter(|&arc| {
            let TimingArc { source, sink, .. } = self.arc(arc);
            inside(source) && inside(sink)
        });
        let register_inputs = self
            .register_inputs
            .iter()
            .filter(|input| inside(&input.data) && inside(&input.clock));
        Self::assemble(
            self.divider,
            Arc::new(self.pins.iter().filter(|pin| inside(pin)).cloned().collect()),
            Arc::clone(&self.pool),
            arcs.collect(),
            Arc::clone(&self.registers),
            register_inputs.cloned().collect(),
        )
    }

    /// Drop the setup arcs and the IOPATH arcs of registers.
    pub fn combinational(&self) -> Self {
        self.without_arcs(|arc| {
            is_setup(arc) || (arc.entry_type == EntryType::Iopath && self.registers.instances.contains(&arc.instance))
        })
    }

    fn data_paths(&self) -> &Self {
        self.data_paths.get_or_init(|| Box::new(self.combinational()))
    }

    fn clock_paths(&self) -> &Self {
        self.clock_paths.get_or_init(|| Box::new(self.without_arcs(is_setup)))
    }

    /// Drop every arc from the first to the second pin of each pair.
    pub fn disabled(&self, pairs: &[(String, String)]) -> Result<Self, SearchError> {
        let mut missing: Vec<_> = pairs.iter().filter(|pair| !self.joins(pair)).cloned().collect();
        if !missing.is_empty() {
            missing.sort();
            missing.dedup();
            return Err(SearchError::NoArcToDisable { pairs: missing });
        }
        let pairs: HashSet<(&str, &str)> = pairs.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        Ok(self.without_arcs(|arc| pairs.contains(&(arc.source.as_str(), arc.sink.as_str()))))
    }

    fn joins(&self, (source, sink): &(String, String)) -> bool {
        match (self.pins.get_index_of(source), self.pins.get_index_of(sink)) {
            (Some(source), Some(sink)) => self.outgoing.of(id(source)).iter().any(|l| l.pin == id(sink)),
            _ => false,
        }
    }

    pub const fn divider(&self) -> Divider {
        self.divider
    }

    pub fn pins(&self) -> impl ExactSizeIterator<Item = &str> {
        self.pins.iter().map(String::as_str)
    }

    pub fn name(&self, pin: PinId) -> &str {
        &self.pins[pin as usize]
    }

    fn pin(&self, name: &str) -> Result<PinId, SearchError> {
        self.pins
            .get_index_of(name)
            .map(id)
            .ok_or_else(|| SearchError::UnknownPin { pin: name.to_owned() })
    }

    fn pin_ids(&self) -> std::ops::Range<PinId> {
        0..id(self.pins.len())
    }

    pub fn arc(&self, arc: ArcId) -> &TimingArc {
        &self.pool[arc as usize]
    }

    /// Every arc the graph shares with the graphs derived from it, indexed by [`ArcId`].
    pub fn pool(&self) -> &[TimingArc] {
        &self.pool
    }

    /// The arcs in the order they were added.
    pub fn arcs(&self) -> &[ArcId] {
        &self.arcs
    }

    /// The arcs source pin by source pin.
    pub fn edges(&self) -> impl Iterator<Item = ArcId> {
        self.outgoing.links.iter().map(|link| link.arc)
    }

    pub fn successors(&self, pin: &str) -> Result<Vec<ArcId>, SearchError> {
        self.linked(&self.outgoing, pin)
    }

    pub fn predecessors(&self, pin: &str) -> Result<Vec<ArcId>, SearchError> {
        self.linked(&self.incoming, pin)
    }

    fn linked(&self, adjacency: &Adjacency, pin: &str) -> Result<Vec<ArcId>, SearchError> {
        Ok(adjacency.of(self.pin(pin)?).iter().map(|link| link.arc).collect())
    }

    fn unlinked<'a>(&'a self, adjacency: &'a Adjacency) -> impl Iterator<Item = &'a str> {
        self.pin_ids()
            .filter(|&pin| adjacency.of(pin).is_empty())
            .map(|pin| self.name(pin))
    }

    fn ends<'a>(&'a self, adjacency: &'a Adjacency, register_pins: &'a IndexSet<String>) -> Vec<&'a str> {
        let mut ends: Vec<&str> = self
            .unlinked(adjacency)
            .chain(
                register_pins
                    .iter()
                    .filter(|pin| self.pins.contains(*pin))
                    .map(String::as_str),
            )
            .collect();
        ends.sort_unstable();
        ends.dedup();
        ends
    }

    /// The pins no arc enters and the register clock pins, by name.
    pub fn startpoints(&self) -> Vec<&str> {
        self.ends(&self.incoming, &self.registers.clocks)
    }

    /// The pins no arc leaves and the register data pins, by name.
    pub fn endpoints(&self) -> Vec<&str> {
        self.ends(&self.outgoing, &self.registers.data)
    }

    pub fn primary_inputs(&self) -> Vec<&str> {
        self.unlinked(&self.incoming).filter(|p| self.is_top_level(p)).collect()
    }

    pub fn primary_outputs(&self) -> Vec<&str> {
        self.unlinked(&self.outgoing).filter(|p| self.is_top_level(p)).collect()
    }

    fn is_top_level(&self, pin: &str) -> bool {
        crate::identifiers::split_path(pin, self.divider).len() == 1
    }

    pub fn register_inputs(&self) -> &[RegisterInput] {
        &self.register_inputs
    }

    pub fn register_instances(&self) -> &IndexSet<String> {
        &self.registers.instances
    }

    pub fn register_data(&self) -> &IndexSet<String> {
        &self.registers.data
    }

    pub fn register_clocks(&self) -> &IndexSet<String> {
        &self.registers.clocks
    }
}

fn is_setup(arc: &TimingArc) -> bool {
    matches!(arc.entry_type, EntryType::Setup | EntryType::Setuphold)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{ParseOptions, parse_sdf};
    use rstest::rstest;

    /// The graph of space-separated `source>sink=delay` arcs.
    pub(super) fn graph(arcs: &str) -> TimingGraph {
        let entries: String = arcs
            .split_whitespace()
            .map(|arc| {
                let (pins, delay) = arc.split_once('=').expect("an arc has a delay");
                let (source, sink) = pins.split_once('>').expect("an arc has two pins");
                format!("(INTERCONNECT {source} {sink} ({delay}))")
            })
            .collect();
        let text = format!("(DELAYFILE (DIVIDER /) (CELL (CELLTYPE \"T\") (INSTANCE) (DELAY (ABSOLUTE {entries}))))");
        let file = parse_sdf(&text, &ParseOptions::default()).expect("test SDF parses");
        TimingGraph::build(&file, vec![], false).expect("the graph builds")
    }

    pub(super) fn shown(graph: &TimingGraph, arcs: &[ArcId]) -> String {
        let pairs: Vec<String> = arcs
            .iter()
            .map(|&arc| format!("{}>{}", graph.arc(arc).source, graph.arc(arc).sink))
            .collect();
        pairs.join(" ")
    }

    #[rstest]
    #[case::one_arc(&[("a", "b")], Some("b>c"))]
    #[case::unknown_pair(&[("a", "c")], None)]
    fn disabled_drops_the_arcs_of_a_pair(#[case] pairs: &[(&str, &str)], #[case] left: Option<&str>) {
        let graph = graph("a>b=1 b>c=1");
        let pairs: Vec<_> = pairs.iter().map(|&(a, b)| (a.to_owned(), b.to_owned())).collect();
        let kept = graph
            .disabled(&pairs)
            .ok()
            .map(|cut| shown(&cut, &cut.edges().collect::<Vec<_>>()));
        assert_eq!(kept.as_deref(), left);
    }
}
