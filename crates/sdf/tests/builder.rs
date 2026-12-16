use rstest::rstest;
use sdf::{DelayMode, DelayValues, Entry, Header, PortDelay, PortSpec, SdfBuilder, Values};

fn port_delay(port: &str) -> PortDelay {
    PortDelay {
        mode: DelayMode::Absolute,
        delay: DelayValues::of([Values::default()]).unwrap(),
        cond: None,
        port: PortSpec::plain(port),
    }
}

#[rstest]
fn later_header_fields_override_earlier_ones() {
    let mut builder = SdfBuilder::new();
    builder.set_header(Header {
        design: Some("a".into()),
        vendor: Some("v".into()),
        ..Header::default()
    });
    builder.set_header(Header {
        design: Some("b".into()),
        ..Header::default()
    });
    let header = builder.build().header;
    assert_eq!(
        (header.design.as_deref(), header.vendor.as_deref()),
        (Some("b"), Some("v"))
    );
}

#[rstest]
#[case(vec![("BUF", "u0", "A"), ("BUF", "u0", "B"), ("INV", "u1", "A"), ("BUF", "u0", "C")], vec![("BUF", "u0", vec!["A", "B", "C"]), ("INV", "u1", vec!["A"])])]
fn entries_keep_the_order_they_were_added(
    #[case] adds: Vec<(&str, &str, &str)>,
    #[case] expected: Vec<(&str, &str, Vec<&str>)>,
) {
    let mut builder = SdfBuilder::new();
    for (cell_type, instance, port) in adds {
        builder.add_cell(cell_type, instance).add(port_delay(port));
    }
    let file = builder.build();
    for (cell_type, instance, ports) in expected {
        let got: Vec<&str> = file.cells[cell_type][instance]
            .iter()
            .map(|e| match e {
                Entry::Port(p) => p.port.port.as_str(),
                other => panic!("unexpected entry {other:?}"),
            })
            .collect();
        assert_eq!(got, ports);
    }
}
