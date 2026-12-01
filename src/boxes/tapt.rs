//! Track Aperture Mode Dimensions Box (tapt) parsing and serialization.
//!
//! The Track Aperture Mode Dimensions Box is a container for aperture mode
//! dimension boxes (clef, prof, enof).
//!
//! ```text
//! aligned(8) class TrackApertureModeDimensionsBox
//!    extends Box('tapt') {
//! }
//! ```

use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for TrackApertureBox.
pub const BOX_TYPE: BoxCode = BoxCode::new(*b"tapt");

/// A typed child of a TrackApertureBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackApertureChild {
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for TrackApertureChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Other(o) => o.box_size(),
        }
    }
}

impl TrackApertureChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for TrackApertureChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        Ok(Self::Other(opaque(iter, info)))
    }
}

/// Common interface for accessing TrackApertureBox data.
pub trait TrackApertureBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw TrackApertureBox bytes.
#[derive(Clone, Copy)]
pub struct TrackApertureBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> TrackApertureBoxView<'a> {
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

impl<'a> TrackApertureBox for TrackApertureBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for TrackApertureBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackApertureBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of TrackApertureBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TrackApertureBoxOwned {
    /// Typed child boxes.
    pub children: Vec<TrackApertureChild>,
}

impl TrackApertureBoxOwned {
    /// Creates a new empty TrackApertureBoxOwned.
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
}

impl TrackApertureBox for TrackApertureBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(TrackApertureBoxView, TrackApertureBoxOwned);

crate::boxes::container_box!(TrackApertureBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_tapt() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"tapt");

        let view = TrackApertureBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }

    #[test]
    fn roundtrip() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"tapt");

        let view = TrackApertureBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<TrackApertureBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
