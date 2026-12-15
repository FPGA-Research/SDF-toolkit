use rstest::rstest;
use sdf::{GraphError, ParseOptions, SdfFile, TimingArc, TimingArcs, parse_sdf};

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
    let built = build(&cell("u0", "(DELAY (ABSOLUTE (PORT A (4))))"), base, true).expect("the PORT finds the base arc");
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
