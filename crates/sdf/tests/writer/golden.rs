use super::{cond, delay, n, port, tport, u, v};
use rstest::rstest;
use sdf::{
    CellTypeCase, CondPairCheck, CondPairKind, DelayCond, DelayMode, DelayValues, Delval, Device, Divider, EdgeEnv,
    EdgeEnvKind, EdgeType, Entry, Header, Iopath, Label, LimitCheck, LimitCheckKind, NetDelay, NoChange,
    PathConstraint, PathPulse, PeriodConstraint, PulseKind, PulseLimits, Retain, SdfBuilder, SdfFile, Skew,
    SkewConstraint, Slack, TimeUnit, Timescale, TimescaleValue, Values, Waveform, WaveformEdge, emit_sdf,
};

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
#[case::empty(
        SdfFile { header: Header { sdfversion: Some("1.2".into()), ..Header::default() }, ..SdfFile::default() },
        include_str!("../../../../tests/data/golden/empty.sdf")
    )]
#[case::sdf30_constructs(sdf30_constructs(), include_str!("../../../../tests/data/golden/sdf30_constructs.sdf"))]
fn golden_models_write_the_golden_file(#[case] file: SdfFile, #[case] golden: &str) {
    assert_eq!(emit_sdf(&file, CellTypeCase::AsWritten), golden);
}
