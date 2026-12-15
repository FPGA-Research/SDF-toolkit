use rstest::rstest;
use sdf::{
    Cond, CondPairCheck, CondPairKind, ConstraintPath, DelayCond, DelayMode, DelayValues, EdgeType, Entry, Iopath,
    Label, LimitCheck, LimitCheckKind, NoChange, Number, PathConstraint, PathPulse, PathSetConstraint, PathSetKind,
    PortSpec, PulseKind, TimingPortSpec, Values, Waveform, WaveformEdge,
};
use std::str::FromStr;

fn n(text: &str) -> Number {
    Number::from_str(text).unwrap()
}

fn timing(port: &str, edge: Option<EdgeType>, cond: Option<&str>) -> TimingPortSpec {
    TimingPortSpec {
        port: port.to_owned(),
        edge,
        cond: cond.map(|equation| Cond {
            equation: equation.to_owned(),
            name: None,
        }),
    }
}

#[rstest]
#[case(
        Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: DelayValues::of([Values::uniform(n("1"))]).unwrap(),
            cond: Some(DelayCond::Cond(Cond { equation: "A==1".into(), name: None })),
            input: PortSpec { port: "A".into(), edge: Some(EdgeType::Posedge) },
            output: PortSpec::plain("Y"),
            retain: vec![],
        }),
        "ABSOLUTE IOPATH COND(A==1) (posedge A) Y"
    )]
#[case(
        Entry::CondPairCheck(CondPairCheck::new(
            CondPairKind::SetupHold, timing("D", None, None), timing("CK", Some(EdgeType::Posedge), None),
            Values::default(), Values::default(), Some(Cond { equation: "EN".into(), name: None }), None,
        ).unwrap()),
        "SETUPHOLD D (posedge CK) SCOND(EN)"
    )]
#[case(
        Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Setup, data: timing("D", None, Some("EN")), reference: timing("CK", None, None),
            limit: Values::default(),
        }),
        "SETUP (COND EN D) CK"
    )]
#[case(
        Entry::Label(Label { name: "tpd".into(), mode: DelayMode::Increment, delay: DelayValues::of([Values::default()]).unwrap() }),
        "INCREMENT LABEL NAME(\"tpd\")"
    )]
fn arc_key_writes_an_sdf_like_form(#[case] entry: Entry, #[case] expected: &str) {
    assert_eq!(entry.key().to_string(), expected);
}

#[rstest]
#[case(PathSetKind::Sum, 1, "SUM needs at least two paths, got 1")]
#[case(PathSetKind::Diff, 3, "DIFF takes exactly two paths, got 3")]
fn path_set_checks_the_path_count(#[case] kind: PathSetKind, #[case] count: usize, #[case] message: &str) {
    let paths = vec![
        ConstraintPath {
            start: "a".into(),
            end: "b".into()
        };
        count
    ];
    assert_eq!(
        PathSetConstraint::new(kind, paths, Values::default(), None)
            .unwrap_err()
            .0,
        message
    );
}

#[rstest]
#[case(vec![], "PATHCONSTRAINT needs at least two ports, got ()")]
#[case(vec!["a"], "PATHCONSTRAINT needs at least two ports, got ('a',)")]
fn path_constraint_needs_two_ports(#[case] ports: Vec<&str>, #[case] message: &str) {
    let ports = ports.into_iter().map(str::to_owned).collect();
    assert_eq!(
        PathConstraint::new(ports, Values::default(), Values::default(), None)
            .unwrap_err()
            .0,
        message
    );
}

#[rstest]
#[case(vec![(EdgeType::Posedge, vec!["0"]), (EdgeType::Negedge, vec!["5"])], "10", None)]
#[case(vec![(EdgeType::Posedge, vec!["0"])], "10", Some("WAVEFORM clk edges must alternate in posedge and negedge pairs, got [posedge]"))]
#[case(
        vec![(EdgeType::Posedge, vec!["5"]), (EdgeType::Negedge, vec!["5"])], "10",
        Some("WAVEFORM clk offsets must increase through the edge list, got [Decimal('5'), Decimal('5')]")
    )]
#[case(vec![(EdgeType::Posedge, vec!["0"]), (EdgeType::Negedge, vec!["12"])], "10", Some("WAVEFORM clk offset 12 exceeds the period 10"))]
fn waveform_checks_its_edges(
    #[case] edges: Vec<(EdgeType, Vec<&str>)>,
    #[case] period: &str,
    #[case] message: Option<&str>,
) {
    let edges = edges
        .into_iter()
        .map(|(edge, offsets)| WaveformEdge::new(edge, offsets.into_iter().map(n).collect()).unwrap())
        .collect();
    let result = Waveform::new("clk".into(), n(period), edges);
    assert_eq!(result.err().map(|e| e.0).as_deref(), message);
}

#[rstest]
fn nochange_needs_a_control_edge() {
    let error = NoChange::new(
        timing("EN", None, None),
        timing("D", None, None),
        Values::default(),
        Values::default(),
    )
    .unwrap_err();
    assert_eq!(error.0, "NOCHANGE control port EN needs an edge, such as (posedge EN)");
}

#[rstest]
#[case(
    PulseKind::Time,
    "PATHPULSE A Y reject limit (-1:-1:-1) is negative, but SDF types it as a value, which is zero or positive"
)]
#[case(
    PulseKind::Percent,
    "PATHPULSEPERCENT A Y reject limit (-1:-1:-1) is negative, but SDF types it as a value, which is zero or positive"
)]
fn pulse_limits_must_not_be_negative(#[case] kind: PulseKind, #[case] message: &str) {
    let error = PathPulse::new(kind, Some(("A".into(), "Y".into())), Values::uniform(n("-1")), None).unwrap_err();
    assert_eq!(error.0, message);
}
