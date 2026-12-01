//! Track Fragment Box (traf) parsing and serialization.
//!
//! The Track Fragment Box contains fragment-specific information for a track.
//!
//! ```text
//! aligned(8) class TrackFragmentBox extends Box('traf') {
//! }
//! ```

use crate::boxes::saio::{self, SampleAuxiliaryInformationOffsetsBox as _, SampleAuxiliaryInformationOffsetsBoxOwned};
use crate::boxes::saiz::{self, SampleAuxiliaryInformationSizesBox as _, SampleAuxiliaryInformationSizesBoxOwned};
use crate::boxes::sbgp::{self, SampleToGroupBox as _, SampleToGroupBoxOwned};
use crate::boxes::sdtp::{self, SampleDependencyTypeBox as _, SampleDependencyTypeBoxOwned};
use crate::boxes::senc::{self, SampleEncryptionBox as _, SampleEncryptionBoxOwned};
use crate::boxes::sgpd::{self, SampleGroupDescriptionBox as _, SampleGroupDescriptionBoxOwned};
use crate::boxes::subs::{self, SubSampleInformationBox as _, SubSampleInformationBoxOwned};
use crate::boxes::tfdt::{self, TrackFragmentBaseMediaDecodeTimeBox as _, TrackFragmentBaseMediaDecodeTimeBoxOwned};
use crate::boxes::tfhd::{self, TrackFragmentHeaderBox as _, TrackFragmentHeaderBoxOwned};
use crate::boxes::trun::{self, TrackRunBox as _, TrackRunBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for TrackFragmentBox.
pub const BOX_TYPE: BoxCode = BoxCode::TRAF;

/// A typed child of a TrackFragmentBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackFragmentChild {
    /// A TrackFragmentHeaderBox child.
    Tfhd(TrackFragmentHeaderBoxOwned),
    /// A TrackFragmentBaseMediaDecodeTimeBox child.
    Tfdt(TrackFragmentBaseMediaDecodeTimeBoxOwned),
    /// A TrackRunBox child.
    Trun(TrackRunBoxOwned),
    /// A SampleToGroupBox child.
    Sbgp(SampleToGroupBoxOwned),
    /// A SampleGroupDescriptionBox child.
    Sgpd(SampleGroupDescriptionBoxOwned),
    /// A SampleAuxiliaryInformationSizesBox child.
    Saiz(SampleAuxiliaryInformationSizesBoxOwned),
    /// A SampleAuxiliaryInformationOffsetsBox child.
    Saio(SampleAuxiliaryInformationOffsetsBoxOwned),
    /// A SampleDependencyTypeBox child.
    Sdtp(SampleDependencyTypeBoxOwned),
    /// A SubSampleInformationBox child.
    Subs(SubSampleInformationBoxOwned),
    /// A SampleEncryptionBox child.
    Senc(SampleEncryptionBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for TrackFragmentChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Tfhd(_) => tfhd::BOX_TYPE,
            Self::Tfdt(_) => tfdt::BOX_TYPE,
            Self::Trun(_) => trun::BOX_TYPE,
            Self::Sbgp(_) => sbgp::BOX_TYPE,
            Self::Sgpd(_) => sgpd::BOX_TYPE,
            Self::Saiz(_) => saiz::BOX_TYPE,
            Self::Saio(_) => saio::BOX_TYPE,
            Self::Sdtp(_) => sdtp::BOX_TYPE,
            Self::Subs(_) => subs::BOX_TYPE,
            Self::Senc(_) => senc::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Tfhd(b) => b.box_size(),
            Self::Tfdt(b) => b.box_size(),
            Self::Trun(b) => b.box_size(),
            Self::Sbgp(b) => b.box_size(),
            Self::Sgpd(b) => b.box_size(),
            Self::Saiz(b) => b.box_size(),
            Self::Saio(b) => b.box_size(),
            Self::Sdtp(b) => b.box_size(),
            Self::Subs(b) => b.box_size(),
            Self::Senc(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl TrackFragmentChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Tfhd(b) => b.write_to(writer),
            Self::Tfdt(b) => b.write_to(writer),
            Self::Trun(b) => b.write_to(writer),
            Self::Sbgp(b) => b.write_to(writer),
            Self::Sgpd(b) => b.write_to(writer),
            Self::Saiz(b) => b.write_to(writer),
            Self::Saio(b) => b.write_to(writer),
            Self::Sdtp(b) => b.write_to(writer),
            Self::Subs(b) => b.write_to(writer),
            Self::Senc(b) => b.write_to(writer, senc::ASSUMED_IV_SIZE),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for TrackFragmentChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            tfhd::BOX_TYPE => typed(iter, info, Self::Tfhd),
            tfdt::BOX_TYPE => typed(iter, info, Self::Tfdt),
            trun::BOX_TYPE => typed(iter, info, Self::Trun),
            sbgp::BOX_TYPE => typed(iter, info, Self::Sbgp),
            sgpd::BOX_TYPE => typed(iter, info, Self::Sgpd),
            saiz::BOX_TYPE => typed(iter, info, Self::Saiz),
            saio::BOX_TYPE => typed(iter, info, Self::Saio),
            sdtp::BOX_TYPE => typed(iter, info, Self::Sdtp),
            subs::BOX_TYPE => typed(iter, info, Self::Subs),
            senc::BOX_TYPE => typed(iter, info, Self::Senc),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing TrackFragmentBox data.
pub trait TrackFragmentBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw TrackFragmentBox bytes.
#[derive(Clone, Copy)]
pub struct TrackFragmentBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> TrackFragmentBoxView<'a> {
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

impl<'a> TrackFragmentBox for TrackFragmentBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for TrackFragmentBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackFragmentBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of TrackFragmentBox data.
#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(Default)]
pub struct TrackFragmentBoxOwned {
    /// Typed child boxes.
    pub children: Vec<TrackFragmentChild>,
}

impl TrackFragmentBoxOwned {
    /// Creates a new empty TrackFragmentBoxOwned.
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

    /// Returns the TrackFragmentHeaderBox child, if present.
    pub fn tfhd(&self) -> Option<&TrackFragmentHeaderBoxOwned> {
        self.children.iter().find_map(|c| match c {
            TrackFragmentChild::Tfhd(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the TrackFragmentBaseMediaDecodeTimeBox child, if present.
    pub fn tfdt(&self) -> Option<&TrackFragmentBaseMediaDecodeTimeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            TrackFragmentChild::Tfdt(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all TrackRunBox children.
    pub fn trun(&self) -> impl Iterator<Item = &TrackRunBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            TrackFragmentChild::Trun(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleToGroupBox children.
    pub fn sbgp(&self) -> impl Iterator<Item = &SampleToGroupBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            TrackFragmentChild::Sbgp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleGroupDescriptionBox children.
    pub fn sgpd(&self) -> impl Iterator<Item = &SampleGroupDescriptionBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            TrackFragmentChild::Sgpd(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleAuxiliaryInformationSizesBox children.
    pub fn saiz(&self) -> impl Iterator<Item = &SampleAuxiliaryInformationSizesBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            TrackFragmentChild::Saiz(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleAuxiliaryInformationOffsetsBox children.
    pub fn saio(&self) -> impl Iterator<Item = &SampleAuxiliaryInformationOffsetsBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            TrackFragmentChild::Saio(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SampleDependencyTypeBox child, if present.
    pub fn sdtp(&self) -> Option<&SampleDependencyTypeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            TrackFragmentChild::Sdtp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SubSampleInformationBox child, if present.
    pub fn subs(&self) -> Option<&SubSampleInformationBoxOwned> {
        self.children.iter().find_map(|c| match c {
            TrackFragmentChild::Subs(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SampleEncryptionBox child, if present.
    pub fn senc(&self) -> Option<&SampleEncryptionBoxOwned> {
        self.children.iter().find_map(|c| match c {
            TrackFragmentChild::Senc(b) => Some(b),
            _ => None,
        })
    }

    /// Adds a TrackFragmentHeaderBox child.
    pub fn add_tfhd(&mut self, b: TrackFragmentHeaderBoxOwned) {
        self.children.push(TrackFragmentChild::Tfhd(b));
    }

    /// Adds a TrackFragmentBaseMediaDecodeTimeBox child.
    pub fn add_tfdt(&mut self, b: TrackFragmentBaseMediaDecodeTimeBoxOwned) {
        self.children.push(TrackFragmentChild::Tfdt(b));
    }

    /// Adds a TrackRunBox child.
    pub fn add_trun(&mut self, b: TrackRunBoxOwned) {
        self.children.push(TrackFragmentChild::Trun(b));
    }

    /// Adds a SampleToGroupBox child.
    pub fn add_sbgp(&mut self, b: SampleToGroupBoxOwned) {
        self.children.push(TrackFragmentChild::Sbgp(b));
    }

    /// Adds a SampleGroupDescriptionBox child.
    pub fn add_sgpd(&mut self, b: SampleGroupDescriptionBoxOwned) {
        self.children.push(TrackFragmentChild::Sgpd(b));
    }

    /// Adds a SampleAuxiliaryInformationSizesBox child.
    pub fn add_saiz(&mut self, b: SampleAuxiliaryInformationSizesBoxOwned) {
        self.children.push(TrackFragmentChild::Saiz(b));
    }

    /// Adds a SampleAuxiliaryInformationOffsetsBox child.
    pub fn add_saio(&mut self, b: SampleAuxiliaryInformationOffsetsBoxOwned) {
        self.children.push(TrackFragmentChild::Saio(b));
    }

    /// Adds a SampleDependencyTypeBox child.
    pub fn add_sdtp(&mut self, b: SampleDependencyTypeBoxOwned) {
        self.children.push(TrackFragmentChild::Sdtp(b));
    }

    /// Adds a SubSampleInformationBox child.
    pub fn add_subs(&mut self, b: SubSampleInformationBoxOwned) {
        self.children.push(TrackFragmentChild::Subs(b));
    }

    /// Adds a SampleEncryptionBox child.
    pub fn add_senc(&mut self, b: SampleEncryptionBoxOwned) {
        self.children.push(TrackFragmentChild::Senc(b));
    }
}

impl TrackFragmentBox for TrackFragmentBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(TrackFragmentBoxView, TrackFragmentBoxOwned);

crate::boxes::container_box!(TrackFragmentBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_traf() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"traf");

        let view = TrackFragmentBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }
}
