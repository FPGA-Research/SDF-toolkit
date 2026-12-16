mod entries;
mod golden;
mod layout;

use sdf::{
    CellTypeCase, Cond, DelayValues, Delval, EdgeType, Entry, Number, PortSpec, SdfBuilder, TimingPortSpec, Values,
    emit_sdf,
};
use std::str::FromStr;

const FRAME_HEAD: &str = "(DELAYFILE\n\n    (CELL\n        (CELLTYPE \"C\")\n        (INSTANCE i)\n";
const FRAME_TAIL: &str = "    )\n)\n";

fn n(text: &str) -> Number {
    Number::from_str(text).unwrap()
}

fn u(text: &str) -> Values {
    Values::uniform(n(text))
}

fn v(min: Option<&str>, typ: Option<&str>, max: Option<&str>) -> Values {
    Values {
        min: min.map(n),
        typ: typ.map(n),
        max: max.map(n),
    }
}

fn port(name: &str, edge: Option<EdgeType>) -> PortSpec {
    PortSpec {
        port: name.to_owned(),
        edge,
    }
}

fn cond(equation: &str, name: Option<&str>) -> Cond {
    Cond {
        equation: equation.to_owned(),
        name: name.map(str::to_owned),
    }
}

fn tport(name: &str, edge: Option<EdgeType>, cond: Option<Cond>) -> TimingPortSpec {
    TimingPortSpec {
        port: name.to_owned(),
        edge,
        cond,
    }
}

fn delay(rvalues: Vec<Values>) -> DelayValues {
    DelayValues::new(rvalues.into_iter().map(Delval::from).collect()).unwrap()
}

fn framed(body: &str) -> String {
    format!("{FRAME_HEAD}{body}{FRAME_TAIL}")
}

fn emit_entries(entries: Vec<Entry>) -> String {
    let mut builder = SdfBuilder::new();
    let mut cell = builder.add_cell("C", "i");
    for entry in entries {
        cell.add(entry);
    }
    emit_sdf(&builder.build(), CellTypeCase::AsWritten)
}
