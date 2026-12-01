//! Item Property Container Box (ipco) parsing and serialization.
//!
//! The Item Property Container Box contains a list of item properties.
//!
//! ```text
//! aligned(8) class ItemPropertyContainerBox
//!    extends Box('ipco') {
//!    Box properties[]; // boxes derived from
//!       // ItemProperty or ItemFullProperty, or FreeSpaceBox(es)
//!       // to fill the box
//! }
//! ```

use crate::boxes::av1c::{self, AV1CodecConfigurationBox as _, AV1CodecConfigurationBoxOwned};
use crate::boxes::auxc::{self, AuxiliaryTypePropertyBox as _, AuxiliaryTypePropertyBoxOwned};
use crate::boxes::avcc::{self, AVCConfigurationBox as _, AVCConfigurationBoxOwned};
use crate::boxes::btrt::{self, BitrateBox as _, BitrateBoxOwned};
use crate::boxes::ccst::{self, CodingConstraintsBox as _, CodingConstraintsBoxOwned};
use crate::boxes::clap::{self, CleanApertureBox as _, CleanApertureBoxOwned};
use crate::boxes::clli::{self, ContentLightLevelBox as _, ContentLightLevelBoxOwned};
use crate::boxes::colr::{self, ColorInformationBox as _, ColorInformationBoxOwned};
use crate::boxes::hvcc::{self, HEVCConfigurationBox as _, HEVCConfigurationBoxOwned};
use crate::boxes::imir::{self, ImageMirrorBox as _, ImageMirrorBoxOwned};
use crate::boxes::irot::{self, ImageRotationBox as _, ImageRotationBoxOwned};
use crate::boxes::ispe::{self, ImageSpatialExtentsBox as _, ImageSpatialExtentsBoxOwned};
use crate::boxes::mdcv::{self, MasteringDisplayColourVolumeBox as _, MasteringDisplayColourVolumeBoxOwned};
use crate::boxes::pasp::{self, PixelAspectRatioBox as _, PixelAspectRatioBoxOwned};
use crate::boxes::pixi::{self, PixelInformationBox as _, PixelInformationBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for ItemPropertyContainerBox.
pub const BOX_TYPE: BoxCode = BoxCode::IPCO;

/// A typed child of an ItemPropertyContainerBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemPropertyContainerChild {
    /// An ImageSpatialExtentsBox child.
    Ispe(ImageSpatialExtentsBoxOwned),
    /// A ColorInformationBox child.
    Colr(ColorInformationBoxOwned),
    /// A PixelInformationBox child.
    Pixi(PixelInformationBoxOwned),
    /// An AuxiliaryTypePropertyBox child.
    Auxc(AuxiliaryTypePropertyBoxOwned),
    /// A CleanApertureBox child.
    Clap(CleanApertureBoxOwned),
    /// An ImageRotationBox child.
    Irot(ImageRotationBoxOwned),
    /// An ImageMirrorBox child.
    Imir(ImageMirrorBoxOwned),
    /// An AV1CodecConfigurationBox child.
    Av1c(AV1CodecConfigurationBoxOwned),
    /// A HEVCConfigurationBox child.
    Hvcc(HEVCConfigurationBoxOwned),
    /// An AVCConfigurationBox child.
    Avcc(AVCConfigurationBoxOwned),
    /// A BitrateBox child.
    Btrt(BitrateBoxOwned),
    /// A PixelAspectRatioBox child.
    Pasp(PixelAspectRatioBoxOwned),
    /// A ContentLightLevelBox child.
    Clli(ContentLightLevelBoxOwned),
    /// A MasteringDisplayColourVolumeBox child.
    Mdcv(MasteringDisplayColourVolumeBoxOwned),
    /// A CodingConstraintsBox child.
    Ccst(CodingConstraintsBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for ItemPropertyContainerChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Ispe(_) => ispe::BOX_TYPE,
            Self::Colr(_) => colr::BOX_TYPE,
            Self::Pixi(_) => pixi::BOX_TYPE,
            Self::Auxc(_) => auxc::BOX_TYPE,
            Self::Clap(_) => clap::BOX_TYPE,
            Self::Irot(_) => irot::BOX_TYPE,
            Self::Imir(_) => imir::BOX_TYPE,
            Self::Av1c(_) => av1c::BOX_TYPE,
            Self::Hvcc(_) => hvcc::BOX_TYPE,
            Self::Avcc(_) => avcc::BOX_TYPE,
            Self::Btrt(_) => btrt::BOX_TYPE,
            Self::Pasp(_) => pasp::BOX_TYPE,
            Self::Clli(_) => clli::BOX_TYPE,
            Self::Mdcv(_) => mdcv::BOX_TYPE,
            Self::Ccst(_) => ccst::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Ispe(b) => b.box_size(),
            Self::Colr(b) => b.box_size(),
            Self::Pixi(b) => b.box_size(),
            Self::Auxc(b) => b.box_size(),
            Self::Clap(b) => b.box_size(),
            Self::Irot(b) => b.box_size(),
            Self::Imir(b) => b.box_size(),
            Self::Av1c(b) => b.box_size(),
            Self::Hvcc(b) => b.box_size(),
            Self::Avcc(b) => b.box_size(),
            Self::Btrt(b) => b.box_size(),
            Self::Pasp(b) => b.box_size(),
            Self::Clli(b) => b.box_size(),
            Self::Mdcv(b) => b.box_size(),
            Self::Ccst(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl ItemPropertyContainerChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Ispe(b) => b.write_to(writer),
            Self::Colr(b) => b.write_to(writer),
            Self::Pixi(b) => b.write_to(writer),
            Self::Auxc(b) => b.write_to(writer),
            Self::Clap(b) => b.write_to(writer),
            Self::Irot(b) => b.write_to(writer),
            Self::Imir(b) => b.write_to(writer),
            Self::Av1c(b) => b.write_to(writer),
            Self::Hvcc(b) => b.write_to(writer),
            Self::Avcc(b) => b.write_to(writer),
            Self::Btrt(b) => b.write_to(writer),
            Self::Pasp(b) => b.write_to(writer),
            Self::Clli(b) => b.write_to(writer),
            Self::Mdcv(b) => b.write_to(writer),
            Self::Ccst(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for ItemPropertyContainerChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            ispe::BOX_TYPE => typed(iter, info, Self::Ispe),
            colr::BOX_TYPE => typed(iter, info, Self::Colr),
            pixi::BOX_TYPE => typed(iter, info, Self::Pixi),
            auxc::BOX_TYPE => typed(iter, info, Self::Auxc),
            clap::BOX_TYPE => typed(iter, info, Self::Clap),
            irot::BOX_TYPE => typed(iter, info, Self::Irot),
            imir::BOX_TYPE => typed(iter, info, Self::Imir),
            av1c::BOX_TYPE => typed(iter, info, Self::Av1c),
            hvcc::BOX_TYPE => typed(iter, info, Self::Hvcc),
            avcc::BOX_TYPE => typed(iter, info, Self::Avcc),
            btrt::BOX_TYPE => typed(iter, info, Self::Btrt),
            pasp::BOX_TYPE => typed(iter, info, Self::Pasp),
            clli::BOX_TYPE => typed(iter, info, Self::Clli),
            mdcv::BOX_TYPE => typed(iter, info, Self::Mdcv),
            ccst::BOX_TYPE => typed(iter, info, Self::Ccst),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing ItemPropertyContainerBox data.
pub trait ItemPropertyContainerBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw ItemPropertyContainerBox bytes.
#[derive(Clone, Copy)]
pub struct ItemPropertyContainerBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> ItemPropertyContainerBoxView<'a> {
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

impl<'a> ItemPropertyContainerBox for ItemPropertyContainerBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for ItemPropertyContainerBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemPropertyContainerBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of ItemPropertyContainerBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ItemPropertyContainerBoxOwned {
    /// Typed child boxes.
    pub children: Vec<ItemPropertyContainerChild>,
}

impl ItemPropertyContainerBoxOwned {
    /// Creates a new empty ItemPropertyContainerBoxOwned.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of properties.
    pub fn property_count(&self) -> usize {
        self.children.len()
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

    /// Returns an iterator over ImageSpatialExtentsBox children.
    pub fn ispe_boxes(&self) -> impl Iterator<Item = &ImageSpatialExtentsBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Ispe(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over ColorInformationBox children.
    pub fn colr_boxes(&self) -> impl Iterator<Item = &ColorInformationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Colr(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over PixelInformationBox children.
    pub fn pixi_boxes(&self) -> impl Iterator<Item = &PixelInformationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Pixi(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over AuxiliaryTypePropertyBox children.
    pub fn auxc_boxes(&self) -> impl Iterator<Item = &AuxiliaryTypePropertyBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Auxc(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over CleanApertureBox children.
    pub fn clap_boxes(&self) -> impl Iterator<Item = &CleanApertureBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Clap(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over ImageRotationBox children.
    pub fn irot_boxes(&self) -> impl Iterator<Item = &ImageRotationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Irot(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over ImageMirrorBox children.
    pub fn imir_boxes(&self) -> impl Iterator<Item = &ImageMirrorBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Imir(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over AV1CodecConfigurationBox children.
    pub fn av1c_boxes(&self) -> impl Iterator<Item = &AV1CodecConfigurationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Av1c(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over HEVCConfigurationBox children.
    pub fn hvcc_boxes(&self) -> impl Iterator<Item = &HEVCConfigurationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Hvcc(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over AVCConfigurationBox children.
    pub fn avcc_boxes(&self) -> impl Iterator<Item = &AVCConfigurationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Avcc(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over BitrateBox children.
    pub fn btrt_boxes(&self) -> impl Iterator<Item = &BitrateBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Btrt(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over PixelAspectRatioBox children.
    pub fn pasp_boxes(&self) -> impl Iterator<Item = &PixelAspectRatioBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Pasp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over ContentLightLevelBox children.
    pub fn clli_boxes(&self) -> impl Iterator<Item = &ContentLightLevelBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Clli(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over MasteringDisplayColourVolumeBox children.
    pub fn mdcv_boxes(&self) -> impl Iterator<Item = &MasteringDisplayColourVolumeBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Mdcv(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over CodingConstraintsBox children.
    pub fn ccst_boxes(&self) -> impl Iterator<Item = &CodingConstraintsBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertyContainerChild::Ccst(b) => Some(b),
            _ => None,
        })
    }

    /// Adds an ImageSpatialExtentsBox child.
    pub fn add_ispe(&mut self, b: ImageSpatialExtentsBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Ispe(b));
    }

    /// Adds a ColorInformationBox child.
    pub fn add_colr(&mut self, b: ColorInformationBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Colr(b));
    }

    /// Adds a PixelInformationBox child.
    pub fn add_pixi(&mut self, b: PixelInformationBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Pixi(b));
    }

    /// Adds an AuxiliaryTypePropertyBox child.
    pub fn add_auxc(&mut self, b: AuxiliaryTypePropertyBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Auxc(b));
    }

    /// Adds a CleanApertureBox child.
    pub fn add_clap(&mut self, b: CleanApertureBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Clap(b));
    }

    /// Adds an ImageRotationBox child.
    pub fn add_irot(&mut self, b: ImageRotationBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Irot(b));
    }

    /// Adds an ImageMirrorBox child.
    pub fn add_imir(&mut self, b: ImageMirrorBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Imir(b));
    }

    /// Adds an AV1CodecConfigurationBox child.
    pub fn add_av1c(&mut self, b: AV1CodecConfigurationBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Av1c(b));
    }

    /// Adds a HEVCConfigurationBox child.
    pub fn add_hvcc(&mut self, b: HEVCConfigurationBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Hvcc(b));
    }

    /// Adds an AVCConfigurationBox child.
    pub fn add_avcc(&mut self, b: AVCConfigurationBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Avcc(b));
    }

    /// Adds a BitrateBox child.
    pub fn add_btrt(&mut self, b: BitrateBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Btrt(b));
    }

    /// Adds a PixelAspectRatioBox child.
    pub fn add_pasp(&mut self, b: PixelAspectRatioBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Pasp(b));
    }

    /// Adds a ContentLightLevelBox child.
    pub fn add_clli(&mut self, b: ContentLightLevelBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Clli(b));
    }

    /// Adds a MasteringDisplayColourVolumeBox child.
    pub fn add_mdcv(&mut self, b: MasteringDisplayColourVolumeBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Mdcv(b));
    }

    /// Adds a CodingConstraintsBox child.
    pub fn add_ccst(&mut self, b: CodingConstraintsBoxOwned) {
        self.children.push(ItemPropertyContainerChild::Ccst(b));
    }
}

impl ItemPropertyContainerBox for ItemPropertyContainerBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(ItemPropertyContainerBoxView, ItemPropertyContainerBoxOwned);

crate::boxes::container_box!(ItemPropertyContainerBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_ipco() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"ipco");

        let view = ItemPropertyContainerBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }

    #[test]
    fn roundtrip() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"ipco");

        let view = ItemPropertyContainerBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<ItemPropertyContainerBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
