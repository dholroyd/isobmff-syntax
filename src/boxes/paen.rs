//! Partition Entry Box (paen) parsing and serialization.
//!
//! The Partition Entry Box is a container for file partition information.
//!
//! ```text
//! aligned(8) class PartitionEntry extends Box('paen') {
//!    FilePartitionBox blocks_and_symbols;
//!    FECReservoirBox FEC_symbol_locations; //optional
//!    FileReservoirBox File_symbol_locations; //optional
//! }
//! ```

use crate::boxes::fecr::{
    self, FECReservoirBox as _, FECReservoirBoxOwned,
};
use crate::boxes::fire::{
    self, FileReservoirBox as _, FileReservoirBoxOwned,
};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for PartitionEntryBox.
pub const BOX_TYPE: BoxCode = BoxCode::PAEN;

/// A typed child of a PartitionEntryBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartitionEntryChild {
    /// An FECReservoirBox child.
    Fecr(FECReservoirBoxOwned),
    /// A FileReservoirBox child.
    Fire(FileReservoirBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for PartitionEntryChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Fecr(_) => fecr::BOX_TYPE,
            Self::Fire(_) => fire::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Fecr(b) => b.box_size(),
            Self::Fire(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl PartitionEntryChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Fecr(b) => b.write_to(writer),
            Self::Fire(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for PartitionEntryChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            fecr::BOX_TYPE => typed(iter, info, Self::Fecr),
            fire::BOX_TYPE => typed(iter, info, Self::Fire),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing PartitionEntryBox data.
pub trait PartitionEntryBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw PartitionEntryBox bytes.
#[derive(Clone, Copy)]
pub struct PartitionEntryBoxView<'a> {
    data: &'a [u8],
    size: u64,
}

impl<'a> PartitionEntryBoxView<'a> {
    /// Creates a new view over the given bytes.
    pub fn new(data: &'a [u8]) -> Result<Self, ParseError> {
        let header = BoxHeader::parse(data, data.len())?;
        header.validate(data, BOX_TYPE, 0, SizeCheck::Prefix)?;
        Ok(Self { data, size: header.size })
    }

    /// Returns the underlying byte slice.
    #[inline]
    pub fn as_bytes(&self) -> &'a [u8] {
        self.data
    }
}

impl<'a> PartitionEntryBox for PartitionEntryBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.size
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

impl std::fmt::Debug for PartitionEntryBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PartitionEntryBoxView")
            .finish()
    }
}

/// An owned representation of PartitionEntryBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PartitionEntryBoxOwned {
    /// Typed child boxes.
    pub children: Vec<PartitionEntryChild>,
}

impl PartitionEntryBoxOwned {
    /// Creates a new PartitionEntryBoxOwned.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the serialized size of the box.
    fn serialized_size(&self) -> u64 {
        let payload = self.children.iter().map(|c| c.box_size()).sum::<u64>();
        header_size_for_payload(payload) + payload
    }

    /// Writes the box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        let size = self.serialized_size();
        write_box_header(writer, size, BOX_TYPE)?;

        for child in &self.children {
            child.write_to(writer)?;
        }

        Ok(())
    }

    /// Returns the first FECReservoirBox child, if present.
    pub fn fecr(&self) -> Option<&FECReservoirBoxOwned> {
        self.children.iter().find_map(|c| match c {
            PartitionEntryChild::Fecr(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the first FileReservoirBox child, if present.
    pub fn fire(&self) -> Option<&FileReservoirBoxOwned> {
        self.children.iter().find_map(|c| match c {
            PartitionEntryChild::Fire(b) => Some(b),
            _ => None,
        })
    }

    /// Adds an FECReservoirBox child.
    pub fn add_fecr(&mut self, b: FECReservoirBoxOwned) {
        self.children.push(PartitionEntryChild::Fecr(b));
    }

    /// Adds a FileReservoirBox child.
    pub fn add_fire(&mut self, b: FileReservoirBoxOwned) {
        self.children.push(PartitionEntryChild::Fire(b));
    }
}

impl PartitionEntryBox for PartitionEntryBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(PartitionEntryBoxView, PartitionEntryBoxOwned);

crate::boxes::container_box!(PartitionEntryBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    fn make_paen() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"paen");
        data
    }

    #[test]
    fn parse_empty_paen() {
        let data = make_paen();
        PartitionEntryBoxView::new(&data).unwrap();
    }

    #[test]
    fn roundtrip() {
        let data = make_paen();
        let view = PartitionEntryBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<PartitionEntryBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
