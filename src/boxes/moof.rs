//! Movie Fragment Box (moof) parsing and serialization.
//!
//! The Movie Fragment Box extends the movie in time.
//!
//! ```text
//! aligned(8) class MovieFragmentBox extends Box('moof') {
//! }
//! ```

use crate::boxes::meta::{
    self, MetadataBox as _, MetadataBoxOwned,
};
use crate::boxes::mfhd::{
    self, MovieFragmentHeaderBox as _, MovieFragmentHeaderBoxOwned,
};
use crate::boxes::traf::{
    self, TrackFragmentBox as _, TrackFragmentBoxOwned,
};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for MovieFragmentBox.
pub const BOX_TYPE: BoxCode = BoxCode::MOOF;

/// A typed child of a MovieFragmentBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MovieFragmentChild {
    /// A MovieFragmentHeaderBox child.
    Mfhd(MovieFragmentHeaderBoxOwned),
    /// A TrackFragmentBox child.
    Traf(TrackFragmentBoxOwned),
    /// A MetadataBox child.
    Meta(MetadataBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for MovieFragmentChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Mfhd(_) => mfhd::BOX_TYPE,
            Self::Traf(_) => traf::BOX_TYPE,
            Self::Meta(_) => meta::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Mfhd(b) => b.box_size(),
            Self::Traf(b) => b.box_size(),
            Self::Meta(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl MovieFragmentChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Mfhd(b) => b.write_to(writer),
            Self::Traf(b) => b.write_to(writer),
            Self::Meta(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for MovieFragmentChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            mfhd::BOX_TYPE => typed(iter, info, Self::Mfhd),
            traf::BOX_TYPE => typed(iter, info, Self::Traf),
            meta::BOX_TYPE => typed(iter, info, Self::Meta),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing MovieFragmentBox data.
pub trait MovieFragmentBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw MovieFragmentBox bytes.
#[derive(Clone, Copy)]
pub struct MovieFragmentBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> MovieFragmentBoxView<'a> {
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

impl<'a> MovieFragmentBox for MovieFragmentBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for MovieFragmentBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MovieFragmentBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of MovieFragmentBox data.
#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(Default)]
pub struct MovieFragmentBoxOwned {
    /// Typed child boxes.
    pub children: Vec<MovieFragmentChild>,
}

impl MovieFragmentBoxOwned {
    /// Creates a new empty MovieFragmentBoxOwned.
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

    /// Returns the first MovieFragmentHeaderBox child, if present.
    pub fn mfhd(&self) -> Option<&MovieFragmentHeaderBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MovieFragmentChild::Mfhd(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over TrackFragmentBox children.
    pub fn traf(&self) -> impl Iterator<Item = &TrackFragmentBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            MovieFragmentChild::Traf(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the first MetadataBox child, if present.
    pub fn meta(&self) -> Option<&MetadataBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MovieFragmentChild::Meta(b) => Some(b),
            _ => None,
        })
    }

    /// Adds a MovieFragmentHeaderBox child.
    pub fn add_mfhd(&mut self, b: MovieFragmentHeaderBoxOwned) {
        self.children.push(MovieFragmentChild::Mfhd(b));
    }

    /// Adds a TrackFragmentBox child.
    pub fn add_traf(&mut self, b: TrackFragmentBoxOwned) {
        self.children.push(MovieFragmentChild::Traf(b));
    }

    /// Adds a MetadataBox child.
    pub fn add_meta(&mut self, b: MetadataBoxOwned) {
        self.children.push(MovieFragmentChild::Meta(b));
    }
}

impl MovieFragmentBox for MovieFragmentBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(MovieFragmentBoxView, MovieFragmentBoxOwned);

crate::boxes::container_box!(MovieFragmentBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_moof() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"moof");

        let view = MovieFragmentBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }
}
