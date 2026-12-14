use strum::{AsRefStr, Display, EnumIter, EnumString, IntoStaticStr};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr,
)]
#[strum(serialize_all = "lowercase", ascii_case_insensitive)]
pub enum EntryType {
    Port,
    Interconnect,
    Iopath,
    Device,
    Netdelay,
    Pathpulse,
    Pathpulsepercent,
    Setup,
    Hold,
    Removal,
    Recovery,
    Width,
    Period,
    Setuphold,
    Recrem,
    Skew,
    Bidirectskew,
    Nochange,
    Pathconstraint,
    Sum,
    Diff,
    Periodconstraint,
    Skewconstraint,
    Arrival,
    Departure,
    Slack,
    Waveform,
    Label,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr,
)]
pub enum EdgeType {
    #[strum(serialize = "posedge")]
    Posedge,
    #[strum(serialize = "negedge")]
    Negedge,
    #[strum(serialize = "01")]
    E01,
    #[strum(serialize = "10")]
    E10,
    #[strum(serialize = "0z")]
    E0Z,
    #[strum(serialize = "z1")]
    EZ1,
    #[strum(serialize = "1z")]
    E1Z,
    #[strum(serialize = "z0")]
    EZ0,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum Corner {
    Min,
    Typ,
    Max,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr)]
pub enum Transition {
    #[strum(serialize = "01")]
    T01,
    #[strum(serialize = "10")]
    T10,
    #[strum(serialize = "0z")]
    T0Z,
    #[strum(serialize = "z1")]
    TZ1,
    #[strum(serialize = "1z")]
    T1Z,
    #[strum(serialize = "z0")]
    TZ0,
    #[strum(serialize = "0x")]
    T0X,
    #[strum(serialize = "x1")]
    TX1,
    #[strum(serialize = "1x")]
    T1X,
    #[strum(serialize = "x0")]
    TX0,
    #[strum(serialize = "xz")]
    TXZ,
    #[strum(serialize = "zx")]
    TZX,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum EdgeSelect {
    Rise,
    Fall,
    Worst,
    Best,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum DelayMode {
    Absolute,
    Increment,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum TimeUnit {
    S,
    Ms,
    Us,
    Ns,
    Ps,
    Fs,
}

impl TimeUnit {
    pub const fn femtoseconds(self) -> u64 {
        match self {
            Self::S => 1_000_000_000_000_000,
            Self::Ms => 1_000_000_000_000,
            Self::Us => 1_000_000_000,
            Self::Ns => 1_000_000,
            Self::Ps => 1_000,
            Self::Fs => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display, EnumString, EnumIter, AsRefStr, IntoStaticStr)]
pub enum Divider {
    #[strum(serialize = ".")]
    Dot,
    #[strum(serialize = "/")]
    Slash,
}

impl Divider {
    pub const fn as_char(self) -> char {
        match self {
            Self::Dot => '.',
            Self::Slash => '/',
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::str::FromStr;

    #[rstest]
    #[case("IOPATH", EntryType::Iopath)]
    #[case("Port", EntryType::Port)]
    #[case("pathpulsepercent", EntryType::Pathpulsepercent)]
    fn entry_type_lookup_ignores_case(#[case] text: &str, #[case] expected: EntryType) {
        assert_eq!(EntryType::from_str(text).unwrap(), expected);
    }

    #[rstest]
    #[case("POSEDGE")]
    #[case("NS")]
    fn other_enums_are_case_sensitive(#[case] text: &str) {
        assert!(EdgeType::from_str(text).is_err());
        assert!(TimeUnit::from_str(text).is_err());
    }

    #[rstest]
    #[case(EdgeType::E0Z, "0z")]
    #[case(EdgeType::Posedge, "posedge")]
    fn edge_type_writes_sdf_spelling(#[case] edge: EdgeType, #[case] text: &str) {
        assert_eq!(edge.to_string(), text);
    }
}
