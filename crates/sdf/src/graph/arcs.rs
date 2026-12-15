use crate::entries::{ArcKey, CondPairCheck, CondPairKind, Device, Entry, LimitCheck, LimitCheckKind, Pin, PortDelay};
use crate::enums::{DelayMode, Divider, EntryType};
use crate::error::DelayArithmeticError;
use crate::file::SdfFile;
use crate::repr::python_repr;
use crate::values::{DelayValues, Values};
use indexmap::{IndexMap, IndexSet};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimingArc {
    pub source: String,
    pub sink: String,
    pub delay: DelayValues,
    pub entry_type: EntryType,
    pub cell_type: String,
    pub instance: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterInput {
    pub data: String,
    pub clock: String,
    pub setup: Vec<Values>,
    pub hold: Vec<Values>,
}

/// Arcs and registers of a timing graph, in the order the entries bring them in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimingArcs {
    pub arcs: Vec<TimingArc>,
    pub register_inputs: Vec<RegisterInput>,
    pub register_instances: IndexSet<String>,
    pub register_data: IndexSet<String>,
    pub register_clocks: IndexSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraphError {
    #[error(
        "Cell {} uses (INSTANCE *), which matches every instance of the cell type rather than naming one, so its \
         pins have no place in the timing graph. Expand the wildcard into concrete INSTANCE paths first.",
        python_repr(cell_type)
    )]
    WildcardInstance { cell_type: String },
    #[error(
        "INCREMENT {key} has no earlier ABSOLUTE entry for the same arc to add to. Write the ABSOLUTE delay before \
         the INCREMENT."
    )]
    IncrementArcWithoutBase { key: Box<ArcKey> },
    #[error(
        "INCREMENT PORT {} has no INTERCONNECT arc into the pin and no earlier ABSOLUTE PORT to add to. Write the \
         ABSOLUTE delay first.",
        python_repr(pin)
    )]
    IncrementPortWithoutBase { pin: String },
    #[error(
        "INCREMENT DEVICE in instance {} has no earlier IOPATH arc to add to. Write the IOPATH entries before the \
         DEVICE.",
        python_repr(instance)
    )]
    IncrementDeviceWithoutBase { instance: String },
    #[error(
        "{key} in instance {} carries a COND, but IEEE 1497 conditions only IOPATH delays, so the arcs it would act \
         on are undefined. Remove the COND or write the delay as an IOPATH.",
        python_repr(instance)
    )]
    ConditionalPinDelay { key: Box<ArcKey>, instance: String },
    #[error(
        "{key} in instance {} times every source to every load of its net, but the graph holds pins and arcs, not \
         nets. Write the net as INTERCONNECT entries, one per load.",
        python_repr(instance)
    )]
    NetDelay { key: Box<ArcKey>, instance: String },
    #[error(
        "DEVICE delay of {} has no IOPATH arc to apply to, and SDF does not name the cell inputs it times. Write \
         IOPATH entries for the cell.",
        device_place(instance, output.as_deref())
    )]
    UnplacedDevice { instance: String, output: Option<String> },
    #[error(transparent)]
    Arithmetic(#[from] DelayArithmeticError),
}

fn device_place(instance: &str, output: Option<&str>) -> String {
    match output {
        Some(output) if !output.is_empty() => format!("output {}", python_repr(output)),
        _ => format!("instance {}", python_repr(instance)),
    }
}

fn uniform_delay(values: Values) -> DelayValues {
    DelayValues::of([values]).expect("one rvalue is a legal delay")
}

fn qualify(instance: &str, pin: &str, divider: Divider) -> String {
    if instance.is_empty() {
        pin.to_owned()
    } else {
        format!("{instance}{divider}{pin}")
    }
}

fn qualify_key(mut key: ArcKey, instance: &str, divider: Divider) -> ArcKey {
    for pin in &mut key.pins {
        let port = match pin {
            Pin::Port(p) => &mut p.port,
            Pin::Timing(p) => &mut p.port,
        };
        *port = qualify(instance, port, divider);
    }
    key.mode = None;
    key
}

#[derive(Default)]
struct ArcTable {
    arcs: IndexMap<ArcKey, TimingArc>,
    into: HashMap<(EntryType, String), Vec<usize>>,
    iopaths_of: HashMap<String, Vec<usize>>,
}

impl ArcTable {
    fn put(&mut self, key: ArcKey, arc: TimingArc, mode: DelayMode) -> Result<(), GraphError> {
        if let Some(index) = self.arcs.get_index_of(&key) {
            return self.apply(&[index], &arc.delay, mode);
        }
        if mode == DelayMode::Increment {
            return Err(GraphError::IncrementArcWithoutBase { key: Box::new(key) });
        }
        let index = self.arcs.len();
        self.into
            .entry((arc.entry_type, arc.sink.clone()))
            .or_default()
            .push(index);
        if arc.entry_type == EntryType::Iopath {
            self.iopaths_of.entry(arc.instance.clone()).or_default().push(index);
        }
        self.arcs.insert(key, arc);
        Ok(())
    }

    fn apply(&mut self, indices: &[usize], delay: &DelayValues, mode: DelayMode) -> Result<(), GraphError> {
        for &index in indices {
            let arc = &mut self.arcs[index];
            arc.delay = match mode {
                DelayMode::Absolute => delay.clone(),
                DelayMode::Increment => arc.delay.add(delay)?,
            };
        }
        Ok(())
    }

    fn entering(&self, entry_type: EntryType, pin: &str) -> Vec<usize> {
        self.into
            .get(&(entry_type, pin.to_owned()))
            .cloned()
            .unwrap_or_default()
    }

    fn device_arcs(&self, instance: &str, output: Option<&str>) -> Vec<usize> {
        match output {
            Some(output) => self.entering(EntryType::Iopath, output),
            None => self.iopaths_of.get(instance).cloned().unwrap_or_default(),
        }
    }
}

struct CheckLimits {
    setup: Option<Values>,
    hold: Option<Values>,
}

#[derive(Clone, Copy)]
struct Scope<'a> {
    cell_type: &'a str,
    instance: &'a str,
    divider: Divider,
}

impl Scope<'_> {
    fn pin(&self, port: &str) -> String {
        qualify(self.instance, port, self.divider)
    }

    fn arc(&self, source: &str, sink: &str, delay: DelayValues, entry_type: EntryType) -> TimingArc {
        TimingArc {
            source: self.pin(source),
            sink: self.pin(sink),
            delay,
            entry_type,
            cell_type: self.cell_type.to_owned(),
            instance: self.instance.to_owned(),
        }
    }
}

/// Turns delay entries and register checks into timing arcs, one entry at a time.
pub struct TimingArcsBuilder {
    divider: Divider,
    traverse_registers: bool,
    table: ArcTable,
    register_arcs: IndexMap<ArcKey, TimingArc>,
    checks: IndexMap<(String, String), IndexMap<ArcKey, CheckLimits>>,
    register_instances: IndexSet<String>,
    register_data: IndexSet<String>,
    register_clocks: IndexSet<String>,
    absolute_ports: HashSet<String>,
    devices: Vec<(String, Option<String>)>,
}

/// Takes the entries of one cell instance into a [`TimingArcsBuilder`].
pub struct CellArcs<'a> {
    builder: &'a mut TimingArcsBuilder,
    scope: Scope<'a>,
}

impl CellArcs<'_> {
    /// Apply *entry* over the arcs of the entries before it.
    pub fn add(&mut self, entry: &Entry) -> Result<(), GraphError> {
        self.builder.add(entry, self.scope)
    }
}

impl TimingArcsBuilder {
    /// Start from the *base* arcs of the netlist.
    pub fn new(base: Vec<TimingArc>, divider: Divider, traverse_registers: bool) -> Result<Self, GraphError> {
        let mut table = ArcTable::default();
        for arc in base {
            let key = ArcKey::between(arc.entry_type, &arc.source, &arc.sink);
            table.put(key, arc, DelayMode::Absolute)?;
        }
        Ok(Self {
            divider,
            traverse_registers,
            table,
            register_arcs: IndexMap::new(),
            checks: IndexMap::new(),
            register_instances: IndexSet::new(),
            register_data: IndexSet::new(),
            register_clocks: IndexSet::new(),
            absolute_ports: HashSet::new(),
            devices: Vec::new(),
        })
    }

    /// Open *instance*, which must name one instance rather than the `*` wildcard.
    pub fn cell<'a>(&'a mut self, cell_type: &'a str, instance: &'a str) -> Result<CellArcs<'a>, GraphError> {
        if instance == "*" {
            return Err(GraphError::WildcardInstance {
                cell_type: cell_type.to_owned(),
            });
        }
        let divider = self.divider;
        Ok(CellArcs {
            builder: self,
            scope: Scope {
                cell_type,
                instance,
                divider,
            },
        })
    }

    fn add(&mut self, entry: &Entry, scope: Scope<'_>) -> Result<(), GraphError> {
        match entry {
            Entry::Iopath(e) => {
                let arc = scope.arc(&e.input.port, &e.output.port, e.delay.clone(), EntryType::Iopath);
                self.table
                    .put(qualify_key(entry.key(), scope.instance, scope.divider), arc, e.mode)
            }
            Entry::Interconnect(e) => {
                let arc = scope.arc(&e.source.port, &e.load.port, e.delay.clone(), EntryType::Interconnect);
                self.table
                    .put(qualify_key(entry.key(), scope.instance, scope.divider), arc, e.mode)
            }
            Entry::Port(PortDelay { cond: Some(_), .. }) | Entry::Device(Device { cond: Some(_), .. }) => {
                Err(GraphError::ConditionalPinDelay {
                    key: Box::new(entry.key()),
                    instance: scope.instance.to_owned(),
                })
            }
            Entry::Port(e) => self.add_port(e, scope),
            Entry::Device(e) => self.add_device(e, scope),
            Entry::NetDelay(_) => Err(GraphError::NetDelay {
                key: Box::new(entry.key()),
                instance: scope.instance.to_owned(),
            }),
            Entry::LimitCheck(LimitCheck {
                kind: kind @ (LimitCheckKind::Setup | LimitCheckKind::Hold),
                data,
                reference,
                limit,
            }) => {
                let limits = CheckLimits {
                    setup: (*kind == LimitCheckKind::Setup).then(|| limit.clone()),
                    hold: (*kind == LimitCheckKind::Hold).then(|| limit.clone()),
                };
                self.add_check(entry, limits, [&data.port, &reference.port], scope);
                Ok(())
            }
            Entry::CondPairCheck(CondPairCheck {
                kind: CondPairKind::SetupHold,
                data,
                reference,
                first,
                second,
                ..
            }) => {
                let limits = CheckLimits {
                    setup: Some(first.clone()),
                    hold: Some(second.clone()),
                };
                self.add_check(entry, limits, [&data.port, &reference.port], scope);
                Ok(())
            }
            Entry::PathPulse(_)
            | Entry::LimitCheck(_)
            | Entry::CondPairCheck(_)
            | Entry::Skew(_)
            | Entry::BidirectSkew(_)
            | Entry::NoChange(_)
            | Entry::OnePortCheck(_)
            | Entry::PathConstraint(_)
            | Entry::PathSetConstraint(_)
            | Entry::PeriodConstraint(_)
            | Entry::SkewConstraint(_)
            | Entry::EdgeEnv(_)
            | Entry::Slack(_)
            | Entry::Waveform(_)
            | Entry::Label(_) => Ok(()),
        }
    }

    fn add_port(&mut self, entry: &PortDelay, scope: Scope<'_>) -> Result<(), GraphError> {
        let pin = scope.pin(&entry.port.port);
        let arcs = self.table.entering(EntryType::Interconnect, &pin);
        match entry.mode {
            DelayMode::Absolute => {
                self.absolute_ports.insert(pin);
            }
            DelayMode::Increment if arcs.is_empty() && !self.absolute_ports.contains(&pin) => {
                return Err(GraphError::IncrementPortWithoutBase { pin });
            }
            DelayMode::Increment => {}
        }
        self.table.apply(&arcs, &entry.delay, entry.mode)
    }

    fn add_device(&mut self, entry: &Device, scope: Scope<'_>) -> Result<(), GraphError> {
        let output = entry.output.as_ref().map(|o| scope.pin(&o.port));
        let arcs = self.table.device_arcs(scope.instance, output.as_deref());
        if entry.mode == DelayMode::Increment && arcs.is_empty() {
            return Err(GraphError::IncrementDeviceWithoutBase {
                instance: scope.instance.to_owned(),
            });
        }
        self.table.apply(&arcs, &entry.delay, entry.mode)?;
        self.devices.push((scope.instance.to_owned(), output));
        Ok(())
    }

    fn add_check(&mut self, entry: &Entry, limits: CheckLimits, [data, clock]: [&str; 2], scope: Scope<'_>) {
        let key = qualify_key(entry.key(), scope.instance, scope.divider);
        self.register_instances.insert(scope.instance.to_owned());
        if let Some(setup) = &limits.setup {
            let arc = scope.arc(data, clock, uniform_delay(setup.clone()), entry.entry_type());
            self.register_data.insert(arc.source.clone());
            self.register_clocks.insert(arc.sink.clone());
            if self.traverse_registers {
                self.register_arcs.insert(key.clone(), arc);
            }
        }
        self.checks
            .entry((scope.pin(data), scope.pin(clock)))
            .or_default()
            .insert(key, limits);
    }

    /// Return the arcs, or an error if a DEVICE delay found no arc to apply to.
    pub fn finish(self) -> Result<TimingArcs, GraphError> {
        for (instance, output) in self.devices {
            if self.table.device_arcs(&instance, output.as_deref()).is_empty() {
                return Err(GraphError::UnplacedDevice { instance, output });
            }
        }
        let register_inputs = self
            .checks
            .into_iter()
            .map(|((data, clock), limits)| {
                let (setup, hold): (Vec<_>, Vec<_>) = limits.into_values().map(|l| (l.setup, l.hold)).unzip();
                RegisterInput {
                    data,
                    clock,
                    setup: setup.into_iter().flatten().collect(),
                    hold: hold.into_iter().flatten().collect(),
                }
            })
            .collect();
        Ok(TimingArcs {
            arcs: self
                .table
                .arcs
                .into_values()
                .chain(self.register_arcs.into_values())
                .collect(),
            register_inputs,
            register_instances: self.register_instances,
            register_data: self.register_data,
            register_clocks: self.register_clocks,
        })
    }
}

impl TimingArcs {
    /// Apply every delay entry of *file*, in order, over the *base* arcs of its netlist.
    pub fn build(file: &SdfFile, base: Vec<TimingArc>, traverse_registers: bool) -> Result<Self, GraphError> {
        let mut builder = TimingArcsBuilder::new(base, file.header.effective_divider(), traverse_registers)?;
        for (cell_type, instances) in &file.cells {
            for (instance, entries) in instances {
                let mut cell = builder.cell(cell_type, instance)?;
                for entry in entries {
                    cell.add(entry)?;
                }
            }
        }
        builder.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{ParseOptions, parse_sdf};
    use rstest::rstest;

    fn file(cells: &str) -> SdfFile {
        parse_sdf(&format!("(DELAYFILE (DIVIDER /) {cells})"), &ParseOptions::default()).expect("test SDF parses")
    }

    fn cell(instance: &str, body: &str) -> String {
        format!("(CELL (CELLTYPE \"T\") (INSTANCE {instance}) {body})")
    }

    fn build(cells: &str, base: Vec<TimingArc>, traverse_registers: bool) -> Result<TimingArcs, GraphError> {
        TimingArcs::build(&file(cells), base, traverse_registers)
    }

    fn shown(arcs: &[TimingArc]) -> Vec<String> {
        arcs.iter()
            .map(|arc| {
                let typ = arc.delay.rvalues().next().and_then(|v| v.typ.as_ref());
                let typ = typ.map_or_else(|| "none".to_owned(), ToString::to_string);
                format!("{} {} {typ}", arc.source, arc.sink)
            })
            .collect()
    }

    #[rstest]
    #[case::qualified("(DELAY (ABSOLUTE (IOPATH A Y (1))))", &["u0/A u0/Y 1"])]
    #[case::later_absolute_keeps_the_position(
        "(DELAY (ABSOLUTE (IOPATH A Y (1)) (IOPATH B Y (2)) (IOPATH A Y (3))))",
        &["u0/A u0/Y 3", "u0/B u0/Y 2"]
    )]
    #[case::increment("(DELAY (ABSOLUTE (IOPATH A Y (1))) (INCREMENT (IOPATH A Y (2))))", &["u0/A u0/Y 3"])]
    #[case::edges_stay_parallel(
        "(DELAY (ABSOLUTE (IOPATH (posedge A) Y (1)) (IOPATH (negedge A) Y (2))))",
        &["u0/A u0/Y 1", "u0/A u0/Y 2"]
    )]
    #[case::port_acts_on_interconnects(
        "(DELAY (ABSOLUTE (INTERCONNECT a b (1)) (IOPATH c b (1)) (PORT b (5))))",
        &["u0/a u0/b 5", "u0/c u0/b 1"]
    )]
    #[case::device_acts_on_its_output(
        "(DELAY (ABSOLUTE (IOPATH A Y (1)) (IOPATH A Z (1)) (DEVICE Y (5))))",
        &["u0/A u0/Y 5", "u0/A u0/Z 1"]
    )]
    #[case::device_without_output_acts_on_the_instance(
        "(DELAY (ABSOLUTE (IOPATH A Y (1)) (IOPATH A Z (1)) (DEVICE (5))))",
        &["u0/A u0/Y 5", "u0/A u0/Z 5"]
    )]
    fn delay_entries_apply_in_order(#[case] body: &str, #[case] expected: &[&str]) {
        let built = build(&cell("u0", body), vec![], true).expect("the graph builds");
        assert_eq!(shown(&built.arcs), expected);
    }

    #[rstest]
    #[case::traversed(true, &["ff/D ff/CLK 3"])]
    #[case::not_traversed(false, &[])]
    fn register_checks_group_by_pin_pair(#[case] traverse_registers: bool, #[case] arcs: &[&str]) {
        let checks = "(TIMINGCHECK (SETUP D CLK (1)) (HOLD D CLK (2)) (SETUP D CLK (3)))";
        let built = build(&cell("ff", checks), vec![], traverse_registers).expect("the graph builds");
        let [input] = built.register_inputs.as_slice() else {
            panic!("one pin pair gives one register input");
        };
        assert_eq!(shown(&built.arcs), arcs);
        assert_eq!((input.data.as_str(), input.clock.as_str()), ("ff/D", "ff/CLK"));
        assert_eq!((input.setup.len(), input.hold.len()), (1, 1));
        assert!(built.register_instances.contains("ff"));
        assert!(built.register_data.contains("ff/D"));
        assert!(built.register_clocks.contains("ff/CLK"));
    }

    #[test]
    fn an_entry_acts_on_the_base_arcs() {
        let base = build(&cell("", "(DELAY (ABSOLUTE (INTERCONNECT a u0/A (0))))"), vec![], true)
            .expect("the base builds")
            .arcs;
        let built =
            build(&cell("u0", "(DELAY (ABSOLUTE (PORT A (4))))"), base, true).expect("the PORT finds the base arc");
        assert_eq!(shown(&built.arcs), ["a u0/A 4"]);
    }

    #[rstest]
    #[case::wildcard("*", "(DELAY (ABSOLUTE (IOPATH A Y (1))))", "Cell 'T' uses (INSTANCE *)")]
    #[case::increment_arc(
        "u0",
        "(DELAY (INCREMENT (IOPATH A Y (1))))",
        "INCREMENT IOPATH u0/A u0/Y has no earlier"
    )]
    #[case::increment_port(
        "u0",
        "(DELAY (INCREMENT (PORT A (1))))",
        "INCREMENT PORT 'u0/A' has no INTERCONNECT"
    )]
    #[case::increment_device("u0", "(DELAY (INCREMENT (DEVICE (1))))", "INCREMENT DEVICE in instance 'u0'")]
    #[case::unplaced_output("u0", "(DELAY (ABSOLUTE (DEVICE Y (1))))", "DEVICE delay of output 'u0/Y'")]
    #[case::unplaced_instance("u0", "(DELAY (ABSOLUTE (DEVICE (1))))", "DEVICE delay of instance 'u0'")]
    #[case::net_delay(
        "u0",
        "(DELAY (ABSOLUTE (NETDELAY n1 (1))))",
        "ABSOLUTE NETDELAY n1 in instance 'u0'"
    )]
    #[case::unalignable(
        "u0",
        "(DELAY (ABSOLUTE (IOPATH A Y (1) (1))) (INCREMENT (IOPATH A Y (1)(1)(1)(1)(1)(1)(1)(1)(1)(1)(1)(1))))",
        "Cannot align"
    )]
    fn a_delay_without_a_place_is_an_error(#[case] instance: &str, #[case] body: &str, #[case] message: &str) {
        let error = build(&cell(instance, body), vec![], true).expect_err("the graph does not build");
        assert!(error.to_string().starts_with(message), "{error}");
    }
}
