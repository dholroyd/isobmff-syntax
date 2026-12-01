//! Shared state for box iterators in mod streaming


use crate::error::ParseError;
use crate::layout::{BoxContext, LAYOUT_PREFIX_LEN};
use crate::streaming::{BoxInfo, BoxSize};
use byteorder::{BigEndian, ByteOrder};
use mp4ra_rust::BoxCode;
use std::num::NonZeroU64;

const MAX_NESTING_DEPTH: usize = 128;

pub(crate) const FOREIGN_INFO: &str = "BoxInfo does not describe a box in the current scope";

pub(crate) trait ByteSource {
    type Error: From<ParseError>;

    fn with_bytes<T>(
        &mut self,
        offset: u64,
        len: usize,
        f: impl FnOnce(&[u8]) -> T,
    ) -> Result<T, Self::Error>;
}

pub(crate) struct Walker {
    position: u64,
    scope_end: u64,
    file_size: u64,
    scopes: Vec<(u64, Option<BoxCode>)>,
    ctx: BoxContext,
}

impl Walker {
    pub(crate) fn new(start: u64, file_size: u64) -> Self {
        Self {
            position: start,
            scope_end: file_size,
            file_size,
            scopes: Vec::new(),
            ctx: BoxContext::default(),
        }
    }

    pub(crate) fn position(&self) -> u64 {
        self.position
    }

    pub(crate) fn file_size(&self) -> u64 {
        self.file_size
    }

    pub(crate) fn depth(&self) -> usize {
        self.scopes.len()
    }

    pub(crate) fn context(&self) -> &BoxContext {
        &self.ctx
    }

    pub(crate) fn next_info<S: ByteSource>(
        &mut self,
        src: &mut S,
    ) -> Result<Option<BoxInfo>, S::Error> {
        let offset = self.position;
        let remaining = self.scope_end.saturating_sub(offset);
        if remaining == 0 {
            return Ok(None);
        }
        if remaining < 8 {
            self.position = self.scope_end;
            if remaining == 4 && self.at_udta_terminator(src, offset)? {
                return Ok(None);
            }
            return Err(ParseError::TrailingBytes { remaining, offset }.into());
        }

        let (size, box_type) = src.with_bytes(offset, 8, |d| {
            (BigEndian::read_u32(&d[0..4]), BoxCode::new([d[4], d[5], d[6], d[7]]))
        })?;

        let (size, header_size): (BoxSize, u8) = match size {
            1 => {
                if remaining < 16 {
                    return Err(ParseError::BufferTooShort {
                        expected: 16,
                        found: remaining as usize,
                    }
                    .into());
                }
                let extended = src.with_bytes(offset + 8, 8, BigEndian::read_u64)?;
                match NonZeroU64::new(extended).filter(|n| n.get() >= 16) {
                    Some(n) => (BoxSize::Known(n), 16),
                    None => {
                        return Err(ParseError::InvalidBoxSize { box_type, size: extended }.into());
                    }
                }
            }
            0 => (BoxSize::ToEnd, 8),
            size => match NonZeroU64::new(size as u64).filter(|n| n.get() >= 8) {
                Some(n) => (BoxSize::Known(n), 8),
                None => {
                    return Err(ParseError::InvalidBoxSize { box_type, size: size as u64 }.into());
                }
            },
        };

        match size {
            BoxSize::Known(n) if n.get() > remaining => {
                // The rest of the scope can't be trusted, so stop there.
                self.position = self.scope_end;
                return Err(ParseError::BoxExceedsScope {
                    box_type,
                    box_size: n.get(),
                    remaining,
                    box_offset: offset,
                }
                .into());
            }
            // Inside a container whose scope doesn't reach end of file, this
            // is invalid - the box would extend beyond its parent.
            BoxSize::ToEnd if self.scope_end != self.file_size => {
                self.position = self.scope_end;
                return Err(ParseError::BoxExceedsScope {
                    box_type,
                    box_size: self.file_size - offset,
                    remaining,
                    box_offset: offset,
                }
                .into());
            }
            _ => {}
        }

        let info = BoxInfo { box_type, size, header_size, offset };
        let depth = self.depth();
        let observe_len = self.ctx.observe_len(box_type, depth);
        if observe_len > 0 {
            let (start, len) = self.payload_prefix(&info, observe_len);
            let ctx = &mut self.ctx;
            src.with_bytes(start, len, |prefix| ctx.observe(box_type, depth, prefix))?;
        }
        Ok(Some(info))
    }

    /// QuickTime allows the children of a `udta` to be followed by a 32-bit
    /// zero, for historical reasons. ISO files have no such allowance.
    fn at_udta_terminator<S: ByteSource>(&self, src: &mut S, offset: u64) -> Result<bool, S::Error> {
        if self.ctx.parent != Some(BoxCode::UDTA) || !self.ctx.quicktime() {
            return Ok(false);
        }
        src.with_bytes(offset, 4, |d| d == [0; 4])
    }

    pub(crate) fn effective_size(&self, info: &BoxInfo) -> u64 {
        match info.size {
            BoxSize::Known(n) => n.get(),
            BoxSize::ToEnd => self.scope_end.checked_sub(info.offset).expect(FOREIGN_INFO),
        }
    }

    pub(crate) fn box_end(&self, info: &BoxInfo) -> u64 {
        info.offset.checked_add(self.effective_size(info)).expect(FOREIGN_INFO)
    }

    pub(crate) fn payload(&self, info: &BoxInfo) -> (u64, u64) {
        let len = self.effective_size(info).checked_sub(info.header_size as u64);
        (info.payload_offset(), len.expect(FOREIGN_INFO))
    }

    fn payload_prefix(&self, info: &BoxInfo, max_len: usize) -> (u64, usize) {
        let (start, len) = self.payload(info);
        (start, len.min(max_len as u64) as usize)
    }

    pub(crate) fn skip(&mut self, info: &BoxInfo) {
        self.position = self.box_end(info);
    }

    pub(crate) fn children_offset<S: ByteSource>(
        &self,
        src: &mut S,
        info: &BoxInfo,
    ) -> Result<Option<u64>, S::Error> {
        let (start, len) = self.payload_prefix(info, LAYOUT_PREFIX_LEN);
        let offset = src.with_bytes(start, len, |prefix| {
            crate::layout::children_offset(info.box_type, prefix, &self.ctx)
        })??;
        Ok(offset.map(|o| o as u64))
    }

    pub(crate) fn enter<S: ByteSource>(
        &mut self,
        src: &mut S,
        info: &BoxInfo,
    ) -> Result<bool, S::Error> {
        match self.children_offset(src, info)? {
            Some(offset) => {
                self.enter_container(src, info, offset)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub(crate) fn enter_container<S: ByteSource>(
        &mut self,
        src: &mut S,
        info: &BoxInfo,
        payload_skip: u64,
    ) -> Result<(), S::Error> {
        // prevent unbounded scope stack growth from deeply nested containers
        if self.scopes.len() >= MAX_NESTING_DEPTH {
            return Err(ParseError::NestingTooDeep {
                depth: self.scopes.len() + 1,
                max: MAX_NESTING_DEPTH,
            }
            .into());
        }
        let end = self.box_end(info);
        let (payload_start, payload_len) = self.payload(info);
        if payload_skip > payload_len {
            return Err(ParseError::InvalidBoxSize {
                box_type: info.box_type,
                size: self.effective_size(info),
            }
            .into());
        }

        let (start, len) = self.payload_prefix(info, BoxContext::enter_len(info.box_type));
        let parent = self.ctx.parent;
        if sets_context(info.box_type, parent) {
            self.ctx = src.with_bytes(start, len, |prefix| self.ctx.enter(info.box_type, prefix))?;
        } else {
            self.ctx.parent = Some(info.box_type);
        }
        self.scopes.push((self.scope_end, parent));
        self.scope_end = end;
        self.position = payload_start + payload_skip;
        Ok(())
    }

    pub(crate) fn exit_container(&mut self) {
        if let Some((scope_end, parent)) = self.scopes.pop() {
            self.position = self.scope_end;
            self.scope_end = scope_end;
            if let Some(leaving) = self.ctx.parent
                && sets_context(leaving, parent)
            {
                match leaving {
                    BoxCode::STSD => self.ctx.stsd_version = None,
                    BoxCode::IREF => self.ctx.iref_version = None,
                    _ => self.ctx.handler = None,
                }
            }
            self.ctx.parent = parent;
        }
    }
}

fn sets_context(box_type: BoxCode, parent: Option<BoxCode>) -> bool {
    match box_type {
        BoxCode::STSD => parent == Some(BoxCode::STBL),
        BoxCode::IREF => parent == Some(BoxCode::META),
        BoxCode::MDIA => parent == Some(BoxCode::TRAK),
        _ => false,
    }
}
