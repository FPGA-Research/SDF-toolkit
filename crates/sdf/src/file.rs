use crate::entries::Entry;
use crate::enums::Divider;
use crate::values::Timescale;
use indexmap::IndexMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Header {
    pub sdfversion: Option<String>,
    pub design: Option<String>,
    pub vendor: Option<String>,
    pub program: Option<String>,
    pub version: Option<String>,
    pub divider: Option<Divider>,
    pub date: Option<String>,
    pub voltage: Option<String>,
    pub process: Option<String>,
    pub temperature: Option<String>,
    pub timescale: Option<Timescale>,
}

impl Header {
    pub fn effective_timescale(&self) -> Timescale {
        self.timescale.unwrap_or(Timescale::DEFAULT)
    }

    pub fn effective_divider(&self) -> Divider {
        self.divider.unwrap_or(Divider::Dot)
    }

    pub fn merged(self, later: Self) -> Self {
        Self {
            sdfversion: later.sdfversion.or(self.sdfversion),
            design: later.design.or(self.design),
            vendor: later.vendor.or(self.vendor),
            program: later.program.or(self.program),
            version: later.version.or(self.version),
            divider: later.divider.or(self.divider),
            date: later.date.or(self.date),
            voltage: later.voltage.or(self.voltage),
            process: later.process.or(self.process),
            temperature: later.temperature.or(self.temperature),
            timescale: later.timescale.or(self.timescale),
        }
    }
}

pub type Cells = IndexMap<String, IndexMap<String, Vec<Entry>>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SdfFile {
    pub header: Header,
    pub cells: Cells,
}
