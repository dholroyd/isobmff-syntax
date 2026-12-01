//! Loudness Base Box (ludt) parsing and serialization.
//!
//! The Loudness Base Box is a container for loudness information.
//!
//! ```text
//! aligned(8) class LoudnessBox extends Box('ludt') {
//!    // not more than one TrackLoudnessInfo box with version>=1 is allowed
//!    loudness TrackLoudnessInfo[];
//!    // not more than one AlbumLoudnessInfo box with version>=1 is allowed
//!    albumLoudness AlbumLoudnessInfo[];
//! }
//! ```

use crate::boxes::alou::{
    self, AlbumLoudnessInfoBox as _, AlbumLoudnessInfoBoxOwned,
};
use crate::boxes::tlou::{
    self, TrackLoudnessInfoBox as _, TrackLoudnessInfoBoxOwned,
};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for LoudnessBaseBox.
pub const BOX_TYPE: BoxCode = BoxCode::LUDT;

/// A typed child of a LoudnessBaseBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoudnessBaseChild {
    /// A TrackLoudnessInfoBox child.
    Tlou(TrackLoudnessInfoBoxOwned),
    /// An AlbumLoudnessInfoBox child.
    Alou(AlbumLoudnessInfoBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for LoudnessBaseChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Tlou(_) => tlou::BOX_TYPE,
            Self::Alou(_) => alou::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Tlou(t) => t.box_size(),
            Self::Alou(a) => a.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl LoudnessBaseChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Tlou(t) => t.write_to(writer),
            Self::Alou(a) => a.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for LoudnessBaseChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            tlou::BOX_TYPE => typed(iter, info, Self::Tlou),
            alou::BOX_TYPE => typed(iter, info, Self::Alou),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing LoudnessBaseBox data.
pub trait LoudnessBaseBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw LoudnessBaseBox bytes.
#[derive(Clone, Copy)]
pub struct LoudnessBaseBoxView<'a> {
    data: &'a [u8],
    size: u64,
}

impl<'a> LoudnessBaseBoxView<'a> {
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

impl<'a> LoudnessBaseBox for LoudnessBaseBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.size
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

impl std::fmt::Debug for LoudnessBaseBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoudnessBaseBoxView")
            .finish()
    }
}

/// An owned representation of LoudnessBaseBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LoudnessBaseBoxOwned {
    /// Typed child boxes.
    pub children: Vec<LoudnessBaseChild>,
}

impl LoudnessBaseBoxOwned {
    /// Creates a new LoudnessBaseBoxOwned.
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

    /// Returns the first TrackLoudnessInfoBox child, if any.
    pub fn tlou(&self) -> Option<&TrackLoudnessInfoBoxOwned> {
        self.children.iter().find_map(|c| match c {
            LoudnessBaseChild::Tlou(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the first AlbumLoudnessInfoBox child, if any.
    pub fn alou(&self) -> Option<&AlbumLoudnessInfoBoxOwned> {
        self.children.iter().find_map(|c| match c {
            LoudnessBaseChild::Alou(b) => Some(b),
            _ => None,
        })
    }
}

impl LoudnessBaseBox for LoudnessBaseBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(LoudnessBaseBoxView, LoudnessBaseBoxOwned);

crate::boxes::container_box!(LoudnessBaseBoxView);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxes::loudness::{LoudnessData, loudness_payload_size, write_loudness_payload};
    use crate::boxes::tlou::TrackLoudnessInfoBox;

    fn make_ludt() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"ludt");
        data
    }

    fn make_loudness_box(box_type: &[u8; 4]) -> Vec<u8> {
        let loudness = LoudnessData::default();
        let payload_size = loudness_payload_size(0, &loudness);
        let total = 12 + payload_size as usize; // 8 (header) + 4 (version/flags) + payload
        let mut data = Vec::with_capacity(total);
        data.extend_from_slice(&(total as u32).to_be_bytes());
        data.extend_from_slice(box_type);
        data.push(0); // version
        data.extend_from_slice(&[0, 0, 0]); // flags
        let mut payload = Vec::new();
        write_loudness_payload(0, &loudness, &mut payload).unwrap();
        data.extend_from_slice(&payload);
        data
    }

    fn make_tlou_bytes() -> Vec<u8> {
        make_loudness_box(b"tlou")
    }

    fn make_alou_bytes() -> Vec<u8> {
        make_loudness_box(b"alou")
    }

    fn make_unknown_box() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes());
        data.extend_from_slice(b"xyzw");
        data.extend_from_slice(&[0xAB, 0xCD, 0xEF, 0x01]);
        data
    }

    fn make_ludt_with_children(children: &[&[u8]]) -> Vec<u8> {
        let children_len: usize = children.iter().map(|c| c.len()).sum();
        let size = 8 + children_len;
        let mut data = Vec::with_capacity(size);
        data.extend_from_slice(&(size as u32).to_be_bytes());
        data.extend_from_slice(b"ludt");
        for child in children {
            data.extend_from_slice(child);
        }
        data
    }

    #[test]
    fn parse_empty_ludt() {
        let data = make_ludt();
        LoudnessBaseBoxView::new(&data).unwrap();
    }

    #[test]
    fn roundtrip() {
        let data = make_ludt();
        let view = LoudnessBaseBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<LoudnessBaseBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_tlou_children() {
        let tlou = make_tlou_bytes();
        let data = make_ludt_with_children(&[&tlou]);

        let view = LoudnessBaseBoxView::new(&data).unwrap();

        let owned = crate::build::build_bytes::<LoudnessBaseBoxOwned>(view.as_bytes());
        assert!(owned.tlou().is_some());
        assert_eq!(owned.tlou().unwrap().version(), 0);

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_alou_children() {
        let alou = make_alou_bytes();
        let data = make_ludt_with_children(&[&alou]);

        let view = LoudnessBaseBoxView::new(&data).unwrap();

        let owned = crate::build::build_bytes::<LoudnessBaseBoxOwned>(view.as_bytes());
        assert!(owned.alou().is_some());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_unknown_children() {
        let tlou = make_tlou_bytes();
        let unknown = make_unknown_box();
        let data = make_ludt_with_children(&[&tlou, &unknown]);

        let view = LoudnessBaseBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<LoudnessBaseBoxOwned>(view.as_bytes());

        // Known child parsed
        assert!(owned.tlou().is_some());
        // Total children includes unknown
        assert_eq!(owned.children.len(), 2);
        assert!(matches!(owned.children[1], LoudnessBaseChild::Other(_)));

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn lookup_finds_child_after_others() {
        let tlou = make_tlou_bytes();
        let alou = make_alou_bytes();
        let unknown = make_unknown_box();
        let data = make_ludt_with_children(&[&unknown, &tlou, &alou]);

        let owned = crate::build::build_bytes::<LoudnessBaseBoxOwned>(&data);
        assert_eq!(owned.tlou().unwrap().version(), 0);
        assert!(owned.alou().is_some());
    }

    #[test]
    fn child_box_type() {
        let tlou = make_tlou_bytes();
        let alou = make_alou_bytes();
        let unknown = make_unknown_box();
        let data = make_ludt_with_children(&[&tlou, &alou, &unknown]);

        let view = LoudnessBaseBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<LoudnessBaseBoxOwned>(view.as_bytes());

        assert_eq!(ChildBox::box_type(&owned.children[0]), BoxCode::TLOU);
        assert_eq!(ChildBox::box_type(&owned.children[1]), BoxCode::ALOU);
        assert_eq!(
            ChildBox::box_type(&owned.children[2]),
            BoxCode::new(*b"xyzw")
        );
    }
}
