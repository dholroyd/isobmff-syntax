//! Hint Information Box (hinf) parsing and serialization.
//!
//! The Hint Information Box is a container for hint track statistics.
//!
//! ```text
//! aligned(8) class hintstatisticsbox extends Box('hinf') {
//! }
//! ```

use crate::boxes::dimm::{self, ImmediateDataSizeBox as _, ImmediateDataSizeBoxOwned};
use crate::boxes::dmed::{self, MediaDurationBox as _, MediaDurationBoxOwned};
use crate::boxes::drep::{self, RepeatedDataSizeBox as _, RepeatedDataSizeBoxOwned};
use crate::boxes::maxr::{self, MaxDataRateBox as _, MaxDataRateBoxOwned};
use crate::boxes::npck::{self, NumPacketsBox as _, NumPacketsBoxOwned};
use crate::boxes::nump::{self, NumRTPPacketsBox as _, NumRTPPacketsBoxOwned};
use crate::boxes::pmax::{self, LargestPacketSizeBox as _, LargestPacketSizeBoxOwned};
use crate::boxes::tmax::{self, LargestRelativeTimeBox as _, LargestRelativeTimeBoxOwned};
use crate::boxes::tmin::{self, SmallestRelativeTimeBox as _, SmallestRelativeTimeBoxOwned};
use crate::boxes::totl::{self, TotalMediaBytesBox as _, TotalMediaBytesBoxOwned};
use crate::boxes::tpyl::{self, TotalRTPBytesBox as _, TotalRTPBytesBoxOwned};
use crate::boxes::trpy::{self, TotalRTPBytesWithHeaderBox as _, TotalRTPBytesWithHeaderBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for HintInfoBox.
pub const BOX_TYPE: BoxCode = BoxCode::HINF;

/// A typed child of a HintInfoBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HintInfoChild {
    /// A TotalMediaBytesBox child.
    Totl(TotalMediaBytesBoxOwned),
    /// A NumRTPPacketsBox child.
    Nump(NumRTPPacketsBoxOwned),
    /// A NumPacketsBox child.
    Npck(NumPacketsBoxOwned),
    /// A TotalRTPBytesBox child.
    Tpyl(TotalRTPBytesBoxOwned),
    /// A TotalRTPBytesWithHeaderBox child.
    Trpy(TotalRTPBytesWithHeaderBoxOwned),
    /// A MaxDataRateBox child.
    Maxr(MaxDataRateBoxOwned),
    /// A MediaDurationBox child.
    Dmed(MediaDurationBoxOwned),
    /// An ImmediateDataSizeBox child.
    Dimm(ImmediateDataSizeBoxOwned),
    /// A RepeatedDataSizeBox child.
    Drep(RepeatedDataSizeBoxOwned),
    /// A SmallestRelativeTimeBox child.
    Tmin(SmallestRelativeTimeBoxOwned),
    /// A LargestRelativeTimeBox child.
    Tmax(LargestRelativeTimeBoxOwned),
    /// A LargestPacketSizeBox child.
    Pmax(LargestPacketSizeBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for HintInfoChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Totl(_) => totl::BOX_TYPE,
            Self::Nump(_) => nump::BOX_TYPE,
            Self::Npck(_) => npck::BOX_TYPE,
            Self::Tpyl(_) => tpyl::BOX_TYPE,
            Self::Trpy(_) => trpy::BOX_TYPE,
            Self::Maxr(_) => maxr::BOX_TYPE,
            Self::Dmed(_) => dmed::BOX_TYPE,
            Self::Dimm(_) => dimm::BOX_TYPE,
            Self::Drep(_) => drep::BOX_TYPE,
            Self::Tmin(_) => tmin::BOX_TYPE,
            Self::Tmax(_) => tmax::BOX_TYPE,
            Self::Pmax(_) => pmax::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Totl(b) => b.box_size(),
            Self::Nump(b) => b.box_size(),
            Self::Npck(b) => b.box_size(),
            Self::Tpyl(b) => b.box_size(),
            Self::Trpy(b) => b.box_size(),
            Self::Maxr(b) => b.box_size(),
            Self::Dmed(b) => b.box_size(),
            Self::Dimm(b) => b.box_size(),
            Self::Drep(b) => b.box_size(),
            Self::Tmin(b) => b.box_size(),
            Self::Tmax(b) => b.box_size(),
            Self::Pmax(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl HintInfoChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Totl(b) => b.write_to(writer),
            Self::Nump(b) => b.write_to(writer),
            Self::Npck(b) => b.write_to(writer),
            Self::Tpyl(b) => b.write_to(writer),
            Self::Trpy(b) => b.write_to(writer),
            Self::Maxr(b) => b.write_to(writer),
            Self::Dmed(b) => b.write_to(writer),
            Self::Dimm(b) => b.write_to(writer),
            Self::Drep(b) => b.write_to(writer),
            Self::Tmin(b) => b.write_to(writer),
            Self::Tmax(b) => b.write_to(writer),
            Self::Pmax(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for HintInfoChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            totl::BOX_TYPE => typed(iter, info, Self::Totl),
            nump::BOX_TYPE => typed(iter, info, Self::Nump),
            npck::BOX_TYPE => typed(iter, info, Self::Npck),
            tpyl::BOX_TYPE => typed(iter, info, Self::Tpyl),
            trpy::BOX_TYPE => typed(iter, info, Self::Trpy),
            maxr::BOX_TYPE => typed(iter, info, Self::Maxr),
            dmed::BOX_TYPE => typed(iter, info, Self::Dmed),
            dimm::BOX_TYPE => typed(iter, info, Self::Dimm),
            drep::BOX_TYPE => typed(iter, info, Self::Drep),
            tmin::BOX_TYPE => typed(iter, info, Self::Tmin),
            tmax::BOX_TYPE => typed(iter, info, Self::Tmax),
            pmax::BOX_TYPE => typed(iter, info, Self::Pmax),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing HintInfoBox data.
pub trait HintInfoBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw HintInfoBox bytes.
#[derive(Clone, Copy)]
pub struct HintInfoBoxView<'a> {
    data: &'a [u8],
    size: u64,
}

impl<'a> HintInfoBoxView<'a> {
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

impl<'a> HintInfoBox for HintInfoBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.size
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

impl std::fmt::Debug for HintInfoBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HintInfoBoxView")
            .finish()
    }
}

/// An owned representation of HintInfoBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HintInfoBoxOwned {
    /// Typed child boxes.
    pub children: Vec<HintInfoChild>,
}

impl HintInfoBoxOwned {
    /// Creates a new HintInfoBoxOwned.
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

    /// Returns the TotalMediaBytesBox child, if present.
    pub fn totl(&self) -> Option<&TotalMediaBytesBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Totl(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the NumRTPPacketsBox child, if present.
    pub fn nump(&self) -> Option<&NumRTPPacketsBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Nump(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the NumPacketsBox child, if present.
    pub fn npck(&self) -> Option<&NumPacketsBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Npck(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the TotalRTPBytesBox child, if present.
    pub fn tpyl(&self) -> Option<&TotalRTPBytesBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Tpyl(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the TotalRTPBytesWithHeaderBox child, if present.
    pub fn trpy(&self) -> Option<&TotalRTPBytesWithHeaderBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Trpy(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the MaxDataRateBox child, if present.
    pub fn maxr(&self) -> Option<&MaxDataRateBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Maxr(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the MediaDurationBox child, if present.
    pub fn dmed(&self) -> Option<&MediaDurationBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Dmed(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ImmediateDataSizeBox child, if present.
    pub fn dimm(&self) -> Option<&ImmediateDataSizeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Dimm(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the RepeatedDataSizeBox child, if present.
    pub fn drep(&self) -> Option<&RepeatedDataSizeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Drep(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the SmallestRelativeTimeBox child, if present.
    pub fn tmin(&self) -> Option<&SmallestRelativeTimeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Tmin(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the LargestRelativeTimeBox child, if present.
    pub fn tmax(&self) -> Option<&LargestRelativeTimeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Tmax(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the LargestPacketSizeBox child, if present.
    pub fn pmax(&self) -> Option<&LargestPacketSizeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            HintInfoChild::Pmax(b) => Some(b),
            _ => None,
        })
    }
}

impl HintInfoBox for HintInfoBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(HintInfoBoxView, HintInfoBoxOwned);

crate::boxes::container_box!(HintInfoBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    fn make_hinf() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"hinf");
        data
    }

    fn make_totl_bytes() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes()); // 8 + 4
        data.extend_from_slice(b"totl");
        data.extend_from_slice(&5000u32.to_be_bytes());
        data
    }

    fn make_maxr_bytes() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&16u32.to_be_bytes()); // 8 + 4 + 4
        data.extend_from_slice(b"maxr");
        data.extend_from_slice(&1000u32.to_be_bytes()); // granularity
        data.extend_from_slice(&128000u32.to_be_bytes()); // max_data_rate
        data
    }

    fn make_unknown_box() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes());
        data.extend_from_slice(b"xyzw");
        data.extend_from_slice(&[0xAB, 0xCD, 0xEF, 0x01]);
        data
    }

    fn make_hinf_with_children(children: &[&[u8]]) -> Vec<u8> {
        let children_len: usize = children.iter().map(|c| c.len()).sum();
        let size = 8 + children_len;
        let mut data = Vec::with_capacity(size);
        data.extend_from_slice(&(size as u32).to_be_bytes());
        data.extend_from_slice(b"hinf");
        for child in children {
            data.extend_from_slice(child);
        }
        data
    }

    #[test]
    fn parse_empty_hinf() {
        let data = make_hinf();
        HintInfoBoxView::new(&data).unwrap();
    }

    #[test]
    fn roundtrip() {
        let data = make_hinf();
        let view = HintInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<HintInfoBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_children() {
        let totl = make_totl_bytes();
        let maxr = make_maxr_bytes();
        let data = make_hinf_with_children(&[&totl, &maxr]);

        let view = HintInfoBoxView::new(&data).unwrap();

        let owned = crate::build::build_bytes::<HintInfoBoxOwned>(view.as_bytes());
        assert!(owned.totl().is_some());
        assert_eq!(owned.totl().unwrap().total_bytes, 5000);
        assert!(owned.maxr().is_some());
        assert_eq!(owned.maxr().unwrap().period, 1000);
        assert_eq!(owned.maxr().unwrap().bytes, 128000);

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn roundtrip_with_unknown_children() {
        let totl = make_totl_bytes();
        let unknown = make_unknown_box();
        let data = make_hinf_with_children(&[&totl, &unknown]);

        let view = HintInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<HintInfoBoxOwned>(view.as_bytes());

        // Known child parsed
        assert!(owned.totl().is_some());
        // Total children includes unknown
        assert_eq!(owned.children.len(), 2);
        assert!(matches!(owned.children[1], HintInfoChild::Other(_)));

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();
        assert_eq!(data, output);
    }

    #[test]
    fn lookup_finds_child_after_others() {
        let totl = make_totl_bytes();
        let unknown = make_unknown_box();
        let data = make_hinf_with_children(&[&unknown, &totl]);

        let owned = crate::build::build_bytes::<HintInfoBoxOwned>(&data);
        assert_eq!(owned.totl().unwrap().total_bytes, 5000);
        assert!(owned.nump().is_none());
    }

    #[test]
    fn child_box_type() {
        let totl = make_totl_bytes();
        let unknown = make_unknown_box();
        let data = make_hinf_with_children(&[&totl, &unknown]);

        let view = HintInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<HintInfoBoxOwned>(view.as_bytes());

        assert_eq!(ChildBox::box_type(&owned.children[0]), BoxCode::new(*b"totl"));
        assert_eq!(
            ChildBox::box_type(&owned.children[1]),
            BoxCode::new(*b"xyzw")
        );
    }
}
