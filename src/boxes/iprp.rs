//! Item Properties Box (iprp) parsing and serialization.
//!
//! The Item Properties Box contains item property containers and associations.
//!
//! ```text
//! aligned(8) class ItemPropertiesBox extends Box('iprp') {
//!    ItemPropertyContainerBox property_container;
//!    ItemPropertyAssociationBox association[];
//! }
//! ```

use crate::boxes::ipco::{self, ItemPropertyContainerBox as _, ItemPropertyContainerBoxOwned};
use crate::boxes::ipma::{self, ItemPropertyAssociationBox as _, ItemPropertyAssociationBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for ItemPropertiesBox.
pub const BOX_TYPE: BoxCode = BoxCode::IPRP;

/// A typed child of an ItemPropertiesBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemPropertiesChild {
    /// An ItemPropertyContainerBox child.
    Ipco(ItemPropertyContainerBoxOwned),
    /// An ItemPropertyAssociationBox child.
    Ipma(ItemPropertyAssociationBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for ItemPropertiesChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Ipco(_) => ipco::BOX_TYPE,
            Self::Ipma(_) => ipma::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Ipco(b) => b.box_size(),
            Self::Ipma(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl ItemPropertiesChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Ipco(b) => b.write_to(writer),
            Self::Ipma(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for ItemPropertiesChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            ipco::BOX_TYPE => typed(iter, info, Self::Ipco),
            ipma::BOX_TYPE => typed(iter, info, Self::Ipma),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing ItemPropertiesBox data.
pub trait ItemPropertiesBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw ItemPropertiesBox bytes.
#[derive(Clone, Copy)]
pub struct ItemPropertiesBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> ItemPropertiesBoxView<'a> {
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

impl<'a> ItemPropertiesBox for ItemPropertiesBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for ItemPropertiesBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemPropertiesBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of ItemPropertiesBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ItemPropertiesBoxOwned {
    /// Typed child boxes.
    pub children: Vec<ItemPropertiesChild>,
}

impl ItemPropertiesBoxOwned {
    /// Creates a new empty ItemPropertiesBoxOwned.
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

    /// Returns the ItemPropertyContainerBox child, if present.
    pub fn ipco(&self) -> Option<&ItemPropertyContainerBoxOwned> {
        self.children.iter().find_map(|c| match c {
            ItemPropertiesChild::Ipco(b) => Some(b),
            _ => None,
        })
    }

    /// Returns an iterator over ItemPropertyAssociationBox children.
    pub fn ipma_boxes(&self) -> impl Iterator<Item = &ItemPropertyAssociationBoxOwned> {
        self.children.iter().filter_map(|c| match c {
            ItemPropertiesChild::Ipma(b) => Some(b),
            _ => None,
        })
    }

    /// Adds an ItemPropertyContainerBox child.
    pub fn add_ipco(&mut self, b: ItemPropertyContainerBoxOwned) {
        self.children.push(ItemPropertiesChild::Ipco(b));
    }

    /// Adds an ItemPropertyAssociationBox child.
    pub fn add_ipma(&mut self, b: ItemPropertyAssociationBoxOwned) {
        self.children.push(ItemPropertiesChild::Ipma(b));
    }
}

impl ItemPropertiesBox for ItemPropertiesBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(ItemPropertiesBoxView, ItemPropertiesBoxOwned);

crate::boxes::container_box!(ItemPropertiesBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_iprp() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"iprp");

        let view = ItemPropertiesBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }

    #[test]
    fn roundtrip() {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"iprp");

        let view = ItemPropertiesBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<ItemPropertiesBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
