use crate::entries::Entry;
use crate::file::{Header, SdfFile};

#[derive(Clone, Debug, Default)]
pub struct SdfBuilder {
    file: SdfFile,
}

impl SdfBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_header(&mut self, header: Header) -> &mut Self {
        self.file.header = std::mem::take(&mut self.file.header).merged(header);
        self
    }

    pub fn add_cell(&mut self, cell_type: impl Into<String>, instance: impl Into<String>) -> CellBuilder<'_> {
        let entries = self
            .file
            .cells
            .entry(cell_type.into())
            .or_default()
            .entry(instance.into())
            .or_default();
        CellBuilder { entries }
    }

    pub fn build(self) -> SdfFile {
        self.file
    }
}

pub struct CellBuilder<'a> {
    entries: &'a mut Vec<Entry>,
}

impl CellBuilder<'_> {
    pub fn add(&mut self, entry: impl Into<Entry>) -> &mut Self {
        self.entries.push(entry.into());
        self
    }
}
