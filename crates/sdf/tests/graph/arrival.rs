use super::{graph, shown};
use rstest::rstest;
use sdf::graph::Extreme;
use sdf::{Corner, EdgeSelect, SearchError};
use std::sync::Arc;

fn extreme(arcs: &str, sink: &str, extreme: Extreme) -> Result<Option<(String, String)>, SearchError> {
    let graph = graph(arcs);
    let path = graph.extreme_path("a", sink, None, Corner::Typ, EdgeSelect::Rise, extreme)?;
    Ok(path.map(|path| (path.delay.to_string(), shown(&graph, &path.arcs))))
}

#[rstest]
#[case::latest("a>b=1 b>d=5 a>c=2 c>d=1", Extreme::Latest, "6", "a>b b>d")]
#[case::earliest("a>b=1 b>d=5 a>c=2 c>d=1", Extreme::Earliest, "3", "a>c c>d")]
#[case::a_tie_keeps_the_first("a>b=1 a>c=1 b>d=1 c>d=1", Extreme::Latest, "2", "a>b b>d")]
#[case::a_tie_keeps_the_first_arc_into_the_pin("a>b=1 a>c=1 c>d=1 b>d=1", Extreme::Latest, "2", "a>c c>d")]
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
