use super::{Adjacency, ArcId, LoopPlace, PinId, SearchError, TimingGraph, id};
use crate::number::Number;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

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
            positions[pin as usize] = id(position);
        }
        Self { order, positions }
    }

    pub fn position(&self, pin: PinId) -> Option<usize> {
        let position = self.positions[pin as usize];
        (position != OUTSIDE).then_some(position as usize)
    }
}

/// A path as the sum of its arc weights and its arcs.
pub type WeighedPath = (Number, Vec<ArcId>);

impl TimingGraph {
    /// Pins reached from *starts* inside *region*, *starts* included, in breadth-first order.
    fn reached(&self, adjacency: &Adjacency, starts: &[PinId], region: Option<&[bool]>) -> (Vec<PinId>, Vec<bool>) {
        let mut seen = vec![false; self.pins.len()];
        for &start in starts {
            seen[start as usize] = true;
        }
        let mut order = starts.to_vec();
        let mut next = 0;
        while let Some(&pin) = order.get(next) {
            next += 1;
            for link in adjacency.of(pin) {
                let neighbour = link.pin as usize;
                if !seen[neighbour] && region.is_none_or(|region| region[neighbour]) {
                    seen[neighbour] = true;
                    order.push(link.pin);
                }
            }
        }
        (order, seen)
    }

    /// Order the pins of *region* generation by generation from the pins of *first* no arc enters.
    fn generations(&self, pins: &[PinId], region: &[bool], first: &[PinId]) -> Result<Vec<PinId>, Vec<String>> {
        let mut waiting = vec![0_u32; self.pins.len()];
        for &pin in pins {
            let entering = self.incoming.of(pin).iter().filter(|l| region[l.pin as usize]);
            waiting[pin as usize] = id(entering.count());
        }
        let mut order: Vec<PinId> = first.iter().copied().filter(|&p| waiting[p as usize] == 0).collect();
        let mut next = 0;
        while let Some(&pin) = order.get(next) {
            next += 1;
            for link in self.outgoing.of(pin) {
                let child = link.pin as usize;
                if region[child] {
                    waiting[child] -= 1;
                    if waiting[child] == 0 {
                        order.push(link.pin);
                    }
                }
            }
        }
        if order.len() == pins.len() {
            Ok(order)
        } else {
            Err(self
                .cycle(region)
                .expect("a region without a topological order has a cycle"))
        }
    }

    /// Return the pins of the first cycle a depth-first search of *region* closes, in arc order.
    fn cycle(&self, region: &[bool]) -> Option<Vec<String>> {
        let mut seen = vec![false; self.pins.len()];
        let mut on_path = vec![false; self.pins.len()];
        for root in self.pin_ids() {
            if seen[root as usize] || !region[root as usize] {
                continue;
            }
            seen[root as usize] = true;
            on_path[root as usize] = true;
            let mut path = vec![(root, self.outgoing.of(root).iter())];
            while let Some((pin, links)) = path.last_mut() {
                let Some(link) = links.next() else {
                    on_path[*pin as usize] = false;
                    path.pop();
                    continue;
                };
                let child = link.pin as usize;
                if on_path[child] {
                    let cycle = path.iter().map(|(pin, _)| *pin).skip_while(|&pin| pin != link.pin);
                    return Some(cycle.map(|pin| self.name(pin).to_owned()).collect());
                }
                if region[child] && !seen[child] {
                    seen[child] = true;
                    on_path[child] = true;
                    path.push((link.pin, self.outgoing.of(link.pin).iter()));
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
        let (_, downstream) = self.reached(&self.outgoing, &[source], None);
        if !downstream[sink as usize] {
            return Ok(None);
        }
        let (pins, region) = self.reached(&self.incoming, &[sink], Some(&downstream));
        let order = self
            .generations(&pins, &region, &[source])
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
        let (pins, region) = self.reached(&self.outgoing, seeds, None);
        let order = self
            .generations(&pins, &region, seeds)
            .map_err(|cycle| SearchError::Loop {
                cycle,
                place: LoopPlace::Downstream { seeds: seeds.len() },
            })?;
        Ok(Cone::new(order, self.pins.len()))
    }

    pub(super) fn topological_order(&self) -> Result<Vec<PinId>, SearchError> {
        let pins: Vec<PinId> = self.pin_ids().collect();
        self.generations(&pins, &vec![true; pins.len()], &pins)
            .map_err(|cycle| SearchError::Loop {
                cycle,
                place: LoopPlace::WholeGraph,
            })
    }

    /// The pins downstream of *source*, itself first, following *positions* of a topological order.
    pub(super) fn cone_in_order(&self, source: PinId, positions: &[u32]) -> Cone {
        let (mut pins, _) = self.reached(&self.outgoing, &[source], None);
        pins.sort_unstable_by_key(|&pin| positions[pin as usize]);
        Cone::new(pins, self.pins.len())
    }

    pub(super) fn reaches(&self, source: PinId, sink: PinId) -> bool {
        self.reached(&self.outgoing, &[source], None).1[sink as usize]
    }

    /// Fewest-arc path from *source* to the nearest target, or None if none is reached.
    pub fn nearest_path(
        &self,
        source: &str,
        targets: &[String],
        reverse: bool,
    ) -> Result<Option<Vec<&str>>, SearchError> {
        let source = self.pin(source)?;
        let mut goal = vec![false; self.pins.len()];
        for target in targets {
            goal[self.pin(target)? as usize] = true;
        }
        if targets.is_empty() {
            return Err(SearchError::NoTargets);
        }
        let adjacency = if reverse { &self.incoming } else { &self.outgoing };
        let mut parents = vec![None; self.pins.len()];
        parents[source as usize] = Some(source);
        let mut queue = VecDeque::from([source]);
        let mut found = goal[source as usize].then_some(source);
        'search: while found.is_none() {
            let Some(pin) = queue.pop_front() else {
                return Ok(None);
            };
            for link in adjacency.of(pin) {
                if parents[link.pin as usize].is_some() {
                    continue;
                }
                parents[link.pin as usize] = Some(pin);
                if goal[link.pin as usize] {
                    found = Some(link.pin);
                    break 'search;
                }
                queue.push_back(link.pin);
            }
        }
        let mut path: Vec<PinId> =
            std::iter::successors(found, |&pin| parents[pin as usize].filter(|&parent| parent != pin)).collect();
        path.reverse();
        Ok(Some(path.into_iter().map(|pin| self.name(pin)).collect()))
    }

    /// Number of arcs on the fewest-arc path from *source* to each pin it reaches.
    fn hops(&self, source: PinId) -> Vec<Option<u32>> {
        let mut hops = vec![None; self.pins.len()];
        hops[source as usize] = Some(0);
        let mut queue = VecDeque::from([(source, 0)]);
        while let Some((pin, distance)) = queue.pop_front() {
            for link in self.outgoing.of(pin) {
                let hop = &mut hops[link.pin as usize];
                if hop.is_none() {
                    *hop = Some(distance + 1);
                    queue.push_back((link.pin, distance + 1));
                }
            }
        }
        hops
    }

    /// The earliest pin every one of *sources* reaches, as the Python API defines it.
    pub fn convergence_pin(&self, sources: &[String]) -> Result<Option<&str>, SearchError> {
        if sources.is_empty() {
            return Err(SearchError::NoSources);
        }
        let sources = sources.iter().map(|s| self.pin(s)).collect::<Result<Vec<_>, _>>()?;
        let mut farthest: Vec<Option<u32>> = vec![Some(0); self.pins.len()];
        for &source in &sources {
            for (farthest, hops) in farthest.iter_mut().zip(self.hops(source)) {
                *farthest = farthest.zip(hops).map(|(a, b)| a.max(b));
            }
        }
        let region: Vec<bool> = farthest.iter().map(Option::is_some).collect();
        let mut component = vec![OUTSIDE; self.pins.len()];
        let components = self.components(&region);
        for (index, members) in components.iter().enumerate() {
            for &pin in members {
                component[pin as usize] = id(index);
            }
        }
        let mut entered = vec![false; components.len()];
        for pin in self.pin_ids().filter(|&pin| region[pin as usize]) {
            for link in self.outgoing.of(pin) {
                let into = component[link.pin as usize];
                if into != component[pin as usize] {
                    entered[into as usize] = true;
                }
            }
        }
        let candidates: Vec<(u32, PinId)> = self
            .pin_ids()
            .filter_map(|pin| farthest[pin as usize].map(|cost| (cost, pin)))
            .filter(|&(_, pin)| !entered[component[pin as usize] as usize])
            .collect();
        let fewest = candidates.iter().map(|&(cost, _)| cost).min();
        let tied: Vec<PinId> = candidates
            .into_iter()
            .filter(|&(cost, _)| Some(cost) == fewest)
            .map(|(_, pin)| pin)
            .collect();
        if let [only] = tied.as_slice() {
            return Ok(Some(self.name(*only)));
        }
        Ok(tied
            .into_iter()
            .map(|pin| {
                (
                    Reverse(self.reached(&self.outgoing, &[pin], None).0.len()),
                    self.name(pin),
                )
            })
            .min()
            .map(|(_, name)| name))
    }

    /// Strongly connected components of *region* by Tarjan's algorithm, each as its root completes.
    fn components(&self, region: &[bool]) -> Vec<Vec<PinId>> {
        let pins = self.pins.len();
        let mut visited = vec![OUTSIDE; pins];
        let mut low = vec![0_u32; pins];
        let mut open = vec![false; pins];
        let mut stack = Vec::new();
        let mut components = Vec::new();
        let mut count = 0;
        for root in self.pin_ids() {
            if !region[root as usize] || visited[root as usize] != OUTSIDE {
                continue;
            }
            let mut path = vec![(root, 0)];
            while let Some(&mut (pin, ref mut next)) = path.last_mut() {
                let p = pin as usize;
                if *next == 0 {
                    visited[p] = count;
                    low[p] = count;
                    count += 1;
                    open[p] = true;
                    stack.push(pin);
                }
                if let Some(link) = self.outgoing.of(pin).get(*next) {
                    *next += 1;
                    let child = link.pin as usize;
                    if !region[child] {
                        continue;
                    }
                    if visited[child] == OUTSIDE {
                        path.push((link.pin, 0));
                    } else if open[child] {
                        low[p] = low[p].min(visited[child]);
                    }
                    continue;
                }
                path.pop();
                if let Some(&(parent, _)) = path.last() {
                    low[parent as usize] = low[parent as usize].min(low[p]);
                }
                if low[p] == visited[p] {
                    let start = stack
                        .iter()
                        .rposition(|&s| s == pin)
                        .expect("an open pin is on the stack");
                    let members = stack.split_off(start);
                    for &member in &members {
                        open[member as usize] = false;
                    }
                    components.push(members);
                }
            }
        }
        components
    }

    /// The pins of each strongly connected component with a cycle.
    pub fn loops(&self) -> Vec<Vec<&str>> {
        let loops_to_itself = |pin: PinId| self.outgoing.of(pin).iter().any(|link| link.pin == pin);
        self.components(&vec![true; self.pins.len()])
            .into_iter()
            .filter(|members| members.len() > 1 || loops_to_itself(members[0]))
            .map(|members| members.into_iter().map(|pin| self.name(pin)).collect())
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
        let (_, leads_to_sink) = self.reached(&self.incoming, &[sink], None);
        let mut paths = Vec::new();
        let mut on_path = vec![false; self.pins.len()];
        on_path[source as usize] = true;
        let mut arcs = Vec::new();
        let mut stack = vec![(source, self.outgoing.of(source).iter())];
        while let Some((pin, links)) = stack.last_mut() {
            interrupted()?;
            let Some(link) = links.next() else {
                on_path[*pin as usize] = false;
                stack.pop();
                arcs.pop();
                continue;
            };
            if link.pin == sink {
                paths.push(arcs.iter().copied().chain([link.arc]).collect());
            } else if leads_to_sink[link.pin as usize] && !on_path[link.pin as usize] {
                on_path[link.pin as usize] = true;
                arcs.push(link.arc);
                stack.push((link.pin, self.outgoing.of(link.pin).iter()));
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
        let mut settled = vec![false; self.pins.len()];
        let mut nearest: Vec<Option<Number>> = vec![None; self.pins.len()];
        let mut through: Vec<Option<(PinId, ArcId, Number)>> = vec![None; self.pins.len()];
        let mut pushed = 0_u64;
        let mut fringe = BinaryHeap::from([Reverse((Number::zero(), pushed, source))]);
        while let Some(Reverse((distance, _, pin))) = fringe.pop() {
            if pin == sink {
                break;
            }
            if std::mem::replace(&mut settled[pin as usize], true) {
                continue;
            }
            for parallel in self.outgoing.of(pin).chunk_by(|a, b| a.pin == b.pin) {
                let Some((value, arc)) = self.lightest_arc(parallel.iter().map(|link| link.arc), &mut weight)? else {
                    continue;
                };
                let child = parallel[0].pin;
                let total = distance.add(&value);
                let held = &mut nearest[child as usize];
                if settled[child as usize] || held.as_ref().is_some_and(|held| total >= *held) {
                    continue;
                }
                *held = Some(total.clone());
                through[child as usize] = Some((pin, arc, value));
                pushed += 1;
                fringe.push(Reverse((total, pushed, child)));
            }
        }
        if source != sink && through[sink as usize].is_none() {
            return Ok(None);
        }
        let mut steps = Vec::new();
        let mut pin = sink;
        while pin != source {
            let (previous, arc, value) = through[pin as usize].take().expect("a reached pin has an arc into it");
            steps.push((arc, value));
            pin = previous;
        }
        steps.reverse();
        let total = steps.iter().fold(Number::zero(), |total, (_, value)| total.add(value));
        Ok(Some((total, steps.into_iter().map(|(arc, _)| arc).collect())))
    }

    fn lightest_arc<E: From<SearchError>>(
        &self,
        arcs: impl Iterator<Item = ArcId>,
        weight: &mut impl FnMut(ArcId) -> Result<Option<Number>, E>,
    ) -> Result<Option<(Number, ArcId)>, E> {
        let mut best: Option<(Number, ArcId)> = None;
        for arc in arcs {
            let Some(value) = weight(arc)? else {
                continue;
            };
            if value.is_negative() {
                return Err(SearchError::NegativeWeight {
                    source_pin: self.arc(arc).source.clone(),
                    sink_pin: self.arc(arc).sink.clone(),
                    weight: value,
                }
                .into());
            }
            if best.as_ref().is_none_or(|(held, _)| value < *held) {
                best = Some((value, arc));
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::{graph, shown};
    use rstest::rstest;

    #[rstest]
    #[case::none("a>b=1 b>c=1", &[])]
    #[case::cycle("a>b=1 b>c=1 c>b=1", &["b c"])]
    #[case::arc_to_itself("a>b=1 b>b=1", &["b"])]
    fn loops_are_the_cyclic_components(#[case] arcs: &str, #[case] expected: &[&str]) {
        let graph = graph(arcs);
        let found: Vec<String> = graph
            .loops()
            .into_iter()
            .map(|mut pins| {
                pins.sort_unstable();
                pins.join(" ")
            })
            .collect();
        assert_eq!(found, expected);
    }

    #[rstest]
    #[case::branches("a>b=1 a>c=1 b>d=1 c>d=1", &["a>b b>d", "a>c c>d"])]
    #[case::a_loop_is_not_repeated("a>b=1 b>a=1 b>b=1 b>d=1", &["a>b b>d"])]
    #[case::unconnected("a>b=1 c>d=1", &[])]
    fn find_paths_gives_every_simple_path(#[case] arcs: &str, #[case] expected: &[&str]) {
        let graph = graph(arcs);
        let paths = graph
            .find_paths("a", "d", || Ok::<_, SearchError>(()))
            .expect("both pins exist");
        let paths: Vec<String> = paths.iter().map(|path| shown(&graph, path)).collect();
        assert_eq!(paths, expected);
    }

    #[rstest]
    #[case::stops_at_once(0)]
    #[case::stops_later(2)]
    fn find_paths_ends_when_interrupted(#[case] steps: usize) {
        let mut left = steps;
        let interrupted = || match left.checked_sub(1) {
            Some(fewer) => {
                left = fewer;
                Ok(())
            }
            None => Err(SearchError::NoSeeds),
        };
        let found = graph("a>b=1 b>c=1 c>d=1").find_paths("a", "d", interrupted);
        assert_eq!(found, Err(SearchError::NoSeeds));
    }
}
