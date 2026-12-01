//! Hint Track Information Box (hnti) parsing and serialization.
//!
//! The Hint Track Information Box contains information about the hint track.
//!
//! ```text
//! aligned(8) class moviehintinformation extends Box('hnti') {
//! }
//! ```

use crate::boxes::sdp::{self, SDPBox as _, SDPBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for HintTrackInfoBox.
pub const BOX_TYPE: BoxCode = BoxCode::HNTI;

/// A typed child of a HintTrackInfoBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HintTrackInfoChild {
    /// An SDPBox child.
    Sdp(SDPBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for HintTrackInfoChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Sdp(_) => sdp::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Sdp(s) => s.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl HintTrackInfoChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Sdp(s) => s.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for HintTrackInfoChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            sdp::BOX_TYPE => typed(iter, info, Self::Sdp),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing HintTrackInfoBox data.
pub trait HintTrackInfoBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw HintTrackInfoBox bytes.
#[derive(Clone, Copy)]
pub struct HintTrackInfoBoxView<'a> {
    data: &'a [u8],
    size: u64,
}

impl<'a> HintTrackInfoBoxView<'a> {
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

impl<'a> HintTrackInfoBox for HintTrackInfoBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.size
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

impl std::fmt::Debug for HintTrackInfoBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HintTrackInfoBoxView")
            .finish()
    }
}

/// An owned representation of HintTrackInfoBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HintTrackInfoBoxOwned {
    /// Typed child boxes.
    pub children: Vec<HintTrackInfoChild>,
}

impl HintTrackInfoBoxOwned {
    /// Creates a new HintTrackInfoBoxOwned.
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

    /// Returns the first SDPBox child, if any.
    pub fn sdp(&self) -> Option<&SDPBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintTrackInfoChild::Sdp(b) => Some(b),
            _ => None,
        })
    }
}

impl HintTrackInfoBox for HintTrackInfoBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(HintTrackInfoBoxView, HintTrackInfoBoxOwned);

crate::boxes::container_box!(HintTrackInfoBoxView);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxes::sdp::SDPBox;

    fn make_hnti() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"hnti");
        data
    }

    fn make_sdp_bytes() -> Vec<u8> {
        let sdp_text = b"v=0";
        let mut data = Vec::new();
        data.extend_from_slice(&(8 + sdp_text.len() as u32).to_be_bytes());
        data.extend_from_slice(b"sdp ");
        data.extend_from_slice(sdp_text);
        data
    }

    fn make_unknown_box() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes());
        data.extend_from_slice(b"xyzw");
        data.extend_from_slice(&[0xAB, 0xCD, 0xEF, 0x01]);
        data
    }

    fn make_hnti_with_children(children: &[&[u8]]) -> Vec<u8> {
        let children_len: usize = children.iter().map(|c| c.len()).sum();
        let size = 8 + children_len;
        let mut data = Vec::with_capacity(size);
        data.extend_from_slice(&(size as u32).to_be_bytes());
        data.extend_from_slice(b"hnti");
        for child in children {
            data.extend_from_slice(child);
        }
        data
    }

    #[test]
    fn parse_empty_hnti() {
        let data = make_hnti();
        HintTrackInfoBoxView::new(&data).unwrap();
    }

    #[test]
    fn roundtrip() {
        let data = make_hnti();
        let view = HintTrackInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<HintTrackInfoBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_sdp_children() {
        let sdp = make_sdp_bytes();
        let data = make_hnti_with_children(&[&sdp]);

        let view = HintTrackInfoBoxView::new(&data).unwrap();

        let owned = crate::build::build_bytes::<HintTrackInfoBoxOwned>(view.as_bytes());
        assert!(owned.sdp().is_some());
        assert_eq!(owned.sdp().unwrap().sdp_text_str(), Some("v=0"));

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_unknown_children() {
        let sdp = make_sdp_bytes();
        let unknown = make_unknown_box();
        let data = make_hnti_with_children(&[&sdp, &unknown]);

        let view = HintTrackInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<HintTrackInfoBoxOwned>(view.as_bytes());

        // Known child parsed
        assert!(owned.sdp().is_some());
        // Total children includes unknown
        assert_eq!(owned.children.len(), 2);
        assert!(matches!(owned.children[1], HintTrackInfoChild::Other(_)));

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn lookup_finds_child_after_others() {
        let sdp = make_sdp_bytes();
        let unknown = make_unknown_box();
        let data = make_hnti_with_children(&[&unknown, &sdp]);

        let owned = crate::build::build_bytes::<HintTrackInfoBoxOwned>(&data);
        assert_eq!(owned.sdp().unwrap().sdp_text_str(), Some("v=0"));
    }

    #[test]
    fn child_box_type() {
        let sdp = make_sdp_bytes();
        let unknown = make_unknown_box();
        let data = make_hnti_with_children(&[&sdp, &unknown]);

        let view = HintTrackInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<HintTrackInfoBoxOwned>(view.as_bytes());

        assert_eq!(ChildBox::box_type(&owned.children[0]), BoxCode::SDP);
        assert_eq!(
            ChildBox::box_type(&owned.children[1]),
            BoxCode::new(*b"xyzw")
        );
    }
}
