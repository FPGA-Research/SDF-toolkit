use rstest::rstest;
use sdf::{
    BidirectSkew, CellTypeCase, Cond, CondPairCheck, CondPairKind, ConstraintPath, DelayCond, DelayMode, DelayValues,
    Delval, Device, Divider, EdgeEnv, EdgeEnvKind, EdgeType, Entry, Header, Interconnect, Iopath, Label, LimitCheck,
    LimitCheckKind, NetDelay, NoChange, Number, OnePortCheck, OnePortKind, PathConstraint, PathPulse,
    PathSetConstraint, PathSetKind, PeriodConstraint, PortDelay, PortSpec, PulseKind, PulseLimits, Retain, SdfBuilder,
    SdfFile, Skew, SkewConstraint, Slack, TimeUnit, Timescale, TimescaleValue, TimingPortSpec, Values, Waveform,
    WaveformEdge, emit_sdf,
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

fn sdf30_constructs() -> SdfFile {
    let mut builder = SdfBuilder::new();
    builder.set_header(Header {
        sdfversion: Some("3.0".into()),
        design: Some("constructs".into()),
        divider: Some(Divider::Slash),
        timescale: Some(Timescale {
            value: TimescaleValue::One,
            unit: TimeUnit::Ns,
        }),
        ..Header::default()
    });
    builder
        .add_cell("MUX", "u_mux")
        .add(Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: DelayValues::new(vec![
                Delval {
                    value: u("1"),
                    limits: Some(PulseLimits {
                        reject: u("0.5"),
                        error: Some(u("0.8")),
                    }),
                },
                Delval {
                    value: u("2"),
                    limits: None,
                },
            ])
            .unwrap(),
            cond: Some(DelayCond::Cond(cond("s == 1'b1", Some("sel_hi")))),
            input: port("a", None),
            output: port("y", None),
            retain: vec![
                Retain {
                    delay: delay(vec![u("0.1"), u("0.2")]),
                },
                Retain {
                    delay: DelayValues::new(vec![Delval {
                        value: u("0.3"),
                        limits: Some(PulseLimits {
                            reject: u("0.05"),
                            error: None,
                        }),
                    }])
                    .unwrap(),
                },
            ],
        }))
        .add(Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: delay(vec![v(Some("1"), Some("2"), Some("3"))]),
            cond: None,
            input: port("b[3:0]", Some(EdgeType::E01)),
            output: port("y[0]", None),
            retain: vec![],
        }))
        .add(Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: delay(vec![u("-0.5")]),
            cond: None,
            input: port("s", Some(EdgeType::EZ1)),
            output: port("y", None),
            retain: vec![],
        }))
        .add(Entry::Device(Device {
            mode: DelayMode::Absolute,
            delay: delay(vec![
                v(Some("1"), Some("3"), Some("8")),
                v(Some("4"), Some("5"), Some("7")),
            ]),
            cond: None,
            output: None,
        }))
        .add(Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: delay(vec![
                u("1"),
                u("2"),
                u("3"),
                u("4"),
                Values::default(),
                Values::default(),
            ]),
            cond: None,
            input: port("c", None),
            output: port("y", None),
            retain: vec![],
        }))
        .add(Entry::NetDelay(NetDelay {
            mode: DelayMode::Increment,
            delay: delay(vec![u("0.25")]),
            cond: None,
            net: "u_mux/n1".into(),
        }))
        .add(Entry::PathPulse(
            PathPulse::new(
                PulseKind::Time,
                Some(("a".into(), "y".into())),
                u("0.3"),
                Some(u("0.6")),
            )
            .unwrap(),
        ))
        .add(Entry::PathPulse(
            PathPulse::new(PulseKind::Percent, None, u("25"), None).unwrap(),
        ));
    builder
        .add_cell("DFF", "u_ff")
        .add(Entry::CondPairCheck(
            CondPairCheck::new(
                CondPairKind::SetupHold,
                tport("d", None, None),
                tport("ck", Some(EdgeType::Posedge), None),
                u("0.4"),
                u("0.1"),
                Some(cond("en", Some("en_hi"))),
                Some(cond("! rst", None)),
            )
            .unwrap(),
        ))
        .add(Entry::CondPairCheck(
            CondPairCheck::new(
                CondPairKind::Recrem,
                tport("rst", Some(EdgeType::Posedge), None),
                tport("ck", Some(EdgeType::Posedge), None),
                u("0.3"),
                u("0.2"),
                None,
                None,
            )
            .unwrap(),
        ))
        .add(Entry::Skew(Skew {
            stamp: tport("ck", Some(EdgeType::Posedge), None),
            check: tport("ck2", Some(EdgeType::Negedge), None),
            limit: u("0.05"),
        }))
        .add(Entry::NoChange(
            NoChange::new(
                tport("we", Some(EdgeType::Negedge), None),
                tport("addr[7:0]", None, None),
                u("0.1"),
                u("0.2"),
            )
            .unwrap(),
        ))
        .add(Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Setup,
            data: tport("d", None, Some(cond("en", Some("en_hi")))),
            reference: tport("ck", Some(EdgeType::Posedge), None),
            limit: u("0.4"),
        }));
    builder
        .add_cell("TOP", "")
        .add(Entry::PathConstraint(
            PathConstraint::new(
                vec!["u_mux/a".into(), "u_mux/y".into(), "u_ff/d".into()],
                u("2"),
                u("2.5"),
                Some("p1".into()),
            )
            .unwrap(),
        ))
        .add(Entry::PeriodConstraint(
            PeriodConstraint::new("ck".into(), u("10"), vec!["u_ff".into()]).unwrap(),
        ))
        .add(Entry::SkewConstraint(
            SkewConstraint::new(port("ck", Some(EdgeType::Posedge)), u("0.2")).unwrap(),
        ))
        .add(Entry::EdgeEnv(
            EdgeEnv::new(
                EdgeEnvKind::Arrival,
                "d".into(),
                [u("1"), u("2"), u("1"), u("2")],
                Some(port("ck", Some(EdgeType::Posedge))),
            )
            .unwrap(),
        ))
        .add(Entry::EdgeEnv(
            EdgeEnv::new(
                EdgeEnvKind::Departure,
                "q".into(),
                [u("3"), u("4"), u("3"), u("4")],
                None,
            )
            .unwrap(),
        ))
        .add(Entry::Slack(
            Slack::new("d".into(), [u("0.5"), u("0.6"), u("0.1"), u("0.2")], Some(n("10"))).unwrap(),
        ))
        .add(Entry::Waveform(
            Waveform::new(
                "ck".into(),
                n("10"),
                vec![
                    WaveformEdge::new(EdgeType::Posedge, vec![n("0")]).unwrap(),
                    WaveformEdge::new(EdgeType::Negedge, vec![n("5"), n("5.5")]).unwrap(),
                ],
            )
            .unwrap(),
        ))
        .add(Entry::Label(Label {
            name: "tpd_a_y".into(),
            mode: DelayMode::Absolute,
            delay: delay(vec![u("1"), u("2")]),
        }))
        .add(Entry::Label(Label {
            name: "tw_ck".into(),
            mode: DelayMode::Increment,
            delay: delay(vec![u("0.1")]),
        }));
    builder.build()
}

#[rstest]
#[case::iopath(
        vec![Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: delay(vec![v(Some("1"), Some("2"), Some("3"))]),
            cond: None,
            input: port("a", Some(EdgeType::Posedge)),
            output: port("y", None),
            retain: vec![],
        })],
        r#"        (DELAY
            (ABSOLUTE
                (IOPATH (posedge a) y (1.0:2.0:3.0))
            )
        )
"#
    )]
#[case::iopath_retain_and_named_cond(
        vec![Entry::Iopath(Iopath {
            mode: DelayMode::Absolute,
            delay: DelayValues::new(vec![
                Delval {
                    value: u("1"),
                    limits: Some(PulseLimits {
                        reject: u("0.5"),
                        error: Some(u("0.8")),
                    }),
                },
                Delval {
                    value: u("2"),
                    limits: None,
                },
            ])
            .unwrap(),
            cond: Some(DelayCond::Cond(cond("s == 1'b1", Some("sel_hi")))),
            input: port("a", None),
            output: port("y", None),
            retain: vec![
                Retain {
                    delay: delay(vec![u("0.1"), u("0.2")]),
                },
                Retain {
                    delay: DelayValues::new(vec![Delval {
                        value: u("0.3"),
                        limits: Some(PulseLimits {
                            reject: u("0.05"),
                            error: None,
                        }),
                    }])
                    .unwrap(),
                },
            ],
        })],
        r#"        (DELAY
            (ABSOLUTE
                (COND "sel_hi" (s == 1'b1)
                    (IOPATH a y (RETAIN (0.1:0.1:0.1)(0.2:0.2:0.2)) (RETAIN ((0.3:0.3:0.3) (0.05:0.05:0.05))) ((1.0:1.0:1.0) (0.5:0.5:0.5) (0.8:0.8:0.8))(2.0:2.0:2.0))
                    )
            )
        )
"#
    )]
#[case::port_condelse_increment(
        vec![Entry::Port(PortDelay {
            mode: DelayMode::Increment,
            delay: delay(vec![u("0.25")]),
            cond: Some(DelayCond::Else),
            port: port("d[3]", None),
        })],
        r#"        (DELAY
            (INCREMENT
                (CONDELSE
                    (PORT d[3] (0.25:0.25:0.25))
                    )
            )
        )
"#
    )]
#[case::interconnect_unnamed_cond(
        vec![Entry::Interconnect(Interconnect {
            mode: DelayMode::Absolute,
            delay: delay(vec![u("1"), u("2"), u("3")]),
            cond: Some(DelayCond::Cond(cond("en", None))),
            source: port("u1/y", None),
            load: port("u2/a", Some(EdgeType::E01)),
        })],
        r#"        (DELAY
            (ABSOLUTE
                (COND (en)
                    (INTERCONNECT u1/y (01 u2/a) (1.0:1.0:1.0)(2.0:2.0:2.0)(3.0:3.0:3.0))
                    )
            )
        )
"#
    )]
#[case::device_without_output(
        vec![Entry::Device(Device {
            mode: DelayMode::Absolute,
            delay: delay(vec![u("1"), u("2")]),
            cond: None,
            output: None,
        })],
        r#"        (DELAY
            (ABSOLUTE
                (DEVICE (1.0:1.0:1.0)(2.0:2.0:2.0))
            )
        )
"#
    )]
#[case::device_with_output(
        vec![Entry::Device(Device {
            mode: DelayMode::Increment,
            delay: delay(vec![u("1")]),
            cond: None,
            output: Some(port("y", Some(EdgeType::Negedge))),
        })],
        r#"        (DELAY
            (INCREMENT
                (DEVICE (negedge y) (1.0:1.0:1.0))
            )
        )
"#
    )]
#[case::netdelay(
        vec![Entry::NetDelay(NetDelay {
            mode: DelayMode::Absolute,
            delay: delay(vec![u("0.4")]),
            cond: None,
            net: "u_mux/n1".into(),
        })],
        r#"        (DELAY
            (ABSOLUTE
                (NETDELAY u_mux/n1 (0.4:0.4:0.4))
            )
        )
"#
    )]
#[case::pathpulse(
        vec![Entry::PathPulse(
            PathPulse::new(
                PulseKind::Time,
                Some(("a".into(), "y".into())),
                u("0.3"),
                Some(u("0.6")),
            )
            .unwrap(),
        )],
        r#"        (DELAY
            (PATHPULSE a y (0.3:0.3:0.3) (0.6:0.6:0.6))
        )
"#
    )]
#[case::pathpulsepercent(
        vec![Entry::PathPulse(
            PathPulse::new(PulseKind::Percent, None, u("25"), None).unwrap(),
        )],
        r#"        (DELAY
            (PATHPULSEPERCENT (25.0:25.0:25.0))
        )
"#
    )]
#[case::setup_named_port_cond(
        vec![Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Setup,
            data: tport("d", None, Some(cond("en", Some("en_hi")))),
            reference: tport("ck", Some(EdgeType::Posedge), None),
            limit: u("0.4"),
        })],
        r#"        (TIMINGCHECK
                (SETUP (COND "en_hi" en d) (posedge ck) (0.4:0.4:0.4))
        )
"#
    )]
#[case::hold_unnamed_port_cond(
        vec![Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Hold,
            data: tport("d", None, None),
            reference: tport("ck", Some(EdgeType::Posedge), Some(cond("!rst", None))),
            limit: u("0.1"),
        })],
        r#"        (TIMINGCHECK
                (HOLD d (COND !rst (posedge ck)) (0.1:0.1:0.1))
        )
"#
    )]
#[case::recovery(
        vec![Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Recovery,
            data: tport("rst", Some(EdgeType::Posedge), None),
            reference: tport("ck", Some(EdgeType::Posedge), None),
            limit: u("0.2"),
        })],
        r#"        (TIMINGCHECK
                (RECOVERY (posedge rst) (posedge ck) (0.2:0.2:0.2))
        )
"#
    )]
#[case::removal(
        vec![Entry::LimitCheck(LimitCheck {
            kind: LimitCheckKind::Removal,
            data: tport("rst", Some(EdgeType::Negedge), None),
            reference: tport("ck", None, None),
            limit: Values::default(),
        })],
        r#"        (TIMINGCHECK
                (REMOVAL (negedge rst) ck ())
        )
"#
    )]
#[case::setuphold_scond_ccond(
        vec![Entry::CondPairCheck(
            CondPairCheck::new(
                CondPairKind::SetupHold,
                tport("d", None, None),
                tport("ck", Some(EdgeType::Posedge), None),
                u("0.4"),
                u("0.1"),
                Some(cond("en", Some("en_hi"))),
                Some(cond("! rst", None)),
            )
            .unwrap(),
        )],
        r#"        (TIMINGCHECK
                (SETUPHOLD d (posedge ck) (0.4:0.4:0.4) (0.1:0.1:0.1) (SCOND "en_hi" en) (CCOND ! rst))
        )
"#
    )]
#[case::recrem(
        vec![Entry::CondPairCheck(
            CondPairCheck::new(
                CondPairKind::Recrem,
                tport("rst", Some(EdgeType::Posedge), None),
                tport("ck", Some(EdgeType::Posedge), None),
                u("0.3"),
                u("0.2"),
                None,
                None,
            )
            .unwrap(),
        )],
        r#"        (TIMINGCHECK
                (RECREM (posedge rst) (posedge ck) (0.3:0.3:0.3) (0.2:0.2:0.2))
        )
"#
    )]
#[case::skew(
        vec![Entry::Skew(Skew {
            stamp: tport("ck", Some(EdgeType::Posedge), None),
            check: tport("ck2", Some(EdgeType::Negedge), None),
            limit: u("0.05"),
        })],
        r#"        (TIMINGCHECK
                (SKEW (posedge ck) (negedge ck2) (0.05:0.05:0.05))
        )
"#
    )]
#[case::bidirectskew(
        vec![Entry::BidirectSkew(
            BidirectSkew::new(
                tport("a", None, None),
                tport("b", Some(EdgeType::Posedge), None),
                u("0.1"),
                u("0.2"),
            )
            .unwrap(),
        )],
        r#"        (TIMINGCHECK
                (BIDIRECTSKEW a (posedge b) (0.1:0.1:0.1) (0.2:0.2:0.2))
        )
"#
    )]
#[case::nochange(
        vec![Entry::NoChange(
            NoChange::new(
                tport("we", Some(EdgeType::Negedge), None),
                tport("addr[7:0]", None, None),
                u("0.1"),
                u("0.2"),
            )
            .unwrap(),
        )],
        r#"        (TIMINGCHECK
                (NOCHANGE (negedge we) addr[7:0] (0.1:0.1:0.1) (0.2:0.2:0.2))
        )
"#
    )]
#[case::width(
        vec![Entry::OnePortCheck(
            OnePortCheck::new(OnePortKind::Width, tport("ck", Some(EdgeType::Posedge), None), u("2")).unwrap(),
        )],
        r#"        (TIMINGCHECK
                (WIDTH (posedge ck) (2.0:2.0:2.0))
        )
"#
    )]
#[case::period(
        vec![Entry::OnePortCheck(
            OnePortCheck::new(OnePortKind::Period, tport("ck", None, Some(cond("en", None))), u("10")).unwrap(),
        )],
        r#"        (TIMINGCHECK
                (PERIOD (COND en ck) (10.0:10.0:10.0))
        )
"#
    )]
#[case::pathconstraint_named(
        vec![Entry::PathConstraint(
            PathConstraint::new(
                vec!["u/a".into(), "u/y".into(), "v/d".into()],
                u("2"),
                u("2.5"),
                Some("p1".into()),
            )
            .unwrap(),
        )],
        r#"        (TIMINGENV
                (PATHCONSTRAINT (NAME "p1") u/a u/y v/d (2.0:2.0:2.0) (2.5:2.5:2.5))
        )
"#
    )]
#[case::pathconstraint_unnamed(
        vec![Entry::PathConstraint(
            PathConstraint::new(vec!["a".into(), "y".into()], u("2"), u("2.5"), None).unwrap(),
        )],
        r#"        (TIMINGENV
                (PATHCONSTRAINT a y (2.0:2.0:2.0) (2.5:2.5:2.5))
        )
"#
    )]
#[case::sum_with_fall(
        vec![Entry::PathSetConstraint(
            PathSetConstraint::new(
                PathSetKind::Sum,
                vec![
                    ConstraintPath {
                        start: "a".into(),
                        end: "b".into(),
                    },
                    ConstraintPath {
                        start: "c".into(),
                        end: "d".into(),
                    },
                    ConstraintPath {
                        start: "e".into(),
                        end: "f".into(),
                    },
                ],
                u("5"),
                Some(u("6")),
            )
            .unwrap(),
        )],
        r#"        (TIMINGENV
                (SUM (a b) (c d) (e f) (5.0:5.0:5.0) (6.0:6.0:6.0))
        )
"#
    )]
#[case::diff_without_fall(
        vec![Entry::PathSetConstraint(
            PathSetConstraint::new(
                PathSetKind::Diff,
                vec![
                    ConstraintPath {
                        start: "a".into(),
                        end: "b".into(),
                    },
                    ConstraintPath {
                        start: "c".into(),
                        end: "d".into(),
                    },
                ],
                u("1"),
                None,
            )
            .unwrap(),
        )],
        r#"        (TIMINGENV
                (DIFF (a b) (c d) (1.0:1.0:1.0))
        )
"#
    )]
#[case::periodconstraint_exception(
        vec![Entry::PeriodConstraint(
            PeriodConstraint::new("ck".into(), u("10"), vec!["u_ff".into(), "".into()]).unwrap(),
        )],
        r#"        (TIMINGENV
                (PERIODCONSTRAINT ck (10.0:10.0:10.0) (EXCEPTION (INSTANCE u_ff) (INSTANCE)))
        )
"#
    )]
#[case::periodconstraint_plain(
        vec![Entry::PeriodConstraint(
            PeriodConstraint::new("ck".into(), u("10"), vec![]).unwrap(),
        )],
        r#"        (TIMINGENV
                (PERIODCONSTRAINT ck (10.0:10.0:10.0))
        )
"#
    )]
#[case::skewconstraint(
        vec![Entry::SkewConstraint(
            SkewConstraint::new(port("ck", Some(EdgeType::Posedge)), u("0.2")).unwrap(),
        )],
        r#"        (TIMINGENV
                (SKEWCONSTRAINT (posedge ck) (0.2:0.2:0.2))
        )
"#
    )]
#[case::arrival_with_reference(
        vec![Entry::EdgeEnv(
            EdgeEnv::new(
                EdgeEnvKind::Arrival,
                "d".into(),
                [u("1"), u("2"), u("1"), u("2")],
                Some(port("ck", Some(EdgeType::Posedge))),
            )
            .unwrap(),
        )],
        r#"        (TIMINGENV
                (ARRIVAL (posedge ck) d (1.0:1.0:1.0) (2.0:2.0:2.0) (1.0:1.0:1.0) (2.0:2.0:2.0))
        )
"#
    )]
#[case::departure(
        vec![Entry::EdgeEnv(
            EdgeEnv::new(
                EdgeEnvKind::Departure,
                "q".into(),
                [u("3"), u("4"), u("3"), Values::default()],
                None,
            )
            .unwrap(),
        )],
        r#"        (TIMINGENV
                (DEPARTURE q (3.0:3.0:3.0) (4.0:4.0:4.0) (3.0:3.0:3.0) ())
        )
"#
    )]
#[case::slack_with_period(
        vec![Entry::Slack(
            Slack::new("d".into(), [u("0.5"), u("0.6"), u("0.1"), u("0.2")], Some(n("10"))).unwrap(),
        )],
        r#"        (TIMINGENV
                (SLACK d (0.5:0.5:0.5) (0.6:0.6:0.6) (0.1:0.1:0.1) (0.2:0.2:0.2) 10.0)
        )
"#
    )]
#[case::slack_without_period(
        vec![Entry::Slack(
            Slack::new("d".into(), [u("0.5"), Values::default(), u("0.1"), u("0.2")], None).unwrap(),
        )],
        r#"        (TIMINGENV
                (SLACK d (0.5:0.5:0.5) () (0.1:0.1:0.1) (0.2:0.2:0.2))
        )
"#
    )]
#[case::waveform(
        vec![Entry::Waveform(
            Waveform::new(
                "ck".into(),
                n("10"),
                vec![
                    WaveformEdge::new(EdgeType::Posedge, vec![n("0")]).unwrap(),
                    WaveformEdge::new(EdgeType::Negedge, vec![n("5"), n("5.5")]).unwrap(),
                ],
            )
            .unwrap(),
        )],
        r#"        (TIMINGENV
                (WAVEFORM ck 10.0 (posedge 0.0) (negedge 5.0 5.5))
        )
"#
    )]
#[case::label_both_modes(
        vec![
            Entry::Label(Label {
                name: "tw_ck".into(),
                mode: DelayMode::Increment,
                delay: delay(vec![u("0.1")]),
            }),
            Entry::Label(Label {
                name: "tpd_a_y".into(),
                mode: DelayMode::Absolute,
                delay: delay(vec![u("1"), u("2")]),
            }),
        ],
        r#"        (LABEL
            (ABSOLUTE
                (tpd_a_y (1.0:1.0:1.0)(2.0:2.0:2.0))
            )
            (INCREMENT
                (tw_ck (0.1:0.1:0.1))
            )
        )
"#
    )]
#[case::partial_and_empty_rvalues(
        vec![Entry::Port(PortDelay {
            mode: DelayMode::Absolute,
            delay: delay(vec![
                v(Some("1"), None, None),
                v(None, Some("2"), None),
                v(None, None, Some("3")),
                Values::default(),
                u("4"),
                Values::default(),
            ]),
            cond: None,
            port: port("p", None),
        })],
        r#"        (DELAY
            (ABSOLUTE
                (PORT p (1.0::)(:2.0:)(::3.0)()(4.0:4.0:4.0)())
            )
        )
"#
    )]
#[case::grouped_in_block_order(
        vec![
            Entry::PathPulse(PathPulse::new(PulseKind::Time, None, u("1"), None).unwrap()),
            Entry::Label(Label {
                name: "l".into(),
                mode: DelayMode::Absolute,
                delay: delay(vec![u("1")]),
            }),
            Entry::Port(PortDelay {
                mode: DelayMode::Increment,
                delay: delay(vec![u("1")]),
                cond: None,
                port: port("inc", None),
            }),
            Entry::OnePortCheck(OnePortCheck::new(OnePortKind::Width, tport("ck", None, None), u("1")).unwrap()),
            Entry::Port(PortDelay {
                mode: DelayMode::Absolute,
                delay: delay(vec![u("1")]),
                cond: None,
                port: port("abs1", None),
            }),
            Entry::PeriodConstraint(PeriodConstraint::new("ck".into(), u("10"), vec![]).unwrap()),
            Entry::PathPulse(
                PathPulse::new(PulseKind::Percent, Some(("a".into(), "y".into())), u("10"), None).unwrap()
            ),
            Entry::Port(PortDelay {
                mode: DelayMode::Absolute,
                delay: delay(vec![u("2")]),
                cond: None,
                port: port("abs2", None),
            }),
            Entry::LimitCheck(LimitCheck {
                kind: LimitCheckKind::Setup,
                data: tport("d", None, None),
                reference: tport("ck", None, None),
                limit: u("1"),
            }),
        ],
        r#"        (DELAY
            (ABSOLUTE
                (PORT abs1 (1.0:1.0:1.0))
                (PORT abs2 (2.0:2.0:2.0))
            )
            (INCREMENT
                (PORT inc (1.0:1.0:1.0))
            )
            (PATHPULSE (1.0:1.0:1.0))
            (PATHPULSEPERCENT a y (10.0:10.0:10.0))
        )
        (TIMINGCHECK
                (WIDTH ck (1.0:1.0:1.0))
                (SETUP d ck (1.0:1.0:1.0))
        )
        (TIMINGENV
                (PERIODCONSTRAINT ck (10.0:10.0:10.0))
        )
        (LABEL
            (ABSOLUTE
                (l (1.0:1.0:1.0))
            )
        )
"#
    )]
fn entries_write_as_python(#[case] entries: Vec<Entry>, #[case] body: &str) {
    assert_eq!(emit_entries(entries), framed(body));
}

#[rstest]
#[case("0.050", "0.05")]
#[case("3", "3.0")]
#[case("100", "100.0")]
#[case("1E-5", "1e-05")]
#[case("0.0001", "0.0001")]
#[case("0.001", "0.001")]
#[case("1E+16", "1e+16")]
#[case("1E+15", "1000000000000000.0")]
#[case("12345678901234567", "1.2345678901234567e+16")]
#[case("0.12345678901234567890", "0.1234567890123456789")]
#[case("-0.5", "-0.5")]
#[case("0", "0.0")]
#[case("0.000", "0.0")]
#[case("-1.250E+3", "-1250.0")]
fn numbers_write_as_python(#[case] value: &str, #[case] written: &str) {
    let entry = Entry::Port(PortDelay {
        mode: DelayMode::Absolute,
        delay: delay(vec![u(value)]),
        cond: None,
        port: port("p", None),
    });
    let body = format!(
        "        (DELAY\n            (ABSOLUTE\n                (PORT p ({written}:{written}:{written}))\n            )\n        )\n"
    );
    assert_eq!(emit_entries(vec![entry]), framed(&body));
}

#[rstest]
#[case::every_field(
        Header {
            sdfversion: Some("3.0".into()),
            design: Some("top".into()),
            vendor: Some("v".into()),
            program: Some("p".into()),
            version: Some("1.2".into()),
            date: Some("today".into()),
            voltage: Some("1.8:1.8:1.8".into()),
            process: Some("best".into()),
            temperature: Some("25:25:25".into()),
            divider: Some(Divider::Slash),
            timescale: Some(Timescale {
                value: TimescaleValue::Ten,
                unit: TimeUnit::Ps,
            }),
        },
        r#"(DELAYFILE
    (SDFVERSION "3.0")
    (DESIGN "top")
    (DATE "today")
    (VENDOR "v")
    (PROGRAM "p")
    (VERSION "1.2")
    (DIVIDER /)
    (VOLTAGE 1.8:1.8:1.8)
    (PROCESS "best")
    (TEMPERATURE 25:25:25)
    (TIMESCALE 10ps)

)
"#
    )]
#[case::none(
        Header { ..Header::default() },
        r#"(DELAYFILE

)
"#
    )]
#[case::empty_process(
        Header {
            process: Some("".into()),
            ..Header::default()
        },
        r#"(DELAYFILE
    (PROCESS "")

)
"#
    )]
#[case::dot_divider_and_timescale(
        Header {
            divider: Some(Divider::Dot),
            timescale: Some(Timescale {
                value: TimescaleValue::Hundred,
                unit: TimeUnit::Us,
            }),
            ..Header::default()
        },
        r#"(DELAYFILE
    (DIVIDER .)
    (TIMESCALE 100us)

)
"#
    )]
fn header_writes_set_fields_in_ieee_order(#[case] header: Header, #[case] expected: &str) {
    let file = SdfFile {
        header,
        ..SdfFile::default()
    };
    assert_eq!(emit_sdf(&file, CellTypeCase::AsWritten), expected);
}

#[rstest]
#[case::as_written(
    CellTypeCase::AsWritten,
    r#"(DELAYFILE

    (CELL
        (CELLTYPE "A")
        (INSTANCE x)
    )
    (CELL
        (CELLTYPE "Z")
        (INSTANCE )
    )
    (CELL
        (CELLTYPE "b")
        (INSTANCE I1)
    )
    (CELL
        (CELLTYPE "b")
        (INSTANCE i10)
    )
    (CELL
        (CELLTYPE "b")
        (INSTANCE i2)
    )
    (CELL
        (CELLTYPE "straße")
        (INSTANCE u)
    )
)
"#
)]
#[case::upper(
    CellTypeCase::Upper,
    r#"(DELAYFILE

    (CELL
        (CELLTYPE "A")
        (INSTANCE x)
    )
    (CELL
        (CELLTYPE "Z")
        (INSTANCE )
    )
    (CELL
        (CELLTYPE "B")
        (INSTANCE I1)
    )
    (CELL
        (CELLTYPE "B")
        (INSTANCE i10)
    )
    (CELL
        (CELLTYPE "B")
        (INSTANCE i2)
    )
    (CELL
        (CELLTYPE "STRASSE")
        (INSTANCE u)
    )
)
"#
)]
fn cells_and_instances_write_in_sorted_order(#[case] cell_type_case: CellTypeCase, #[case] expected: &str) {
    let mut builder = SdfBuilder::new();
    for (cell_type, instance) in [
        ("b", "i2"),
        ("b", "i10"),
        ("b", "I1"),
        ("A", "x"),
        ("straße", "u"),
        ("Z", ""),
    ] {
        builder.add_cell(cell_type, instance);
    }
    assert_eq!(emit_sdf(&builder.build(), cell_type_case), expected);
}

#[rstest]
#[case::empty(
        SdfFile { header: Header { sdfversion: Some("1.2".into()), ..Header::default() }, ..SdfFile::default() },
        include_str!("../../../tests/data/golden/empty.sdf")
    )]
#[case::sdf30_constructs(sdf30_constructs(), include_str!("../../../tests/data/golden/sdf30_constructs.sdf"))]
fn golden_models_write_the_golden_file(#[case] file: SdfFile, #[case] golden: &str) {
    assert_eq!(emit_sdf(&file, CellTypeCase::AsWritten), golden);
}
