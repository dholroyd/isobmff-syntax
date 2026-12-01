//! Generic box handling: unparsed boxes, and what owned containers need from
//! their children.

use crate::error::ParseError;
use crate::header::BoxHeader;
use mp4ra_rust::BoxCode;
use std::io::{self, Write};

/// A typed box view that can be parsed from raw box bytes.
///
/// This trait connects a view type to its four-character code and provides
/// a uniform constructor. It is implemented for all concrete `*BoxView` types
/// in the [`boxes`](crate::boxes) module.
///
/// # Example
///
/// ```
/// use isobmff_syntax::container::{RawBox, TypedBoxView};
/// use isobmff_syntax::boxes::mvhd::{MovieHeaderBox, MovieHeaderBoxView};
///
/// # fn example(data: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
/// let raw = RawBox::new(data)?;
/// let mvhd = raw.parse_as::<MovieHeaderBoxView>()?;
/// println!("timescale: {}", mvhd.timescale());
/// # Ok(())
/// # }
/// ```
pub trait TypedBoxView<'a>: Sized {
    /// The four-character code identifying this box type.
    const BOX_TYPE: BoxCode;

    /// Parse from raw box bytes (header + payload).
    fn from_raw_box(data: &'a [u8]) -> Result<Self, ParseError>;
}

/// A raw box wrapper providing access to unparsed box data.
///
/// This type wraps a byte slice containing a complete box and provides
/// access to the header information and payload data.
#[derive(Clone, Copy, Debug)]
pub struct RawBox<'a> {
    data: &'a [u8],
    header: BoxHeader,
}

impl<'a> RawBox<'a> {
    /// Creates a new RawBox from a byte slice.
    ///
    /// # Errors
    ///
    /// Returns an error if the buffer is too short or the size doesn't match.
    pub fn new(data: &'a [u8]) -> Result<Self, ParseError> {
        let header = BoxHeader::parse(data, data.len())?;

        if header.size != data.len() as u64 {
            return Err(ParseError::SizeMismatch {
                declared: header.size,
                actual: data.len(),
            });
        }

        Ok(Self { data, header })
    }

    /// Returns the box header.
    #[inline]
    pub fn header(&self) -> BoxHeader {
        self.header
    }

    /// Returns the box type.
    #[inline]
    pub fn box_type(&self) -> BoxCode {
        self.header.box_type
    }

    /// Returns the total box size.
    #[inline]
    pub fn size(&self) -> u64 {
        self.header.size
    }

    /// Returns the complete box data (including header).
    #[inline]
    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    /// Returns the payload data (excluding header).
    #[inline]
    pub fn payload(&self) -> &'a [u8] {
        &self.data[self.header.header_size as usize..]
    }

    /// Returns the header size.
    #[inline]
    pub fn header_size(&self) -> usize {
        self.header.header_size as usize
    }

    /// Parse this raw box as a specific typed box view.
    ///
    /// Returns `Err(ParseError::InvalidBoxType)` if this box's four-cc
    /// doesn't match `T::BOX_TYPE`.
    pub fn parse_as<T: TypedBoxView<'a>>(&self) -> Result<T, ParseError> {
        if self.box_type() != T::BOX_TYPE {
            return Err(ParseError::InvalidBoxType {
                expected: T::BOX_TYPE,
                found: self.box_type(),
            });
        }
        T::from_raw_box(self.data())
    }
}

/// The type and size of a child box in an owned container.
pub trait ChildBox {
    /// Returns the box type code of this child.
    fn box_type(&self) -> BoxCode;

    /// Returns the total size of this child box in bytes.
    fn box_size(&self) -> u64;
}

impl<T: ChildBox> ChildBox for &T {
    fn box_type(&self) -> BoxCode {
        (**self).box_type()
    }

    fn box_size(&self) -> u64 {
        (**self).box_size()
    }
}

/// An owned box whose internal structure is opaque (not parsed).
///
/// Used for children of unknown or unrecognized box types within a container.
/// Stores the complete box bytes (header + payload).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpaqueBoxOwned {
    data: Vec<u8>,
    header: BoxHeader,
}

impl OpaqueBoxOwned {
    /// Creates a new `OpaqueBoxOwned` from complete box bytes.
    ///
    /// Returns an error if the data is too short to contain a valid box header
    /// or if the declared size does not match the data length.
    pub fn new(data: Vec<u8>) -> Result<Self, ParseError> {
        let header = BoxHeader::parse(&data, data.len())?;
        if header.size != data.len() as u64 {
            return Err(ParseError::SizeMismatch {
                declared: header.size,
                actual: data.len(),
            });
        }
        Ok(Self { data, header })
    }

    /// Creates an `OpaqueBoxOwned` from a `RawBox` reference.
    pub fn from_raw_box(raw: &RawBox<'_>) -> Self {
        Self {
            data: raw.data().to_vec(),
            header: raw.header(),
        }
    }

    /// Returns the complete box bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Writes the complete box bytes to the given writer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.data)
    }
}

impl ChildBox for OpaqueBoxOwned {
    fn box_type(&self) -> BoxCode {
        self.header.box_type
    }

    fn box_size(&self) -> u64 {
        self.data.len() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = 8 + payload.len();
        let mut data = Vec::with_capacity(size);
        data.extend_from_slice(&(size as u32).to_be_bytes());
        data.extend_from_slice(box_type);
        data.extend_from_slice(payload);
        data
    }

    #[test]
    fn raw_box_parse() {
        let data = make_box(b"test", &[1, 2, 3, 4]);
        let raw = RawBox::new(&data).unwrap();
        assert_eq!(raw.box_type(), BoxCode::new(*b"test"));
        assert_eq!(raw.size(), 12);
        assert_eq!(raw.payload(), &[1, 2, 3, 4]);
    }

    #[test]
    fn raw_box_size_mismatch() {
        let mut data = make_box(b"test", &[1, 2, 3, 4]);
        data.push(0); // Extra byte
        let result = RawBox::new(&data);
        assert!(matches!(result, Err(ParseError::SizeMismatch { .. })));
    }
}
