mod arcs;
mod arrival;
mod search;

use rstest::rstest;
use sdf::graph::ArcId;
use sdf::{ParseOptions, TimingGraph, parse_sdf};

/// The graph of space-separated `source>sink=delay` arcs.
fn graph(arcs: &str) -> TimingGraph {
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

fn shown(graph: &TimingGraph, arcs: &[ArcId]) -> String {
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
