//! Edit Box (edts) parsing and serialization.
//!
//! The Edit Box maps the presentation time-line to the media time-line.
//!
//! ```text
//! aligned(8) class EditBox extends Box('edts') {
//! }
//! ```

use crate::boxes::elst::{self, EditListBox as _, EditListBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for EditBox.
pub const BOX_TYPE: BoxCode = BoxCode::EDTS;

/// A typed child of an EditBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditChild {
    /// An EditListBox child.
    Elst(EditListBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for EditChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Elst(_) => elst::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Elst(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl EditChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Elst(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for EditChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            elst::BOX_TYPE => typed(iter, info, Self::Elst),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing EditBox data.
pub trait EditBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw EditBox bytes.
#[derive(Clone, Copy)]
pub struct EditBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> EditBoxView<'a> {
    /// Creates a new view over the given bytes.
    pub fn new(data: &'a [u8]) -> Result<Self, ParseError> {
        let header = BoxHeader::parse(data, data.len())?;
        header.validate(data, BOX_TYPE, 0, SizeCheck::Prefix)?;
        Ok(Self { data, header })
    }

    /// Returns the underlying byte slice.
    #[inline]
    pub fn as_bytes(&self) -> &'a [u8] {
        self.data
    }
}

impl<'a> EditBox for EditBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for EditBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of EditBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EditBoxOwned {
    /// Typed child boxes.
    pub children: Vec<EditChild>,
}

impl EditBoxOwned {
    /// Creates a new empty EditBoxOwned.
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

    /// Returns the first EditListBox child, if present.
    pub fn elst(&self) -> Option<&EditListBoxOwned> {
        self.children.iter().find_map(|c| match c {
            EditChild::Elst(b) => Some(b),
            _ => None,
        })
    }

    /// Adds an EditListBox child.
    pub fn add_elst(&mut self, b: EditListBoxOwned) {
        self.children.push(EditChild::Elst(b));
    }
}

impl EditBox for EditBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(EditBoxView, EditBoxOwned);

crate::boxes::container_box!(EditBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_edts() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"edts");

        let view = EditBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }

    #[test]
    fn roundtrip() {
        let mut data = Vec::new();
        data.extend_from_slice(&24u32.to_be_bytes());
        data.extend_from_slice(b"edts");
        data.extend_from_slice(&16u32.to_be_bytes());
        data.extend_from_slice(b"elst");
        data.extend_from_slice(&[0u8; 8]);

        let view = EditBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<EditBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
