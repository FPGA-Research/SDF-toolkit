use super::{delay, emit_entries, framed, port, u};
use rstest::rstest;
use sdf::{
    CellTypeCase, DelayMode, Divider, Entry, Header, PortDelay, SdfBuilder, SdfFile, TimeUnit, Timescale,
    TimescaleValue, emit_sdf,
};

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
