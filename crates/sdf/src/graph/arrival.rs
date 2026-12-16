use super::search::Cone;
use super::{ArcId, PinId, RegisterInput, SearchError, TimingGraph, id};
use crate::enums::{Corner, EdgeSelect, Transition};
use crate::number::Number;
use crate::values::{DelayValues, RvalueCount, Values};
use bigdecimal::num_bigint::BigUint;
use petgraph::Direction::Incoming;
use petgraph::visit::EdgeRef;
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

/// The arrival at each pin of a cone, in the order of the cone.
type Pass = Vec<Option<Arrival>>;

/// The latest or earliest arrival at each pin a set of seeds reaches.
#[derive(Debug)]
pub struct PinArrivals {
    graph: Arc<TimingGraph>,
    cone: Cone,
    passes: Vec<(Transition, Pass)>,
    extremes: Vec<Option<usize>>,
}

impl PinArrivals {
    /// Each reached pin with its arrival and the transition that gives it.
    pub fn extremes(&self) -> impl Iterator<Item = (&str, &Number, Transition)> {
        let pins = self.cone.order.iter().zip(&self.extremes).enumerate();
        pins.filter_map(|(position, (&pin, &extreme))| {
            let (transition, pass) = &self.passes[extreme?];
            let arrival = pass[position].as_ref().expect("the extreme pass reached the pin");
            Some((self.graph.name(pin), &arrival.time, *transition))
        })
    }

    /// The seeds and every pin downstream of them in topological order.
    pub fn order(&self) -> impl ExactSizeIterator<Item = &str> {
        self.cone.order.iter().map(|&pin| self.graph.name(pin))
    }

    /// The arcs from a seed to *pin* that give its arrival, or None if it has none.
    pub fn path(&self, pin: &str) -> Option<Vec<ArcId>> {
        let pin = self.graph.pin(pin).ok()?;
        let (_, pass) = &self.passes[self.extremes[self.cone.position(pin)?]?];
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

    /// Relax the arcs into each pin of *cone*; of equal arrivals the seed, then the first arc stays.
    fn relax(
        &self,
        seeds: &[(PinId, Number)],
        cone: &Cone,
        transition: Transition,
        corner: Corner,
        extreme: Extreme,
    ) -> Pass {
        let mut pass = Pass::new();
        pass.resize_with(cone.order.len(), || None);
        for (pin, time) in seeds {
            let position = cone.position(*pin).expect("a seed is in its own cone");
            pass[position] = Some(Arrival {
                time: time.clone(),
                through: None,
            });
        }
        for (position, &pin) in cone.order.iter().enumerate() {
            let mut held = pass[position].take();
            for edge in self.links.edges_directed(pin, Incoming) {
                let Some(before) = cone.position(edge.source()).and_then(|source| pass[source].as_ref()) else {
                    continue;
                };
                let arc = *edge.weight();
                let Some(delay) = transition_delay(&self.arc(arc).delay, transition, corner) else {
                    continue;
                };
                let time = before.time.add(delay);
                if held.as_ref().is_none_or(|held| extreme.prefers(&time, &held.time)) {
                    held = Some(Arrival {
                        time,
                        through: Some(arc),
                    });
                }
            }
            pass[position] = held;
        }
        pass
    }

    fn backtrack(&self, pass: &Pass, cone: &Cone, mut pin: PinId) -> Vec<ArcId> {
        let mut arcs = Vec::new();
        while let Some(arc) = cone
            .position(pin)
            .and_then(|position| pass[position].as_ref())
            .expect("a path runs over reached pins")
            .through
        {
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
                let Some(arrival) = cone.position(*end).and_then(|position| pass[position].as_ref()) else {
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
        let extremes = (0..cone.order.len())
            .map(|position| {
                let arrivals = passes.iter().enumerate();
                let reached = arrivals.filter_map(|(index, (_, pass))| Some((index, &pass[position].as_ref()?.time)));
                let best = reached.reduce(|held, next| if extreme.prefers(next.1, held.1) { next } else { held });
                best.map(|(index, _)| index)
            })
            .collect();
        Ok(PinArrivals {
            graph: Arc::clone(self),
            cone,
            passes,
            extremes,
        })
    }

    /// Count the paths from *source* to each pin of *cone*, parallel arcs separately.
    fn path_counts(&self, source: PinId, cone: &Cone) -> Vec<BigUint> {
        let mut counts: Vec<BigUint> = Vec::with_capacity(cone.order.len());
        for &pin in &cone.order {
            let entering = self.links.neighbors_directed(pin, Incoming);
            let paths = entering
                .filter_map(|before| counts.get(cone.position(before)?))
                .sum::<BigUint>();
            counts.push(if pin == source { BigUint::from(1_u8) } else { paths });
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
                    .filter_map(|pass| pass[position].as_ref().map(|arrival| &arrival.time))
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
                    positions[pin.index()] = id(position);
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
