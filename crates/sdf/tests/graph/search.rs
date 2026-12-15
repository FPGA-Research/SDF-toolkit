use super::{graph, shown};
use rstest::rstest;
use sdf::SearchError;

#[rstest]
#[case::none("a>b=1 b>c=1", &[])]
#[case::cycle("a>b=1 b>c=1 c>b=1", &["b c"])]
#[case::arc_to_itself("a>b=1 b>b=1", &["b"])]
#[case::in_pin_order("a>a=1 a>b=1 b>b=1", &["a", "b"])]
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
