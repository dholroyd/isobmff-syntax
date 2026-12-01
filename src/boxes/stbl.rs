//! Sample Table Box (stbl) parsing and serialization.
//!
//! The Sample Table Box contains all the time and data indexing of the media samples.
//!
//! ```text
//! aligned(8) class SampleTableBox extends Box('stbl') {
//! }
//! ```

use crate::boxes::co64::{self, ChunkLargeOffsetBox as _, ChunkLargeOffsetBoxOwned};
use crate::boxes::cslg::{self, CompositionToDecodeBox as _, CompositionToDecodeBoxOwned};
use crate::boxes::ctts::{self, CompositionTimeToSampleBox as _, CompositionTimeToSampleBoxOwned};
use crate::boxes::padb::{self, PaddingBitsBox as _, PaddingBitsBoxOwned};
use crate::boxes::saio::{self, SampleAuxiliaryInformationOffsetsBox as _, SampleAuxiliaryInformationOffsetsBoxOwned};
use crate::boxes::saiz::{self, SampleAuxiliaryInformationSizesBox as _, SampleAuxiliaryInformationSizesBoxOwned};
use crate::boxes::sbgp::{self, SampleToGroupBox as _, SampleToGroupBoxOwned};
use crate::boxes::sdtp::{self, SampleDependencyTypeBox as _, SampleDependencyTypeBoxOwned};
use crate::boxes::sgpd::{self, SampleGroupDescriptionBox as _, SampleGroupDescriptionBoxOwned};
use crate::boxes::stco::{self, ChunkOffsetBox as _, ChunkOffsetBoxOwned};
use crate::boxes::stsc::{self, SampleToChunkBox as _, SampleToChunkBoxOwned};
use crate::boxes::stsd::{self, SampleDescriptionBox as _, SampleDescriptionBoxOwned};
use crate::boxes::stdp::{self, DegradationPriorityBox as _, DegradationPriorityBoxOwned};
use crate::boxes::stsh::{self, ShadowSyncSampleBox as _, ShadowSyncSampleBoxOwned};
use crate::boxes::stss::{self, SyncSampleBox as _, SyncSampleBoxOwned};
use crate::boxes::stsz::{self, SampleSizeBox as _, SampleSizeBoxOwned};
use crate::boxes::stts::{self, TimeToSampleBox as _, TimeToSampleBoxOwned};
use crate::boxes::stz2::{self, CompactSampleSizeBox as _, CompactSampleSizeBoxOwned};
use crate::boxes::subs::{self, SubSampleInformationBox as _, SubSampleInformationBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for SampleTableBox.
pub const BOX_TYPE: BoxCode = BoxCode::STBL;

/// A typed child of a SampleTableBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SampleTableChild {
    /// A SampleDescriptionBox child.
    Stsd(SampleDescriptionBoxOwned),
    /// A TimeToSampleBox child.
    Stts(TimeToSampleBoxOwned),
    /// A CompositionTimeToSampleBox child.
    Ctts(CompositionTimeToSampleBoxOwned),
    /// A CompositionToDecodeBox child.
    Cslg(CompositionToDecodeBoxOwned),
    /// A SampleToChunkBox child.
    Stsc(SampleToChunkBoxOwned),
    /// A SampleSizeBox child.
    Stsz(SampleSizeBoxOwned),
    /// A CompactSampleSizeBox child.
    Stz2(CompactSampleSizeBoxOwned),
    /// A ChunkOffsetBox child.
    Stco(ChunkOffsetBoxOwned),
    /// A ChunkLargeOffsetBox child.
    Co64(ChunkLargeOffsetBoxOwned),
    /// A SyncSampleBox child.
    Stss(SyncSampleBoxOwned),
    /// A ShadowSyncSampleBox child.
    Stsh(ShadowSyncSampleBoxOwned),
    /// A PaddingBitsBox child.
    Padb(PaddingBitsBoxOwned),
    /// A DegradationPriorityBox child.
    Stdp(DegradationPriorityBoxOwned),
    /// A SampleDependencyTypeBox child.
    Sdtp(SampleDependencyTypeBoxOwned),
    /// A SampleToGroupBox child.
    Sbgp(SampleToGroupBoxOwned),
    /// A SampleGroupDescriptionBox child.
    Sgpd(SampleGroupDescriptionBoxOwned),
    /// A SubSampleInformationBox child.
    Subs(SubSampleInformationBoxOwned),
    /// A SampleAuxiliaryInformationSizesBox child.
    Saiz(SampleAuxiliaryInformationSizesBoxOwned),
    /// A SampleAuxiliaryInformationOffsetsBox child.
    Saio(SampleAuxiliaryInformationOffsetsBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for SampleTableChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Stsd(_) => stsd::BOX_TYPE,
            Self::Stts(_) => stts::BOX_TYPE,
            Self::Ctts(_) => ctts::BOX_TYPE,
            Self::Cslg(_) => cslg::BOX_TYPE,
            Self::Stsc(_) => stsc::BOX_TYPE,
            Self::Stsz(_) => stsz::BOX_TYPE,
            Self::Stz2(_) => stz2::BOX_TYPE,
            Self::Stco(_) => stco::BOX_TYPE,
            Self::Co64(_) => co64::BOX_TYPE,
            Self::Stss(_) => stss::BOX_TYPE,
            Self::Stsh(_) => stsh::BOX_TYPE,
            Self::Padb(_) => padb::BOX_TYPE,
            Self::Stdp(_) => stdp::BOX_TYPE,
            Self::Sdtp(_) => sdtp::BOX_TYPE,
            Self::Sbgp(_) => sbgp::BOX_TYPE,
            Self::Sgpd(_) => sgpd::BOX_TYPE,
            Self::Subs(_) => subs::BOX_TYPE,
            Self::Saiz(_) => saiz::BOX_TYPE,
            Self::Saio(_) => saio::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Stsd(b) => b.box_size(),
            Self::Stts(b) => b.box_size(),
            Self::Ctts(b) => b.box_size(),
            Self::Cslg(b) => b.box_size(),
            Self::Stsc(b) => b.box_size(),
            Self::Stsz(b) => b.box_size(),
            Self::Stz2(b) => b.box_size(),
            Self::Stco(b) => b.box_size(),
            Self::Co64(b) => b.box_size(),
            Self::Stss(b) => b.box_size(),
            Self::Stsh(b) => b.box_size(),
            Self::Padb(b) => b.box_size(),
            Self::Stdp(b) => b.box_size(),
            Self::Sdtp(b) => b.box_size(),
            Self::Sbgp(b) => b.box_size(),
            Self::Sgpd(b) => b.box_size(),
            Self::Subs(b) => b.box_size(),
            Self::Saiz(b) => b.box_size(),
            Self::Saio(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl SampleTableChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Stsd(b) => b.write_to(writer),
            Self::Stts(b) => b.write_to(writer),
            Self::Ctts(b) => b.write_to(writer),
            Self::Cslg(b) => b.write_to(writer),
            Self::Stsc(b) => b.write_to(writer),
            Self::Stsz(b) => b.write_to(writer),
            Self::Stz2(b) => b.write_to(writer),
            Self::Stco(b) => b.write_to(writer),
            Self::Co64(b) => b.write_to(writer),
            Self::Stss(b) => b.write_to(writer),
            Self::Stsh(b) => b.write_to(writer),
            Self::Padb(b) => b.write_to(writer),
            Self::Stdp(b) => b.write_to(writer),
            Self::Sdtp(b) => b.write_to(writer),
            Self::Sbgp(b) => b.write_to(writer),
            Self::Sgpd(b) => b.write_to(writer),
            Self::Subs(b) => b.write_to(writer),
            Self::Saiz(b) => b.write_to(writer),
            Self::Saio(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for SampleTableChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            stsd::BOX_TYPE => typed(iter, info, Self::Stsd),
            stts::BOX_TYPE => typed(iter, info, Self::Stts),
            ctts::BOX_TYPE => typed(iter, info, Self::Ctts),
            cslg::BOX_TYPE => typed(iter, info, Self::Cslg),
            stsc::BOX_TYPE => typed(iter, info, Self::Stsc),
            stsz::BOX_TYPE => typed(iter, info, Self::Stsz),
            stz2::BOX_TYPE => typed(iter, info, Self::Stz2),
            stco::BOX_TYPE => typed(iter, info, Self::Stco),
            co64::BOX_TYPE => typed(iter, info, Self::Co64),
            stss::BOX_TYPE => typed(iter, info, Self::Stss),
            stsh::BOX_TYPE => typed(iter, info, Self::Stsh),
            padb::BOX_TYPE => typed(iter, info, Self::Padb),
            stdp::BOX_TYPE => typed(iter, info, Self::Stdp),
            sdtp::BOX_TYPE => typed(iter, info, Self::Sdtp),
            sbgp::BOX_TYPE => typed(iter, info, Self::Sbgp),
            sgpd::BOX_TYPE => typed(iter, info, Self::Sgpd),
            subs::BOX_TYPE => typed(iter, info, Self::Subs),
            saiz::BOX_TYPE => typed(iter, info, Self::Saiz),
            saio::BOX_TYPE => typed(iter, info, Self::Saio),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing SampleTableBox data.
pub trait SampleTableBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw SampleTableBox bytes.
#[derive(Clone, Copy)]
pub struct SampleTableBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> SampleTableBoxView<'a> {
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

impl<'a> SampleTableBox for SampleTableBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for SampleTableBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SampleTableBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of SampleTableBox data.
#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(Default)]
pub struct SampleTableBoxOwned {
    /// Typed child boxes.
    pub children: Vec<SampleTableChild>,
}

impl SampleTableBoxOwned {
    /// Creates a new empty SampleTableBoxOwned.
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

    /// Returns the SampleDescriptionBox child, if present.
    pub fn stsd(&self) -> Option<&SampleDescriptionBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stsd(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the TimeToSampleBox child, if present.
    pub fn stts(&self) -> Option<&TimeToSampleBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stts(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the CompositionTimeToSampleBox child, if present.
    pub fn ctts(&self) -> Option<&CompositionTimeToSampleBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Ctts(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the CompositionToDecodeBox child, if present.
    pub fn cslg(&self) -> Option<&CompositionToDecodeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Cslg(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SampleToChunkBox child, if present.
    pub fn stsc(&self) -> Option<&SampleToChunkBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stsc(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SampleSizeBox child, if present.
    pub fn stsz(&self) -> Option<&SampleSizeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stsz(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the CompactSampleSizeBox child, if present.
    pub fn stz2(&self) -> Option<&CompactSampleSizeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stz2(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ChunkOffsetBox child, if present.
    pub fn stco(&self) -> Option<&ChunkOffsetBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stco(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ChunkLargeOffsetBox child, if present.
    pub fn co64(&self) -> Option<&ChunkLargeOffsetBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Co64(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SyncSampleBox child, if present.
    pub fn stss(&self) -> Option<&SyncSampleBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stss(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ShadowSyncSampleBox child, if present.
    pub fn stsh(&self) -> Option<&ShadowSyncSampleBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stsh(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the PaddingBitsBox child, if present.
    pub fn padb(&self) -> Option<&PaddingBitsBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Padb(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the DegradationPriorityBox child, if present.
    pub fn stdp(&self) -> Option<&DegradationPriorityBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Stdp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SampleDependencyTypeBox child, if present.
    pub fn sdtp(&self) -> Option<&SampleDependencyTypeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Sdtp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleToGroupBox children.
    pub fn sbgp(&self) -> impl Iterator<Item = &SampleToGroupBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            SampleTableChild::Sbgp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleGroupDescriptionBox children.
    pub fn sgpd(&self) -> impl Iterator<Item = &SampleGroupDescriptionBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            SampleTableChild::Sgpd(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SubSampleInformationBox child, if present.
    pub fn subs(&self) -> Option<&SubSampleInformationBoxOwned> {
        self.children.iter().find_map(|c| match c {
            SampleTableChild::Subs(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleAuxiliaryInformationSizesBox children.
    pub fn saiz(&self) -> impl Iterator<Item = &SampleAuxiliaryInformationSizesBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            SampleTableChild::Saiz(b) => Some(b),
            _ => None,
        })
    }

    /// Returns all SampleAuxiliaryInformationOffsetsBox children.
    pub fn saio(&self) -> impl Iterator<Item = &SampleAuxiliaryInformationOffsetsBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            SampleTableChild::Saio(b) => Some(b),
            _ => None,
        })
    }

    /// Adds a SampleDescriptionBox child.
    pub fn add_stsd(&mut self, b: SampleDescriptionBoxOwned) {
        self.children.push(SampleTableChild::Stsd(b));
    }

    /// Adds a TimeToSampleBox child.
    pub fn add_stts(&mut self, b: TimeToSampleBoxOwned) {
        self.children.push(SampleTableChild::Stts(b));
    }

    /// Adds a CompositionTimeToSampleBox child.
    pub fn add_ctts(&mut self, b: CompositionTimeToSampleBoxOwned) {
        self.children.push(SampleTableChild::Ctts(b));
    }

    /// Adds a CompositionToDecodeBox child.
    pub fn add_cslg(&mut self, b: CompositionToDecodeBoxOwned) {
        self.children.push(SampleTableChild::Cslg(b));
    }

    /// Adds a SampleToChunkBox child.
    pub fn add_stsc(&mut self, b: SampleToChunkBoxOwned) {
        self.children.push(SampleTableChild::Stsc(b));
    }

    /// Adds a SampleSizeBox child.
    pub fn add_stsz(&mut self, b: SampleSizeBoxOwned) {
        self.children.push(SampleTableChild::Stsz(b));
    }

    /// Adds a CompactSampleSizeBox child.
    pub fn add_stz2(&mut self, b: CompactSampleSizeBoxOwned) {
        self.children.push(SampleTableChild::Stz2(b));
    }

    /// Adds a ChunkOffsetBox child.
    pub fn add_stco(&mut self, b: ChunkOffsetBoxOwned) {
        self.children.push(SampleTableChild::Stco(b));
    }

    /// Adds a ChunkLargeOffsetBox child.
    pub fn add_co64(&mut self, b: ChunkLargeOffsetBoxOwned) {
        self.children.push(SampleTableChild::Co64(b));
    }

    /// Adds a SyncSampleBox child.
    pub fn add_stss(&mut self, b: SyncSampleBoxOwned) {
        self.children.push(SampleTableChild::Stss(b));
    }

    /// Adds a ShadowSyncSampleBox child.
    pub fn add_stsh(&mut self, b: ShadowSyncSampleBoxOwned) {
        self.children.push(SampleTableChild::Stsh(b));
    }

    /// Adds a PaddingBitsBox child.
    pub fn add_padb(&mut self, b: PaddingBitsBoxOwned) {
        self.children.push(SampleTableChild::Padb(b));
    }

    /// Adds a DegradationPriorityBox child.
    pub fn add_stdp(&mut self, b: DegradationPriorityBoxOwned) {
        self.children.push(SampleTableChild::Stdp(b));
    }

    /// Adds a SampleDependencyTypeBox child.
    pub fn add_sdtp(&mut self, b: SampleDependencyTypeBoxOwned) {
        self.children.push(SampleTableChild::Sdtp(b));
    }

    /// Adds a SampleToGroupBox child.
    pub fn add_sbgp(&mut self, b: SampleToGroupBoxOwned) {
        self.children.push(SampleTableChild::Sbgp(b));
    }

    /// Adds a SampleGroupDescriptionBox child.
    pub fn add_sgpd(&mut self, b: SampleGroupDescriptionBoxOwned) {
        self.children.push(SampleTableChild::Sgpd(b));
    }

    /// Adds a SubSampleInformationBox child.
    pub fn add_subs(&mut self, b: SubSampleInformationBoxOwned) {
        self.children.push(SampleTableChild::Subs(b));
    }

    /// Adds a SampleAuxiliaryInformationSizesBox child.
    pub fn add_saiz(&mut self, b: SampleAuxiliaryInformationSizesBoxOwned) {
        self.children.push(SampleTableChild::Saiz(b));
    }

    /// Adds a SampleAuxiliaryInformationOffsetsBox child.
    pub fn add_saio(&mut self, b: SampleAuxiliaryInformationOffsetsBoxOwned) {
        self.children.push(SampleTableChild::Saio(b));
    }
}

impl SampleTableBox for SampleTableBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(SampleTableBoxView, SampleTableBoxOwned);

crate::boxes::container_box!(SampleTableBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_stbl() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"stbl");

        let view = SampleTableBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }

    #[test]
    fn roundtrip() {
        let mut data = Vec::new();
        data.extend_from_slice(&24u32.to_be_bytes());
        data.extend_from_slice(b"stbl");
        data.extend_from_slice(&[0u8; 16]);

        let view = SampleTableBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<SampleTableBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
