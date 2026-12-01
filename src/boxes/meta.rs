//! Metadata Box (meta) parsing and serialization.
//!
//! The Metadata Box contains metadata for the presentation.
//! Note: meta is a FullBox container, unlike most container boxes.
//!
//! ```text
//! aligned(8) class MetaBox (handler_type)
//!    extends FullBox('meta', version = 0, 0) {
//!    HandlerBox(handler_type) theHandler;
//!    PrimaryItemBox primary_resource; // optional
//!    DataInformationBox file_locations; // optional
//!    ItemLocationBox item_locations; // optional
//!    ItemProtectionBox protections; // optional
//!    ItemInfoBox item_infos; // optional
//!    IPMPControlBox IPMP_control; // optional
//!    ItemReferenceBox item_refs; // optional
//!    ItemDataBox item_data; // optional
//!    Box other_boxes[]; // optional
//! }
//! ```

use crate::boxes::bxml::{self, BinaryXmlBox as _, BinaryXmlBoxOwned};
use crate::boxes::dinf::{self, DataInformationBox as _, DataInformationBoxOwned};
use crate::boxes::hdlr::{self, HandlerReferenceBox as _, HandlerReferenceBoxOwned};
use crate::boxes::idat::{self, ItemDataBox as _, ItemDataBoxOwned};
use crate::boxes::iinf::{self, ItemInfoBox as _, ItemInfoBoxOwned};
use crate::boxes::iloc::{self, ItemLocationBox as _, ItemLocationBoxOwned};
use crate::boxes::ipro::{self, ItemProtectionBox as _, ItemProtectionBoxOwned};
use crate::boxes::iprp::{self, ItemPropertiesBox as _, ItemPropertiesBoxOwned};
use crate::boxes::iref::{self, ItemReferenceBox as _, ItemReferenceBoxOwned};
use crate::boxes::pitm::{self, PrimaryItemBox as _, PrimaryItemBoxOwned};
use crate::boxes::xml::{self, XmlBox as _, XmlBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildBox, BuildChild, build_children, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{FullBoxHeader, SizeCheck, fullbox_header_size_for_payload, write_fullbox_header};
use byteorder::{BigEndian, ByteOrder};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for MetadataBox.
pub const BOX_TYPE: BoxCode = BoxCode::META;

/// A typed child of a MetadataBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetadataChild {
    /// A HandlerReferenceBox child.
    Hdlr(HandlerReferenceBoxOwned),
    /// A DataInformationBox child.
    Dinf(DataInformationBoxOwned),
    /// An ItemLocationBox child.
    Iloc(ItemLocationBoxOwned),
    /// An ItemProtectionBox child.
    Ipro(ItemProtectionBoxOwned),
    /// An ItemInfoBox child.
    Iinf(ItemInfoBoxOwned),
    /// An ItemReferenceBox child.
    Iref(ItemReferenceBoxOwned),
    /// An ItemPropertiesBox child.
    Iprp(ItemPropertiesBoxOwned),
    /// An ItemDataBox child.
    Idat(ItemDataBoxOwned),
    /// A PrimaryItemBox child.
    Pitm(PrimaryItemBoxOwned),
    /// A BinaryXmlBox child.
    Bxml(BinaryXmlBoxOwned),
    /// An XmlBox child.
    Xml(XmlBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for MetadataChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Hdlr(_) => hdlr::BOX_TYPE,
            Self::Dinf(_) => dinf::BOX_TYPE,
            Self::Iloc(_) => iloc::BOX_TYPE,
            Self::Ipro(_) => ipro::BOX_TYPE,
            Self::Iinf(_) => iinf::BOX_TYPE,
            Self::Iref(_) => iref::BOX_TYPE,
            Self::Iprp(_) => iprp::BOX_TYPE,
            Self::Idat(_) => idat::BOX_TYPE,
            Self::Pitm(_) => pitm::BOX_TYPE,
            Self::Bxml(_) => bxml::BOX_TYPE,
            Self::Xml(_) => xml::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Hdlr(b) => b.box_size(),
            Self::Dinf(b) => b.box_size(),
            Self::Iloc(b) => b.box_size(),
            Self::Ipro(b) => b.box_size(),
            Self::Iinf(b) => b.box_size(),
            Self::Iref(b) => b.box_size(),
            Self::Iprp(b) => b.box_size(),
            Self::Idat(b) => b.box_size(),
            Self::Pitm(b) => b.box_size(),
            Self::Bxml(b) => b.box_size(),
            Self::Xml(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl MetadataChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Hdlr(b) => b.write_to(writer),
            Self::Dinf(b) => b.write_to(writer),
            Self::Iloc(b) => b.write_to(writer),
            Self::Ipro(b) => b.write_to(writer),
            Self::Iinf(b) => b.write_to(writer),
            Self::Iref(b) => b.write_to(writer),
            Self::Iprp(b) => b.write_to(writer),
            Self::Idat(b) => b.write_to(writer),
            Self::Pitm(b) => b.write_to(writer),
            Self::Bxml(b) => b.write_to(writer),
            Self::Xml(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for MetadataChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            hdlr::BOX_TYPE => typed(iter, info, Self::Hdlr),
            dinf::BOX_TYPE => typed(iter, info, Self::Dinf),
            iloc::BOX_TYPE => typed(iter, info, Self::Iloc),
            ipro::BOX_TYPE => typed(iter, info, Self::Ipro),
            iinf::BOX_TYPE => typed(iter, info, Self::Iinf),
            iref::BOX_TYPE => typed(iter, info, Self::Iref),
            iprp::BOX_TYPE => typed(iter, info, Self::Iprp),
            idat::BOX_TYPE => typed(iter, info, Self::Idat),
            pitm::BOX_TYPE => typed(iter, info, Self::Pitm),
            bxml::BOX_TYPE => typed(iter, info, Self::Bxml),
            xml::BOX_TYPE => typed(iter, info, Self::Xml),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing MetadataBox data.
pub trait MetadataBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;

    /// Returns the version of the box.
    fn version(&self) -> u8;

    /// Returns the flags.
    fn flags(&self) -> u32;
}

/// A borrowing view over raw MetadataBox bytes.
#[derive(Clone, Copy)]
pub struct MetadataBoxView<'a> {
    data: &'a [u8],
    size: u64,
    fullbox_offset: usize,
}

impl<'a> MetadataBoxView<'a> {
    /// Creates a new view over the given bytes.
    pub fn new(data: &'a [u8]) -> Result<Self, ParseError> {
        let header = FullBoxHeader::parse(data, data.len())?;
        let fullbox_offset = header.validate(data, BOX_TYPE, None, 0, SizeCheck::Prefix)?;
        Ok(Self { data, size: header.size(), fullbox_offset })
    }

    /// Returns the underlying byte slice.
    #[inline]
    pub fn as_bytes(&self) -> &'a [u8] {
        self.data
    }
}

impl<'a> MetadataBox for MetadataBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.size
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }

    fn version(&self) -> u8 {
        self.data[self.fullbox_offset]
    }

    fn flags(&self) -> u32 {
        BigEndian::read_u24(&self.data[self.fullbox_offset + 1..self.fullbox_offset + 4])
    }
}

impl std::fmt::Debug for MetadataBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetadataBoxView")
            .field("box_size", &self.box_size())
            .field("version", &self.version())
            .finish()
    }
}

/// An owned representation of MetadataBox data.
#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(Default)]
pub struct MetadataBoxOwned {
    /// Flags.
    pub flags: u32,
    /// Typed child boxes.
    pub children: Vec<MetadataChild>,
}

impl MetadataBoxOwned {
    /// Creates a new empty MetadataBoxOwned.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the serialized size of the box.
    fn serialized_size(&self) -> u64 {
        let payload = self.children.iter().map(|c| c.box_size()).sum::<u64>();
        fullbox_header_size_for_payload(payload) + payload
    }

    /// Writes the box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        let size = self.serialized_size();
        write_fullbox_header(writer, size, BOX_TYPE, 0, self.flags)?;

        for child in &self.children {
            child.write_to(writer)?;
        }

        Ok(())
    }

    /// Returns the HandlerReferenceBox child, if present.
    pub fn hdlr(&self) -> Option<&HandlerReferenceBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Hdlr(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the DataInformationBox child, if present.
    pub fn dinf(&self) -> Option<&DataInformationBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Dinf(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ItemLocationBox child, if present.
    pub fn iloc(&self) -> Option<&ItemLocationBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Iloc(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ItemProtectionBox child, if present.
    pub fn ipro(&self) -> Option<&ItemProtectionBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Ipro(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ItemInfoBox child, if present.
    pub fn iinf(&self) -> Option<&ItemInfoBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Iinf(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ItemReferenceBox child, if present.
    pub fn iref(&self) -> Option<&ItemReferenceBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Iref(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ItemPropertiesBox child, if present.
    pub fn iprp(&self) -> Option<&ItemPropertiesBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Iprp(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the ItemDataBox child, if present.
    pub fn idat(&self) -> Option<&ItemDataBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Idat(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the PrimaryItemBox child, if present.
    pub fn pitm(&self) -> Option<&PrimaryItemBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Pitm(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the BinaryXmlBox child, if present.
    pub fn bxml(&self) -> Option<&BinaryXmlBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Bxml(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the XmlBox child, if present.
    pub fn xml(&self) -> Option<&XmlBoxOwned> {
        self.children.iter().find_map(|c| match c {
            MetadataChild::Xml(b) => Some(b),
            _ => None,
        })
    }

    /// Adds a HandlerReferenceBox child.
    pub fn add_hdlr(&mut self, b: HandlerReferenceBoxOwned) {
        self.children.push(MetadataChild::Hdlr(b));
    }

    /// Adds a DataInformationBox child.
    pub fn add_dinf(&mut self, b: DataInformationBoxOwned) {
        self.children.push(MetadataChild::Dinf(b));
    }

    /// Adds an ItemLocationBox child.
    pub fn add_iloc(&mut self, b: ItemLocationBoxOwned) {
        self.children.push(MetadataChild::Iloc(b));
    }

    /// Adds an ItemProtectionBox child.
    pub fn add_ipro(&mut self, b: ItemProtectionBoxOwned) {
        self.children.push(MetadataChild::Ipro(b));
    }

    /// Adds an ItemInfoBox child.
    pub fn add_iinf(&mut self, b: ItemInfoBoxOwned) {
        self.children.push(MetadataChild::Iinf(b));
    }

    /// Adds an ItemReferenceBox child.
    pub fn add_iref(&mut self, b: ItemReferenceBoxOwned) {
        self.children.push(MetadataChild::Iref(b));
    }

    /// Adds an ItemPropertiesBox child.
    pub fn add_iprp(&mut self, b: ItemPropertiesBoxOwned) {
        self.children.push(MetadataChild::Iprp(b));
    }

    /// Adds an ItemDataBox child.
    pub fn add_idat(&mut self, b: ItemDataBoxOwned) {
        self.children.push(MetadataChild::Idat(b));
    }

    /// Adds a PrimaryItemBox child.
    pub fn add_pitm(&mut self, b: PrimaryItemBoxOwned) {
        self.children.push(MetadataChild::Pitm(b));
    }

    /// Adds a BinaryXmlBox child.
    pub fn add_bxml(&mut self, b: BinaryXmlBoxOwned) {
        self.children.push(MetadataChild::Bxml(b));
    }

    /// Adds an XmlBox child.
    pub fn add_xml(&mut self, b: XmlBoxOwned) {
        self.children.push(MetadataChild::Xml(b));
    }
}

impl MetadataBox for MetadataBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }

    fn version(&self) -> u8 {
        0
    }

    fn flags(&self) -> u32 {
        self.flags
    }
}

impl BuildBox for MetadataBoxOwned {
    fn build(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        let view = MetadataBoxView::new(iter.load_box(info))?;
        let children = build_children(iter, info)?;
        Ok(Self {
            flags: view.flags(),
            children,
        })
    }
}

crate::boxes::container_box!(MetadataBoxView, 4);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_meta() {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes()); // 8 + 4
        data.extend_from_slice(b"meta");
        data.push(0); // version
        data.extend_from_slice(&[0, 0, 0]); // flags

        let view = MetadataBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 12);
        assert_eq!(view.version(), 0);
    }

    #[test]
    fn roundtrip() {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes());
        data.extend_from_slice(b"meta");
        data.push(0);
        data.extend_from_slice(&[0, 0, 0]);

        let view = MetadataBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<MetadataBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
