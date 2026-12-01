//! Where a container box's children start, and the context that decides it.

use crate::boxes::sample_entry;
use crate::error::ParseError;
use mp4ra_rust::{BoxCode, BrandCode, HandlerCode};

/// The number of payload bytes that is always enough for
/// [`children_offset`] to decide where a box's children start.
pub(crate) const LAYOUT_PREFIX_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileBrand {
    /// No `ftyp` box seen.
    #[default]
    Unknown,
    /// `ftyp` was seen, and does not mention `qt  `
    Iso,
    /// `ftyp` was seen, with `qt  ` as major or compatible brand
    QuickTime,
}

impl FileBrand {
    pub(crate) fn from_ftyp_payload(payload: &[u8]) -> Self {
        let qt = BrandCode::new(*b"qt  ").0.0;
        let major = payload.get(0..4);
        let compatible = payload.get(8..).unwrap_or(&[]).as_chunks::<4>().0;
        if major == Some(&qt[..]) || compatible.contains(&qt) {
            Self::QuickTime
        } else {
            Self::Iso
        }
    }
}

/// Context from elsewhere in the file that can affect how a box is laid out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BoxContext {
    pub parent: Option<BoxCode>,
    pub handler: Option<HandlerCode>,
    pub stsd_version: Option<u8>,
    pub iref_version: Option<u8>,
    pub brand: FileBrand,
}

impl BoxContext {
    pub fn quicktime(&self) -> bool {
        self.brand != FileBrand::Iso
    }

    pub fn large_item_ids(&self) -> Option<bool> {
        self.iref_version.map(|v| v != 0)
    }

    pub(crate) fn enter(&self, box_type: BoxCode, payload_prefix: &[u8]) -> Self {
        let mut child = Self {
            parent: Some(box_type),
            ..self.clone()
        };
        if box_type == BoxCode::MDIA {
            child.handler = None;
        }
        if box_type == BoxCode::STSD {
            child.stsd_version = payload_prefix.first().copied();
        }
        if box_type == BoxCode::IREF {
            child.iref_version = payload_prefix.first().copied();
        }
        child
    }

    pub(crate) fn observe(&mut self, box_type: BoxCode, depth: usize, payload_prefix: &[u8]) {
        if box_type == BoxCode::FTYP && depth == 0 {
            self.brand = FileBrand::from_ftyp_payload(payload_prefix);
        } else if box_type == BoxCode::HDLR && self.parent == Some(BoxCode::MDIA) {
            // version/flags (4) + pre_defined (4), then handler_type.
            if let Some(code) = payload_prefix.get(8..12) {
                self.handler = Some(HandlerCode::new([code[0], code[1], code[2], code[3]]));
            }
        }
    }

    pub(crate) fn observe_len(&self, box_type: BoxCode, depth: usize) -> usize {
        if box_type == BoxCode::FTYP && depth == 0 {
            // Enough for the major brand, minor version and a long list of
            // compatible brands. TODO: Brands past this limit are not considered.
            1024
        } else if box_type == BoxCode::HDLR && self.parent == Some(BoxCode::MDIA) {
            12
        } else {
            0
        }
    }

    pub(crate) fn enter_len(box_type: BoxCode) -> usize {
        if box_type == BoxCode::STSD || box_type == BoxCode::IREF {
            1
        } else {
            0
        }
    }
}

pub(crate) fn children_offset(
    box_type: BoxCode,
    payload: &[u8],
    ctx: &BoxContext,
) -> Result<Option<usize>, ParseError> {
    match ctx.parent {
        Some(BoxCode::STSD) => {
            return sample_entry::children_offset(box_type, payload, ctx).map(Some);
        }
        // The children of these boxes take their type from the box, so a
        // registered box with the same four-character code says nothing about
        // them. None of them contain child boxes.
        Some(BoxCode::TREF | BoxCode::TRGR | BoxCode::GRPL | BoxCode::IREF) => return Ok(None),
        _ => {}
    }
    crate::boxes::registered_children_offset(box_type, payload, ctx).unwrap_or(Ok(None))
}

pub(crate) fn fixed_offset(payload: &[u8], offset: usize) -> Result<usize, ParseError> {
    if payload.len() < offset {
        return Err(ParseError::BufferTooShort {
            expected: offset,
            found: payload.len(),
        });
    }
    Ok(offset)
}
