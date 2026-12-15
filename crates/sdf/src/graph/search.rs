use super::{ArcId, Links, LoopPlace, PinId, SearchError, TimingGraph, id};
use crate::number::Number;
use indexmap::IndexSet;
use petgraph::Direction::Incoming;
use petgraph::algo::{dijkstra, kosaraju_scc};
use petgraph::visit::{Bfs, Dfs, EdgeRef, IntoNeighbors, IntoNeighborsDirected, NodeFiltered, Reversed, Visitable};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

type PinSet = <Links as Visitable>::Map;

const OUTSIDE: u32 = u32::MAX;

/// Pins in topological order, with the position of each pin of the graph in it.
#[derive(Debug)]
pub(super) struct Cone {
    pub order: Vec<PinId>,
    positions: Vec<u32>,
}

impl Cone {
    fn new(order: Vec<PinId>, pins: usize) -> Self {
        let mut positions = vec![OUTSIDE; pins];
        for (position, &pin) in order.iter().enumerate() {
            positions[pin.index()] = id(position);
        }
        Self { order, positions }
    }

    pub fn position(&self, pin: PinId) -> Option<usize> {
        let position = self.positions[pin.index()];
        (position != OUTSIDE).then_some(position as usize)
    }
}

/// A path as the sum of its arc weights and its arcs.
pub type WeighedPath = (Number, Vec<ArcId>);

/// The pins reached from *starts*, *starts* included.
fn reached<G>(graph: G, starts: &[PinId]) -> PinSet
where
    G: IntoNeighbors<NodeId = PinId> + Visitable<NodeId = PinId, Map = PinSet>,
{
    let mut search = Dfs::from_parts(starts.to_vec(), graph.visit_map());
    while search.next(graph).is_some() {}
    search.discovered
}

/// The first pin of *targets* a breadth-first search from *source* meets, with the pins that led to it.
fn nearest<G>(graph: G, source: PinId, targets: &HashSet<PinId>) -> Option<Vec<PinId>>
where
    G: IntoNeighborsDirected<NodeId = PinId> + Visitable<NodeId = PinId, Map = PinSet>,
{
    let mut search = Bfs::new(graph, source);
    let mut met = IndexSet::new();
    while let Some(pin) = search.next(graph) {
        let (place, _) = met.insert_full(pin);
        if targets.contains(&pin) {
            let discoverer = |&place: &usize| {
                let entering = graph.neighbors_directed(met[place], Incoming);
                entering
                    .filter_map(|pin| met.get_index_of(&pin))
                    .min()
                    .filter(|&before| before < place)
            };
            let mut path: Vec<PinId> = std::iter::successors(Some(place), discoverer)
                .map(|place| met[place])
                .collect();
            path.reverse();
            return Some(path);
        }
    }
    None
}

impl TimingGraph {
    /// Order the pins of *region* generation by generation from the pins of *first* no arc enters.
    fn generations(&self, region: &PinSet, first: &[PinId]) -> Result<Vec<PinId>, Vec<String>> {
        let mut waiting = vec![0_u32; self.pins.len()];
        for pin in region.ones() {
            let entering = self.links.neighbors_directed(PinId::new(pin), Incoming);
            waiting[pin] = id(entering.filter(|source| region.contains(source.index())).count());
        }
        let mut order: Vec<PinId> = first.iter().copied().filter(|pin| waiting[pin.index()] == 0).collect();
        let mut next = 0;
        while let Some(&pin) = order.get(next) {
            next += 1;
            for child in self.links.neighbors(pin).filter(|child| region.contains(child.index())) {
                let waiting = &mut waiting[child.index()];
                *waiting -= 1;
                if *waiting == 0 {
                    order.push(child);
                }
            }
        }
        if order.len() == region.count_ones(..) {
            Ok(order)
        } else {
            Err(self
                .cycle(region)
                .expect("a region without a topological order has a cycle"))
        }
    }

    /// Return the pins of the first cycle a depth-first search of *region* closes, in arc order.
    fn cycle(&self, region: &PinSet) -> Option<Vec<String>> {
        let mut seen = self.links.visit_map();
        let mut on_path = self.links.visit_map();
        for root in region.ones() {
            if seen.put(root) {
                continue;
            }
            on_path.insert(root);
            let mut path = vec![(PinId::new(root), self.links.neighbors(PinId::new(root)))];
            while let Some((pin, children)) = path.last_mut() {
                let Some(child) = children.next() else {
                    on_path.remove(pin.index());
                    path.pop();
                    continue;
                };
                if on_path.contains(child.index()) {
                    let cycle = path.iter().map(|&(pin, _)| pin).skip_while(|&pin| pin != child);
                    return Some(cycle.map(|pin| self.name(pin).to_owned()).collect());
                }
                if region.contains(child.index()) && !seen.put(child.index()) {
                    on_path.insert(child.index());
                    path.push((child, self.links.neighbors(child)));
                }
            }
        }
        None
    }

    /// Order the pins on paths from *source* to *sink*, or return None if there is no path.
    pub(super) fn cone_between(&self, source: PinId, sink: PinId) -> Result<Option<Cone>, SearchError> {
        if source == sink {
            return Ok(Some(Cone::new(vec![source], self.pins.len())));
        }
        let mut region = reached(&self.links, &[source]);
        if !region.contains(sink.index()) {
            return Ok(None);
        }
        region.intersect_with(&reached(Reversed(&self.links), &[sink]));
        let order = self
            .generations(&region, &[source])
            .map_err(|cycle| SearchError::Loop {
                cycle,
                place: LoopPlace::Between {
                    source: self.name(source).to_owned(),
                    sink: self.name(sink).to_owned(),
                },
            })?;
        Ok(Some(Cone::new(order, self.pins.len())))
    }

    /// Order the distinct pins *seeds* and every pin downstream of them.
    pub(super) fn cone_below(&self, seeds: &[PinId]) -> Result<Cone, SearchError> {
        let region = reached(&self.links, seeds);
        let order = self.generations(&region, seeds).map_err(|cycle| SearchError::Loop {
            cycle,
            place: LoopPlace::Downstream { seeds: seeds.len() },
        })?;
        Ok(Cone::new(order, self.pins.len()))
    }

    pub(super) fn topological_order(&self) -> Result<Vec<PinId>, SearchError> {
        let pins: Vec<PinId> = self.links.node_indices().collect();
        self.generations(&pins.iter().map(|pin| pin.index()).collect(), &pins)
            .map_err(|cycle| SearchError::Loop {
                cycle,
                place: LoopPlace::WholeGraph,
            })
    }

    /// The pins downstream of *source*, itself first, following *positions* of a topological order.
    pub(super) fn cone_in_order(&self, source: PinId, positions: &[u32]) -> Cone {
        let mut pins: Vec<PinId> = reached(&self.links, &[source]).ones().map(PinId::new).collect();
        pins.sort_unstable_by_key(|pin| positions[pin.index()]);
        Cone::new(pins, self.pins.len())
    }

    pub(super) fn reaches(&self, source: PinId, sink: PinId) -> bool {
        reached(&self.links, &[source]).contains(sink.index())
    }

    /// Fewest-arc path from *source* to the nearest target, or None if none is reached.
    pub fn nearest_path(
        &self,
        source: &str,
        targets: &[String],
        reverse: bool,
    ) -> Result<Option<Vec<&str>>, SearchError> {
        let source = self.pin(source)?;
        let goal = targets
            .iter()
            .map(|target| self.pin(target))
            .collect::<Result<HashSet<_>, _>>()?;
        if goal.is_empty() {
            return Err(SearchError::NoTargets);
        }
        let path = if reverse {
            nearest(Reversed(&self.links), source, &goal)
        } else {
            nearest(&self.links, source, &goal)
        };
        Ok(path.map(|path| path.into_iter().map(|pin| self.name(pin)).collect()))
    }

    /// The earliest pin every one of *sources* reaches, as the Python API defines it.
    pub fn convergence_pin(&self, sources: &[String]) -> Result<Option<&str>, SearchError> {
        let mut hops = Vec::with_capacity(sources.len());
        for source in sources {
            hops.push(dijkstra(&self.links, self.pin(source)?, None, |_| 1_u32));
        }
        let farthest = hops
            .into_iter()
            .reduce(|mut farthest, hops| {
                farthest.retain(|pin, most| {
                    hops.get(pin).is_some_and(|&count| {
                        *most = count.max(*most);
                        true
                    })
                });
                farthest
            })
            .ok_or(SearchError::NoSources)?;
        let shared = NodeFiltered::from_fn(&self.links, |pin| farthest.contains_key(&pin));
        let mut earliest = Vec::new();
        for component in kosaraju_scc(&shared) {
            let members: HashSet<PinId> = component.iter().copied().collect();
            let mut entering = component
                .iter()
                .flat_map(|&pin| shared.neighbors_directed(pin, Incoming));
            if entering.all(|pin| members.contains(&pin)) {
                earliest.extend(component);
            }
        }
        let fewest = earliest.iter().map(|pin| farthest[pin]).min();
        earliest.retain(|pin| Some(farthest[pin]) == fewest);
        if let [only] = earliest.as_slice() {
            return Ok(Some(self.name(*only)));
        }
        let names = earliest
            .into_iter()
            .map(|pin| (Reverse(reached(&self.links, &[pin]).count_ones(..)), self.name(pin)));
        Ok(names.min().map(|(_, name)| name))
    }

    /// The pins of each strongly connected component with a cycle, in the order the graph holds its pins.
    pub fn loops(&self) -> Vec<Vec<&str>> {
        let mut loops = kosaraju_scc(&self.links);
        loops.retain(|pins| pins.len() > 1 || self.links.contains_edge(pins[0], pins[0]));
        for pins in &mut loops {
            pins.sort_unstable();
        }
        loops.sort_unstable();
        loops
            .into_iter()
            .map(|pins| pins.into_iter().map(|pin| self.name(pin)).collect())
            .collect()
    }

    /// Every simple path from *source* to *sink*; *interrupted* runs before each step.
    pub fn find_paths<E: From<SearchError>>(
        &self,
        source: &str,
        sink: &str,
        mut interrupted: impl FnMut() -> Result<(), E>,
    ) -> Result<Vec<Vec<ArcId>>, E> {
        let source = self.pin(source)?;
        let sink = self.pin(sink)?;
        if source == sink {
            return Ok(Vec::new());
        }
        let leads_to_sink = reached(Reversed(&self.links), &[sink]);
        let mut paths = Vec::new();
        let mut on_path = HashSet::from([source]);
        let mut arcs = Vec::new();
        let mut stack = vec![(source, self.links.edges(source))];
        while let Some((pin, edges)) = stack.last_mut() {
            interrupted()?;
            let Some(edge) = edges.next() else {
                on_path.remove(pin);
                stack.pop();
                arcs.pop();
                continue;
            };
            let child = edge.target();
            if child == sink {
                paths.push(arcs.iter().copied().chain([*edge.weight()]).collect());
            } else if leads_to_sink.contains(child.index()) && on_path.insert(child) {
                arcs.push(*edge.weight());
                stack.push((child, self.links.edges(child)));
            }
        }
        Ok(paths)
    }

    /// The path whose arc weights sum least; an arc *weight* gives None is left out.
    pub fn lightest_path<E: From<SearchError>>(
        &self,
        source: &str,
        sink: &str,
        mut weight: impl FnMut(ArcId) -> Result<Option<Number>, E>,
    ) -> Result<Option<WeighedPath>, E> {
        let source = self.pin(source)?;
        let sink = self.pin(sink)?;
        let mut settled = self.links.visit_map();
        let mut entered: HashMap<PinId, (Number, PinId, ArcId)> = HashMap::new();
        let mut pushed = 0_u64;
        let mut fringe = BinaryHeap::from([Reverse((Number::zero(), pushed, source))]);
        while let Some(Reverse((distance, _, pin))) = fringe.pop() {
            if pin == sink {
                let mut arcs = Vec::new();
                let mut pin = sink;
                while pin != source {
                    let (_, previous, arc) = &entered[&pin];
                    arcs.push(*arc);
                    pin = *previous;
                }
                arcs.reverse();
                return Ok(Some((distance, arcs)));
            }
            if settled.put(pin.index()) {
                continue;
            }
            for edge in self.links.edges(pin) {
                let (child, arc) = (edge.target(), *edge.weight());
                let Some(value) = weight(arc)? else {
                    continue;
                };
                if value.is_negative() {
                    return Err(SearchError::NegativeWeight {
                        source_pin: self.name(pin).to_owned(),
                        sink_pin: self.name(child).to_owned(),
                        weight: value,
                    }
                    .into());
                }
                let total = distance.add(&value);
                if settled.contains(child.index()) || entered.get(&child).is_some_and(|(held, ..)| total >= *held) {
                    continue;
                }
                entered.insert(child, (total.clone(), pin, arc));
                pushed += 1;
                fringe.push(Reverse((total, pushed, child)));
            }
        }
        Ok(None)
    }
}
