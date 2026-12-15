use crate::entries::{Cond, DelayCond, Entry, PortSpec, TimingPortSpec};
use crate::enums::DelayMode;
use crate::file::{Header, SdfFile};
use crate::number::format_number;
use crate::values::{DelayValues, Delval, Values};
use std::fmt::{self, Write};

const COND_INDENT: &str = "                    ";
const ENTRY_INDENT: &str = "                ";
const DELAY_MODE_INDENT: &str = "            ";
const BLOCK_INDENT: &str = "        ";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellTypeCase {
    #[default]
    AsWritten,
    Upper,
}

/// Write a complete SDF file, cell types and instances in sorted order.
pub fn emit_sdf(file: &SdfFile, cell_type_case: CellTypeCase) -> String {
    let mut out = String::new();
    write_sdf(&mut out, file, cell_type_case).expect("a String accepts every write");
    out
}

fn write_sdf(out: &mut String, file: &SdfFile, cell_type_case: CellTypeCase) -> fmt::Result {
    writeln!(out, "(DELAYFILE")?;
    write_header(out, &file.header)?;
    writeln!(out)?;
    let mut cell_names: Vec<&String> = file.cells.keys().collect();
    cell_names.sort();
    for cell_name in cell_names {
        let cell_type = match cell_type_case {
            CellTypeCase::AsWritten => cell_name.clone(),
            CellTypeCase::Upper => cell_name.to_uppercase(),
        };
        let instances = &file.cells[cell_name];
        let mut instance_names: Vec<&String> = instances.keys().collect();
        instance_names.sort();
        for instance_name in instance_names {
            writeln!(out, "    (CELL")?;
            writeln!(out, "        (CELLTYPE \"{cell_type}\")")?;
            writeln!(out, "        (INSTANCE {instance_name})")?;
            write_instance(out, &instances[instance_name])?;
            writeln!(out, "    )")?;
        }
    }
    writeln!(out, ")")
}

fn write_header(out: &mut String, header: &Header) -> fmt::Result {
    let quoted = [
        ("SDFVERSION", &header.sdfversion),
        ("DESIGN", &header.design),
        ("DATE", &header.date),
        ("VENDOR", &header.vendor),
        ("PROGRAM", &header.program),
        ("VERSION", &header.version),
    ];
    for (key, value) in quoted {
        if let Some(value) = value {
            writeln!(out, "    ({key} \"{value}\")")?;
        }
    }
    if let Some(divider) = header.divider {
        writeln!(out, "    (DIVIDER {divider})")?;
    }
    if let Some(voltage) = &header.voltage {
        writeln!(out, "    (VOLTAGE {voltage})")?;
    }
    if let Some(process) = &header.process {
        writeln!(out, "    (PROCESS \"{process}\")")?;
    }
    if let Some(temperature) = &header.temperature {
        writeln!(out, "    (TEMPERATURE {temperature})")?;
    }
    if let Some(timescale) = header.timescale {
        writeln!(out, "    (TIMESCALE {timescale})")?;
    }
    Ok(())
}

#[derive(Default)]
struct ModeLines {
    absolute: Vec<String>,
    increment: Vec<String>,
}

impl ModeLines {
    fn push(&mut self, mode: DelayMode, line: String) {
        match mode {
            DelayMode::Absolute => self.absolute.push(line),
            DelayMode::Increment => self.increment.push(line),
        }
    }

    fn is_empty(&self) -> bool {
        self.absolute.is_empty() && self.increment.is_empty()
    }

    fn write(&self, out: &mut String) -> fmt::Result {
        write_block(out, DELAY_MODE_INDENT, "ABSOLUTE", &self.absolute, ENTRY_INDENT)?;
        write_block(out, DELAY_MODE_INDENT, "INCREMENT", &self.increment, ENTRY_INDENT)
    }
}

fn write_block(out: &mut String, indent: &str, keyword: &str, lines: &[String], body_indent: &str) -> fmt::Result {
    if lines.is_empty() {
        return Ok(());
    }
    writeln!(out, "{indent}({keyword}")?;
    for line in lines {
        writeln!(out, "{body_indent}{line}")?;
    }
    writeln!(out, "{indent})")
}

fn write_instance(out: &mut String, entries: &[Entry]) -> fmt::Result {
    let mut delays = ModeLines::default();
    let mut pulses = Vec::new();
    let mut checks = Vec::new();
    let mut constraints = Vec::new();
    let mut labels = ModeLines::default();
    for entry in entries {
        let keyword = entry.entry_type().as_ref().to_uppercase();
        match entry {
            Entry::Iopath(e) => {
                let retain: String = e
                    .retain
                    .iter()
                    .map(|r| format!("(RETAIN {}) ", format_delay(&r.delay)))
                    .collect();
                let body = format!(
                    "({keyword} {} {} {retain}{})",
                    format_port(&e.input),
                    format_port(&e.output),
                    format_delay(&e.delay)
                );
                delays.push(e.mode, with_delay_cond(e.cond.as_ref(), body));
            }
            Entry::Port(e) => {
                let body = format!("({keyword} {} {})", format_port(&e.port), format_delay(&e.delay));
                delays.push(e.mode, with_delay_cond(e.cond.as_ref(), body));
            }
            Entry::Interconnect(e) => {
                let body = format!(
                    "({keyword} {} {} {})",
                    format_port(&e.source),
                    format_port(&e.load),
                    format_delay(&e.delay)
                );
                delays.push(e.mode, with_delay_cond(e.cond.as_ref(), body));
            }
            Entry::Device(e) => {
                let body = match &e.output {
                    None => format!("({keyword} {})", format_delay(&e.delay)),
                    Some(output) => format!("({keyword} {} {})", format_port(output), format_delay(&e.delay)),
                };
                delays.push(e.mode, with_delay_cond(e.cond.as_ref(), body));
            }
            Entry::NetDelay(e) => {
                let body = format!("({keyword} {} {})", e.net, format_delay(&e.delay));
                delays.push(e.mode, with_delay_cond(e.cond.as_ref(), body));
            }
            Entry::PathPulse(e) => {
                let path = e
                    .path
                    .as_ref()
                    .map_or_else(String::new, |(input, output)| format!("{input} {output} "));
                pulses.push(format!(
                    "({keyword} {path}{}{})",
                    format_values(&e.reject),
                    spaced_values(e.error.as_ref())
                ));
            }
            Entry::LimitCheck(e) => checks.push(format!(
                "({keyword} {} {} {})",
                format_timing_port(&e.data),
                format_timing_port(&e.reference),
                format_values(&e.limit)
            )),
            Entry::CondPairCheck(e) => {
                let conds: String = [("SCOND", &e.scond), ("CCOND", &e.ccond)]
                    .into_iter()
                    .filter_map(|(cond_keyword, cond)| {
                        cond.as_ref()
                            .map(|cond| format!(" ({cond_keyword} {}{})", cond_name(cond), cond.equation))
                    })
                    .collect();
                checks.push(format!(
                    "({keyword} {} {} {} {}{conds})",
                    format_timing_port(&e.data),
                    format_timing_port(&e.reference),
                    format_values(&e.first),
                    format_values(&e.second)
                ));
            }
            Entry::Skew(e) => checks.push(format!(
                "({keyword} {} {} {})",
                format_timing_port(&e.stamp),
                format_timing_port(&e.check),
                format_values(&e.limit)
            )),
            Entry::BidirectSkew(e) => checks.push(format!(
                "({keyword} {} {} {} {})",
                format_timing_port(&e.first),
                format_timing_port(&e.second),
                format_values(&e.first_limit),
                format_values(&e.second_limit)
            )),
            Entry::NoChange(e) => checks.push(format!(
                "({keyword} {} {} {} {})",
                format_timing_port(&e.control),
                format_timing_port(&e.data),
                format_values(&e.setup),
                format_values(&e.hold)
            )),
            Entry::OnePortCheck(e) => checks.push(format!(
                "({keyword} {} {})",
                format_timing_port(&e.port),
                format_values(&e.limit)
            )),
            Entry::PathConstraint(e) => {
                let name = e
                    .name
                    .as_ref()
                    .map_or_else(String::new, |name| format!("(NAME \"{name}\") "));
                constraints.push(format!(
                    "({keyword} {name}{} {} {})",
                    e.ports.join(" "),
                    format_values(&e.rise),
                    format_values(&e.fall)
                ));
            }
            Entry::PathSetConstraint(e) => {
                let paths = e
                    .paths
                    .iter()
                    .map(|p| format!("({} {})", p.start, p.end))
                    .collect::<Vec<_>>()
                    .join(" ");
                constraints.push(format!(
                    "({keyword} {paths} {}{})",
                    format_values(&e.rise),
                    spaced_values(e.fall.as_ref())
                ));
            }
            Entry::PeriodConstraint(e) => {
                let exception = if e.exception.is_empty() {
                    String::new()
                } else {
                    let instances = e
                        .exception
                        .iter()
                        .map(|name| match name.as_str() {
                            "" => "(INSTANCE)".to_owned(),
                            name => format!("(INSTANCE {name})"),
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!(" (EXCEPTION {instances})")
                };
                constraints.push(format!("({keyword} {} {}{exception})", e.port, format_values(&e.limit)));
            }
            Entry::SkewConstraint(e) => constraints.push(format!(
                "({keyword} {} {})",
                format_port(&e.port),
                format_values(&e.limit)
            )),
            Entry::EdgeEnv(e) => {
                let reference = e
                    .reference
                    .as_ref()
                    .map_or_else(String::new, |r| format!("{} ", format_port(r)));
                let times = join_values(&[&e.earliest_rise, &e.latest_rise, &e.earliest_fall, &e.latest_fall]);
                constraints.push(format!("({keyword} {reference}{} {times})", e.port));
            }
            Entry::Slack(e) => {
                let slacks = join_values(&[&e.rise_setup, &e.fall_setup, &e.rise_hold, &e.fall_hold]);
                let period = e
                    .period
                    .as_ref()
                    .map_or_else(String::new, |p| format!(" {}", format_number(p)));
                constraints.push(format!("({keyword} {} {slacks}{period})", e.port));
            }
            Entry::Waveform(e) => {
                let edges = e
                    .edges
                    .iter()
                    .map(|edge| {
                        let offsets = edge.offsets.iter().map(format_number).collect::<Vec<_>>().join(" ");
                        format!("({} {offsets})", edge.edge)
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                constraints.push(format!("({keyword} {} {} {edges})", e.port, format_number(&e.period)));
            }
            Entry::Label(e) => labels.push(e.mode, format!("({} {})", e.name, format_delay(&e.delay))),
        }
    }
    if !(delays.is_empty() && pulses.is_empty()) {
        writeln!(out, "{BLOCK_INDENT}(DELAY")?;
        delays.write(out)?;
        for pulse in &pulses {
            writeln!(out, "{DELAY_MODE_INDENT}{pulse}")?;
        }
        writeln!(out, "{BLOCK_INDENT})")?;
    }
    write_block(out, BLOCK_INDENT, "TIMINGCHECK", &checks, ENTRY_INDENT)?;
    write_block(out, BLOCK_INDENT, "TIMINGENV", &constraints, ENTRY_INDENT)?;
    if !labels.is_empty() {
        writeln!(out, "{BLOCK_INDENT}(LABEL")?;
        labels.write(out)?;
        writeln!(out, "{BLOCK_INDENT})")?;
    }
    Ok(())
}

fn format_values(values: &Values) -> String {
    if values.is_empty() {
        return "()".to_owned();
    }
    let [min, typ, max] = values.corners().map(|v| v.map_or_else(String::new, format_number));
    format!("({min}:{typ}:{max})")
}

fn spaced_values(values: Option<&Values>) -> String {
    values.map_or_else(String::new, |v| format!(" {}", format_values(v)))
}

fn join_values(values: &[&Values]) -> String {
    values.iter().map(|v| format_values(v)).collect::<Vec<_>>().join(" ")
}

fn format_delval(delval: &Delval) -> String {
    match &delval.limits {
        None => format_values(&delval.value),
        Some(limits) => format!(
            "({} {}{})",
            format_values(&delval.value),
            format_values(&limits.reject),
            spaced_values(limits.error.as_ref())
        ),
    }
}

fn format_delay(delay: &DelayValues) -> String {
    delay.delvals().iter().map(format_delval).collect()
}

fn format_edged(port: &str, edge: Option<impl fmt::Display>) -> String {
    edge.map_or_else(|| port.to_owned(), |edge| format!("({edge} {port})"))
}

fn format_port(spec: &PortSpec) -> String {
    format_edged(&spec.port, spec.edge)
}

fn cond_name(cond: &Cond) -> String {
    cond.name
        .as_ref()
        .map_or_else(String::new, |name| format!("\"{name}\" "))
}

fn format_timing_port(spec: &TimingPortSpec) -> String {
    let port = format_edged(&spec.port, spec.edge);
    match &spec.cond {
        None => port,
        Some(cond) => format!("(COND {}{} {port})", cond_name(cond), cond.equation),
    }
}

fn with_delay_cond(cond: Option<&DelayCond>, body: String) -> String {
    let head = match cond {
        None => return body,
        Some(DelayCond::Cond(cond)) => format!("(COND {}({})", cond_name(cond), cond.equation),
        Some(DelayCond::Else) => "(CONDELSE".to_owned(),
    };
    format!("{head}\n{COND_INDENT}{body}\n{COND_INDENT})")
}
