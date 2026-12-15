use super::search::Cone;
use super::{ArcId, PinId, RegisterInput, SearchError, TimingGraph, id};
use crate::enums::{Corner, EdgeSelect, Transition};
use crate::number::Number;
use crate::values::{DelayValues, RvalueCount, Values};
use bigdecimal::num_bigint::BigUint;
use std::cmp::Ordering;
use std::sync::Arc;
use strum::IntoEnumIterator;

const fn times_x(transition: Transition) -> bool {
    transition as usize >= 6
}

/// Whether a search keeps the latest or the earliest arrival.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extreme {
    Latest,
    Earliest,
}

impl Extreme {
    fn prefers(self, candidate: &Number, held: &Number) -> bool {
        match self {
            Self::Latest => candidate > held,
            Self::Earliest => candidate < held,
        }
    }

    /// The transitions whose extreme paths together give the *edge* extreme.
    fn transitions(self, edge: EdgeSelect) -> Result<Vec<Transition>, SearchError> {
        match (edge, self) {
            (EdgeSelect::Rise, _) => Ok(vec![Transition::T01]),
            (EdgeSelect::Fall, _) => Ok(vec![Transition::T10]),
            (EdgeSelect::Worst, Self::Latest) | (EdgeSelect::Best, Self::Earliest) => Ok(Transition::iter().collect()),
            (EdgeSelect::Best, Self::Latest) => Err(SearchError::BestOfLongest),
            (EdgeSelect::Worst, Self::Earliest) => Err(SearchError::WorstOfShortest),
        }
    }
}

/// The extreme path between two pins, as its delay and its arcs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtremePath {
    pub delay: Number,
    pub arcs: Vec<ArcId>,
}

/// The critical delay and the number of paths of one connected source and sink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointPair {
    pub source: PinId,
    pub sink: PinId,
    pub critical_delay: Option<Number>,
    pub path_count: BigUint,
}

/// The setup and hold requirement a pin that feeds a register input meets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterInputTiming {
    pub setup: Option<Number>,
    pub hold: Option<Number>,
}

#[derive(Debug)]
struct Arrival {
    time: Number,
    through: Option<ArcId>,
}

/// One relaxation pass over a cone, with the pins in the order it reached them.
#[derive(Debug)]
struct Pass {
    arrivals: Vec<Option<Arrival>>,
    reached: Vec<PinId>,
}

impl Pass {
    fn at(&self, cone: &Cone, pin: PinId) -> Option<&Arrival> {
        self.arrivals[cone.position(pin)?].as_ref()
    }
}

/// The latest or earliest arrival at each pin a set of seeds reaches.
#[derive(Debug)]
pub struct PinArrivals {
    graph: Arc<TimingGraph>,
    cone: Cone,
    passes: Vec<(Transition, Pass)>,
    extremes: Vec<Option<usize>>,
    reached: Vec<PinId>,
}

impl PinArrivals {
    /// Each reached pin with its arrival and the transition that gives it.
    pub fn extremes(&self) -> impl Iterator<Item = (&str, &Number, Transition)> {
        self.reached.iter().map(|&pin| {
            let (transition, pass) = self.extreme_pass(pin).expect("a reached pin has an extreme");
            let arrival = pass.at(&self.cone, pin).expect("the extreme pass reached the pin");
            (self.graph.name(pin), &arrival.time, *transition)
        })
    }

    fn extreme_pass(&self, pin: PinId) -> Option<&(Transition, Pass)> {
        self.extremes[self.cone.position(pin)?].map(|pass| &self.passes[pass])
    }

    /// The seeds and every pin downstream of them in topological order.
    pub fn order(&self) -> impl ExactSizeIterator<Item = &str> {
        self.cone.order.iter().map(|&pin| self.graph.name(pin))
    }

    /// The arcs from a seed to *pin* that give its arrival, or None if it has none.
    pub fn path(&self, pin: &str) -> Option<Vec<ArcId>> {
        let pin = self.graph.pin(pin).ok()?;
        let (_, pass) = self.extreme_pass(pin)?;
        Some(self.graph.backtrack(pass, &self.cone, pin))
    }

    pub const fn graph(&self) -> &Arc<TimingGraph> {
        &self.graph
    }
}

fn transition_delay(delay: &DelayValues, transition: Transition, corner: Corner) -> Option<&Number> {
    if times_x(transition) && delay.count() != RvalueCount::Twelve {
        return None;
    }
    delay
        .for_transition(transition)
        .expect("only the X transitions need 12 rvalues")
        .at(corner)
}

fn largest(limits: &[Values], corner: Corner) -> Option<&Number> {
    limits
        .iter()
        .filter_map(|limit| limit.at(corner))
        .reduce(|held, value| if value > held { value } else { held })
}

impl TimingGraph {
    fn timed_transitions(&self, edge: EdgeSelect, extreme: Extreme) -> Result<Vec<Transition>, SearchError> {
        let mut transitions = extreme.transitions(edge)?;
        transitions.retain(|&transition| self.times_x || !times_x(transition));
        Ok(transitions)
    }

    /// Relax the arcs of *cone* in order; of equal arrivals the first relaxed stays.
    fn relax(
        &self,
        seeds: &[(PinId, Number)],
        cone: &Cone,
        transition: Transition,
        corner: Corner,
        extreme: Extreme,
    ) -> Pass {
        let mut arrivals: Vec<Option<Arrival>> = Vec::new();
        arrivals.resize_with(cone.order.len(), || None);
        let mut reached = Vec::with_capacity(cone.order.len());
        for (pin, time) in seeds {
            let position = cone.position(*pin).expect("a seed is in its own cone");
            arrivals[position] = Some(Arrival {
                time: time.clone(),
                through: None,
            });
            reached.push(*pin);
        }
        for (position, &pin) in cone.order.iter().enumerate() {
            let (done, ahead) = arrivals.split_at_mut(position + 1);
            let Some(Arrival { time, .. }) = &done[position] else {
                continue;
            };
            for link in self.outgoing.of(pin) {
                let Some(sink) = cone.position(link.pin).filter(|&sink| sink > position) else {
                    continue;
                };
                let Some(delay) = transition_delay(&self.arc(link.arc).delay, transition, corner) else {
                    continue;
                };
                let candidate = time.add(delay);
                let held = &mut ahead[sink - position - 1];
                match held {
                    Some(held) if !extreme.prefers(&candidate, &held.time) => continue,
                    Some(_) => {}
                    None => reached.push(link.pin),
                }
                *held = Some(Arrival {
                    time: candidate,
                    through: Some(link.arc),
                });
            }
        }
        Pass { arrivals, reached }
    }

    fn backtrack(&self, pass: &Pass, cone: &Cone, mut pin: PinId) -> Vec<ArcId> {
        let mut arcs = Vec::new();
        while let Some(arc) = pass.at(cone, pin).expect("a path runs over reached pins").through {
            arcs.push(arc);
            pin = self
                .pin(&self.arc(arc).source)
                .expect("the graph holds the pins of its arcs");
        }
        arcs.reverse();
        arcs
    }

    /// The slowest or fastest path with a value, by way of *through* if given.
    pub fn extreme_path(
        &self,
        source: &str,
        sink: &str,
        through: Option<&str>,
        corner: Corner,
        edge: EdgeSelect,
        extreme: Extreme,
    ) -> Result<Option<ExtremePath>, SearchError> {
        let transitions = self.timed_transitions(edge, extreme)?;
        let stops = [Some(source), through, Some(sink)]
            .into_iter()
            .flatten()
            .map(|pin| self.pin(pin))
            .collect::<Result<Vec<_>, _>>()?;
        let mut legs = Vec::with_capacity(2);
        for ends in stops.windows(2) {
            let Some(cone) = self.cone_between(ends[0], ends[1])? else {
                return Ok(None);
            };
            legs.push((ends[0], ends[1], cone));
        }
        let mut found: Option<ExtremePath> = None;
        'transitions: for transition in transitions {
            let mut delay = Number::zero();
            let mut arcs = Vec::new();
            for (start, end, cone) in &legs {
                let pass = self.relax(&[(*start, Number::zero())], cone, transition, corner, extreme);
                let Some(arrival) = pass.at(cone, *end) else {
                    continue 'transitions;
                };
                delay = delay.add(&arrival.time);
                arcs.extend(self.backtrack(&pass, cone, *end));
            }
            if found.as_ref().is_none_or(|held| extreme.prefers(&delay, &held.delay)) {
                found = Some(ExtremePath { delay, arcs });
            }
        }
        Ok(found)
    }

    /// The extreme arrival at every pin downstream of *seeds*, each starting at its own time.
    pub fn arrivals(
        self: &Arc<Self>,
        seeds: &[(String, Number)],
        corner: Corner,
        edge: EdgeSelect,
        extreme: Extreme,
    ) -> Result<PinArrivals, SearchError> {
        if seeds.is_empty() {
            return Err(SearchError::NoSeeds);
        }
        let seeds = seeds
            .iter()
            .map(|(pin, time)| Ok((self.pin(pin)?, time.clone())))
            .collect::<Result<Vec<_>, _>>()?;
        let transitions = self.timed_transitions(edge, extreme)?;
        let cone = self.cone_below(&seeds.iter().map(|&(pin, _)| pin).collect::<Vec<_>>())?;
        let passes: Vec<(Transition, Pass)> = transitions
            .into_iter()
            .map(|transition| (transition, self.relax(&seeds, &cone, transition, corner, extreme)))
            .collect();
        let mut extremes: Vec<Option<usize>> = vec![None; cone.order.len()];
        let mut reached = Vec::with_capacity(cone.order.len());
        for (index, (_, pass)) in passes.iter().enumerate() {
            for &pin in &pass.reached {
                let position = cone.position(pin).expect("a reached pin is in the cone");
                let time = |pass: usize| {
                    let arrival = passes[pass].1.arrivals[position].as_ref();
                    &arrival.expect("the pass reached the pin").time
                };
                match extremes[position] {
                    Some(held) if !extreme.prefers(time(index), time(held)) => {}
                    held => {
                        if held.is_none() {
                            reached.push(pin);
                        }
                        extremes[position] = Some(index);
                    }
                }
            }
        }
        Ok(PinArrivals {
            graph: Arc::clone(self),
            cone,
            passes,
            extremes,
            reached,
        })
    }

    /// Count the paths from *source* to each pin of *cone*, parallel arcs separately.
    fn path_counts(&self, source: PinId, cone: &Cone) -> Vec<BigUint> {
        let mut counts = vec![BigUint::ZERO; cone.order.len()];
        counts[cone.position(source).expect("a source is in its own cone")] = BigUint::from(1_u8);
        for (position, &pin) in cone.order.iter().enumerate() {
            let (done, ahead) = counts.split_at_mut(position + 1);
            for sink in self.outgoing.of(pin).iter().filter_map(|link| cone.position(link.pin)) {
                ahead[sink - position - 1] += &done[position];
            }
        }
        counts
    }

    /// Every connected pair of *sources* and *sinks*, slowest first and pairs without a value last.
    pub fn endpoint_pairs<E: From<SearchError>>(
        &self,
        sources: Option<&[String]>,
        sinks: Option<&[String]>,
        corner: Corner,
        edge: EdgeSelect,
        mut interrupted: impl FnMut() -> Result<(), E>,
    ) -> Result<Vec<EndpointPair>, E> {
        let transitions = self.timed_transitions(edge, Extreme::Latest)?;
        let order = self.topological_order();
        let ends = |given: Option<&[String]>, default: fn(&Self) -> Vec<&str>| match given {
            Some(pins) => pins.iter().map(|pin| self.pin(pin)).collect::<Result<Vec<_>, _>>(),
            None => {
                let pins = default(self);
                match &order {
                    Err(no_order) if pins.is_empty() => Err(no_order.clone()),
                    _ => pins.into_iter().map(|pin| self.pin(pin)).collect(),
                }
            }
        };
        let sources = ends(sources, Self::startpoints)?;
        let sinks = ends(sinks, Self::endpoints)?;
        let mut pairs = Vec::new();
        let mut add = |source: PinId, sinks: &[PinId], cone: &Cone| {
            let counts = self.path_counts(source, cone);
            let seeds = [(source, Number::zero())];
            let passes: Vec<Pass> = transitions
                .iter()
                .map(|&transition| self.relax(&seeds, cone, transition, corner, Extreme::Latest))
                .collect();
            for &sink in sinks {
                let Some(position) = cone.position(sink).filter(|_| sink != source) else {
                    continue;
                };
                let critical_delay = passes
                    .iter()
                    .filter_map(|pass| pass.arrivals[position].as_ref().map(|arrival| &arrival.time))
                    .reduce(|held, time| if time > held { time } else { held });
                pairs.push(EndpointPair {
                    source,
                    sink,
                    critical_delay: critical_delay.cloned(),
                    path_count: counts[position].clone(),
                });
            }
        };
        match order {
            Ok(order) => {
                let mut positions = vec![0; order.len()];
                for (position, &pin) in order.iter().enumerate() {
                    positions[pin as usize] = id(position);
                }
                for &source in &sources {
                    interrupted()?;
                    add(source, &sinks, &self.cone_in_order(source, &positions));
                }
            }
            Err(_) => {
                for &source in &sources {
                    for &sink in sinks.iter().filter(|&&sink| sink != source) {
                        interrupted()?;
                        if let Some(cone) = self.cone_between(source, sink)? {
                            add(source, &[sink], &cone);
                        }
                    }
                }
            }
        }
        pairs.sort_by(|a, b| match (&a.critical_delay, &b.critical_delay) {
            (Some(a), Some(b)) => b.cmp(a),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        });
        Ok(pairs)
    }

    fn extreme_arrival(
        &self,
        source: &str,
        sink: &str,
        corner: Corner,
        extreme: Extreme,
    ) -> Result<Option<Number>, SearchError> {
        let edge = match extreme {
            Extreme::Latest => EdgeSelect::Worst,
            Extreme::Earliest => EdgeSelect::Best,
        };
        let path = self.extreme_path(source, sink, None, corner, edge, extreme)?;
        Ok(path.map(|path| path.delay))
    }

    /// The setup and hold requirement at *source*, or None if a register pin is not reached.
    pub fn register_input_timing(
        &self,
        source: &str,
        clock: &str,
        register: &RegisterInput,
        late: Corner,
        early: Corner,
    ) -> Result<Option<RegisterInputTiming>, SearchError> {
        let source_pin = self.pin(source)?;
        let clock_pin = self.pin(clock)?;
        let data_pin = self.pin(&register.data)?;
        let register_clock = self.pin(&register.clock)?;
        let data = self.data_paths();
        let clocks = self.clock_paths();
        if !data.reaches(source_pin, data_pin) || !clocks.reaches(clock_pin, register_clock) {
            return Ok(None);
        }
        let late_data = data.extreme_arrival(source, &register.data, late, Extreme::Latest)?;
        let early_data = data.extreme_arrival(source, &register.data, early, Extreme::Earliest)?;
        let late_clock = clocks.extreme_arrival(clock, &register.clock, late, Extreme::Latest)?;
        let early_clock = clocks.extreme_arrival(clock, &register.clock, early, Extreme::Earliest)?;
        let setup = largest(&register.setup, late);
        let hold = largest(&register.hold, late);
        Ok(Some(RegisterInputTiming {
            setup: setup
                .zip(late_data)
                .zip(early_clock)
                .map(|((setup, data), clock)| data.add(setup).sub(&clock)),
            hold: hold
                .zip(late_clock)
                .zip(early_data)
                .map(|((hold, clock), data)| hold.add(&clock).sub(&data)),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::{graph, shown};
    use rstest::rstest;

    fn extreme(arcs: &str, sink: &str, extreme: Extreme) -> Result<Option<(String, String)>, SearchError> {
        let graph = graph(arcs);
        let path = graph.extreme_path("a", sink, None, Corner::Typ, EdgeSelect::Rise, extreme)?;
        Ok(path.map(|path| (path.delay.to_string(), shown(&graph, &path.arcs))))
    }

    #[rstest]
    #[case::latest("a>b=1 b>d=5 a>c=2 c>d=1", Extreme::Latest, "6", "a>b b>d")]
    #[case::earliest("a>b=1 b>d=5 a>c=2 c>d=1", Extreme::Earliest, "3", "a>c c>d")]
    #[case::a_tie_keeps_the_first("a>b=1 a>c=1 b>d=1 c>d=1", Extreme::Latest, "2", "a>b b>d")]
    fn extreme_path_sums_its_arcs(#[case] arcs: &str, #[case] side: Extreme, #[case] delay: &str, #[case] path: &str) {
        assert_eq!(extreme(arcs, "d", side), Ok(Some((delay.to_owned(), path.to_owned()))));
    }

    #[rstest]
    #[case::loop_on_the_way("a>b=1 b>c=1 c>b=1 c>d=1", true)]
    #[case::loop_off_the_way("a>d=1 a>b=1 b>c=1 c>b=1", false)]
    fn a_loop_between_the_pins_is_an_error(#[case] arcs: &str, #[case] fails: bool) {
        let found = extreme(arcs, "d", Extreme::Latest);
        assert_eq!(matches!(found, Err(SearchError::Loop { .. })), fails);
    }

    #[rstest]
    #[case::latest(Extreme::Latest)]
    #[case::earliest(Extreme::Earliest)]
    fn an_arc_from_the_source_to_itself_changes_nothing(#[case] side: Extreme) {
        assert_eq!(extreme("a>a=1 a>b=1", "a", side), extreme("a>b=1", "a", side));
    }

    #[rstest]
    #[case::later_seed_wins("a>c=1 b>c=1", &[("a", "0"), ("b", "5")], "c", "6", "b>c")]
    #[case::seed_downstream_of_a_seed("a>b=1 b>c=1", &[("a", "0"), ("b", "0")], "c", "2", "a>b b>c")]
    fn arrivals_start_at_the_seed_times(
        #[case] arcs: &str,
        #[case] seeds: &[(&str, &str)],
        #[case] pin: &str,
        #[case] time: &str,
        #[case] path: &str,
    ) {
        let graph = Arc::new(graph(arcs));
        let seeds: Vec<_> = seeds
            .iter()
            .map(|&(pin, time)| (pin.to_owned(), time.parse().expect("a number")))
            .collect();
        let arrivals = graph
            .arrivals(&seeds, Corner::Typ, EdgeSelect::Rise, Extreme::Latest)
            .expect("the graph has no loop");
        let (_, found, _) = arrivals
            .extremes()
            .find(|(name, ..)| *name == pin)
            .expect("the pin is reached");
        assert_eq!(found.to_string(), time);
        assert_eq!(shown(&graph, &arrivals.path(pin).expect("the pin has a path")), path);
    }
}
