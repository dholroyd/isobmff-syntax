//! Restricted Scheme Info Box (rinf) parsing and serialization.
//!
//! The Restricted Scheme Info Box is a container for restricted scheme information.
//! It contains frma (Original Format), schm (Scheme Type), and scheme-specific boxes.
//!
//! ```text
//! aligned(8) class RestrictedSchemeInfoBox(fmt) extends Box('rinf') {
//!    OriginalFormatBox(fmt) original_format;
//!    SchemeTypeBox scheme_type_box;
//!    SchemeInformationBox info; // optional
//! }
//! ```

use crate::boxes::frma::{self, OriginalFormatBox as _, OriginalFormatBoxOwned};
use crate::boxes::schm::{self, SchemeTypeBox as _, SchemeTypeBoxOwned};
use crate::boxes::schi::{self, SchemeInformationBox as _, SchemeInformationBoxOwned};
use crate::container::{ChildBox, OpaqueBoxOwned};
use crate::build::{BuildChild, opaque, typed};
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};
use crate::header::{BoxHeader, SizeCheck, header_size_for_payload, write_box_header};
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// The box type identifier for RestrictedSchemeInfoBox.
pub const BOX_TYPE: BoxCode = BoxCode::RINF;

/// A typed child of a RestrictedSchemeInfoBox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestrictedSchemeInfoChild {
    /// An OriginalFormatBox child.
    Frma(OriginalFormatBoxOwned),
    /// A SchemeTypeBox child.
    Schm(SchemeTypeBoxOwned),
    /// A SchemeInformationBox child.
    Schi(SchemeInformationBoxOwned),
    /// An unknown or unrecognized child box.
    Other(OpaqueBoxOwned),
}

impl ChildBox for RestrictedSchemeInfoChild {
    fn box_type(&self) -> BoxCode {
        match self {
            Self::Frma(_) => frma::BOX_TYPE,
            Self::Schm(_) => schm::BOX_TYPE,
            Self::Schi(_) => schi::BOX_TYPE,
            Self::Other(o) => o.box_type(),
        }
    }

    fn box_size(&self) -> u64 {
        match self {
            Self::Frma(b) => b.box_size(),
            Self::Schm(b) => b.box_size(),
            Self::Schi(b) => b.box_size(),
            Self::Other(o) => o.box_size(),
        }
    }
}

impl RestrictedSchemeInfoChild {
    /// Writes this child box to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        match self {
            Self::Frma(b) => b.write_to(writer),
            Self::Schm(b) => b.write_to(writer),
            Self::Schi(b) => b.write_to(writer),
            Self::Other(o) => o.write_to(writer),
        }
    }
}

impl BuildChild for RestrictedSchemeInfoChild {
    fn build_child(
        iter: &mut SliceBoxIterator<'_>,
        info: &BoxInfo,
    ) -> Result<Self, ParseError> {
        match info.box_type {
            frma::BOX_TYPE => typed(iter, info, Self::Frma),
            schm::BOX_TYPE => typed(iter, info, Self::Schm),
            schi::BOX_TYPE => typed(iter, info, Self::Schi),
            _ => Ok(Self::Other(opaque(iter, info))),
        }
    }
}

/// Common interface for accessing RestrictedSchemeInfoBox data.
pub trait RestrictedSchemeInfoBox {
    /// Returns the total size of the box in bytes.
    fn box_size(&self) -> u64;

    /// Returns the box type.
    fn box_type(&self) -> BoxCode;
}

/// A borrowing view over raw RestrictedSchemeInfoBox bytes.
#[derive(Clone, Copy)]
pub struct RestrictedSchemeInfoBoxView<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> RestrictedSchemeInfoBoxView<'a> {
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

impl<'a> RestrictedSchemeInfoBox for RestrictedSchemeInfoBoxView<'a> {
    fn box_size(&self) -> u64 {
        self.header.size
    }

    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }
}

impl std::fmt::Debug for RestrictedSchemeInfoBoxView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestrictedSchemeInfoBoxView")
            .field("box_size", &self.box_size())
            .finish()
    }
}

/// An owned representation of RestrictedSchemeInfoBox data.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RestrictedSchemeInfoBoxOwned {
    /// Typed child boxes.
    pub children: Vec<RestrictedSchemeInfoChild>,
}

impl RestrictedSchemeInfoBoxOwned {
    /// Creates a new empty RestrictedSchemeInfoBoxOwned.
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

    /// Returns the first OriginalFormatBox child, if present.
    pub fn frma(&self) -> Option<&OriginalFormatBoxOwned> {
        self.children.iter().find_map(|c| match c {
            RestrictedSchemeInfoChild::Frma(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the first SchemeTypeBox child, if present.
    pub fn schm(&self) -> Option<&SchemeTypeBoxOwned> {
        self.children.iter().find_map(|c| match c {
            RestrictedSchemeInfoChild::Schm(b) => Some(b),
            _ => None,
        })
    }

    /// Returns the first SchemeInformationBox child, if present.
    pub fn schi(&self) -> Option<&SchemeInformationBoxOwned> {
        self.children.iter().find_map(|c| match c {
            RestrictedSchemeInfoChild::Schi(b) => Some(b),
            _ => None,
        })
    }

    /// Adds an OriginalFormatBox child.
    pub fn add_frma(&mut self, b: OriginalFormatBoxOwned) {
        self.children.push(RestrictedSchemeInfoChild::Frma(b));
    }

    /// Adds a SchemeTypeBox child.
    pub fn add_schm(&mut self, b: SchemeTypeBoxOwned) {
        self.children.push(RestrictedSchemeInfoChild::Schm(b));
    }

    /// Adds a SchemeInformationBox child.
    pub fn add_schi(&mut self, b: SchemeInformationBoxOwned) {
        self.children.push(RestrictedSchemeInfoChild::Schi(b));
    }
}

impl RestrictedSchemeInfoBox for RestrictedSchemeInfoBoxOwned {
    fn box_size(&self) -> u64 {
        self.serialized_size()
    }

    fn box_type(&self) -> BoxCode {
        BOX_TYPE
    }
}

crate::boxes::container_build!(RestrictedSchemeInfoBoxView, RestrictedSchemeInfoBoxOwned);

crate::boxes::container_box!(RestrictedSchemeInfoBoxView);

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rinf() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&8u32.to_be_bytes());
        data.extend_from_slice(b"rinf");
        data
    }

    #[test]
    fn parse_rinf() {
        let data = make_rinf();
        let view = RestrictedSchemeInfoBoxView::new(&data).unwrap();
        assert_eq!(view.box_size(), 8);
    }

    #[test]
    fn roundtrip() {
        let data = make_rinf();
        let view = RestrictedSchemeInfoBoxView::new(&data).unwrap();
        let owned = crate::build::build_bytes::<RestrictedSchemeInfoBoxOwned>(view.as_bytes());

        let mut output = Vec::new();
        owned.write_to(&mut output).unwrap();

        assert_eq!(data, output);
    }
}
