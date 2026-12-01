//! Streaming box iteration for large files.
//!
//! This module provides types for iterating over boxes in a stream without
//! loading entire files into memory. Only box headers are read during iteration;
//! box payloads can be loaded on demand or skipped entirely.
//!
//! # Scope bounds enforcement
//!
//! When iterating within a container (after [`enter_container`]), the parent
//! box's declared size establishes an authoritative boundary for its children.
//! If [`next_info`] encounters a child box whose declared size exceeds the
//! remaining bytes in the parent scope, it returns
//! [`Err(ParseError::BoxExceedsScope)`](crate::error::ParseError::BoxExceedsScope)
//! rather than returning the box or silently truncating it.
//!
//! This is a deliberate design choice. Many MP4 parsers (notably FFmpeg) silently
//! clamp an oversized child to fit the parent and continue. This library takes a
//! stricter approach: a box whose header claims more bytes than are available is
//! assumed to be corrupt, and handing its (necessarily incomplete) payload to the
//! caller would force every consumer to defend against truncated data. Returning
//! an error lets the caller decide how to respond - a linter can report the
//! structural violation, while a player could catch the error and call
//! [`exit_container`] to resume parsing at the parent's next sibling.
//!
//! The parent's size is trusted over the child's because it was already validated
//! against *its* parent (or against the file size at the top level), forming a
//! chain of checked boundaries. The child's size is an unchecked claim that is
//! provably wrong when it exceeds the space available.
//!
//! Likewise, if 1 to 7 bytes remain at the end of a scope, too few to hold a
//! box header, [`next_info`] returns
//! [`Err(ParseError::TrailingBytes)`](crate::error::ParseError::TrailingBytes).
//! The exception is a 32-bit zero ending the children of a `udta` in a QuickTime
//! file (see [`BoxContext::quicktime`](crate::BoxContext::quicktime)), which
//! QTFF allows for historical reasons, and which ends the scope normally.
//!
//! After either error, the iterator advances to the end of the
//! current scope. Subsequent calls to `next_info` will return `Ok(None)`.
//! Call `exit_container` to resume iteration in the parent scope.
//!
//! [`enter_container`]: StreamingBoxIterator::enter_container
//! [`next_info`]: StreamingBoxIterator::next_info
//! [`exit_container`]: StreamingBoxIterator::exit_container

use crate::error::{BoxReadError, ParseError};
use crate::layout::BoxContext;
use crate::walker::{ByteSource, FOREIGN_INFO, Walker};
use mp4ra_rust::BoxCode;
use std::io::{Read, Seek, SeekFrom};
use std::num::NonZeroU64;

/// The declared size of a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxSize {
    /// A known size (from the 32-bit or 64-bit extended size field).
    Known(NonZeroU64),
    /// size=0: box extends to the end of its containing scope.
    #[default]
    ToEnd,
}

/// Information about a box in the file without its payload.
#[derive(Debug, Clone)]
pub struct BoxInfo {
    /// The box type (four-character code).
    pub box_type: BoxCode,
    /// Declared size of the box.
    pub size: BoxSize,
    /// Size of the header (8 for standard, 16 for extended size).
    pub header_size: u8,
    /// Offset of the box start in the file.
    pub offset: u64,
}

impl BoxInfo {
    /// Returns the offset of the payload data.
    pub fn payload_offset(&self) -> u64 {
        self.offset + self.header_size as u64
    }
}

struct ReaderSource<R> {
    reader: R,
    pos: Option<u64>,
    buf: Vec<u8>,
}

impl<R: Read + Seek> ReaderSource<R> {
    fn seek(&mut self, offset: u64) -> std::io::Result<()> {
        if self.pos != Some(offset) {
            self.pos = None;
            self.reader.seek(SeekFrom::Start(offset))?;
            self.pos = Some(offset);
        }
        Ok(())
    }

    fn read_vec(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, BoxReadError> {
        self.seek(offset)?;
        let mut data = Vec::with_capacity(len);
        self.pos = None;
        let n = self.reader.by_ref().take(len as u64).read_to_end(&mut data)?;
        self.pos = Some(offset + n as u64);
        if n != len {
            return Err(ParseError::BufferTooShort { expected: len, found: n }.into());
        }
        Ok(data)
    }
}

impl<R: Read + Seek> ByteSource for ReaderSource<R> {
    type Error = BoxReadError;

    fn with_bytes<T>(
        &mut self,
        offset: u64,
        len: usize,
        f: impl FnOnce(&[u8]) -> T,
    ) -> Result<T, BoxReadError> {
        self.seek(offset)?;
        self.buf.resize(len, 0);
        self.pos = None;
        self.reader.read_exact(&mut self.buf)?;
        self.pos = Some(offset + len as u64);
        Ok(f(&self.buf))
    }
}

/// An iterator over boxes in a stream, reading only headers.
///
/// This allows iterating over boxes in large files without loading
/// the entire file into memory. Box payloads can be loaded on demand
/// or skipped entirely using [`skip_box`](Self::skip_box).
///
/// # Example
///
/// ```no_run
/// use isobmff_syntax::streaming::StreamingBoxIterator;
/// use std::fs::File;
/// use std::io::BufReader;
///
/// let file = File::open("video.mp4")?;
/// let reader = BufReader::new(file);
/// let mut iter = StreamingBoxIterator::new(reader)?;
///
/// while let Some(info) = iter.next_info()? {
///     println!("Box: {:?} at offset {} (size {:?})", info.box_type, info.offset, info.size);
///     // Skip past this box to continue iteration
///     iter.skip_box(&info)?;
/// }
/// # Ok::<(), isobmff_syntax::error::BoxReadError>(())
/// ```
pub struct StreamingBoxIterator<R> {
    src: ReaderSource<R>,
    walker: Walker,
    /// Maximum size allowed for `load_box`/`load_payload` allocations.
    max_load_size: u64,
}

/// Default maximum size for `load_box`/`load_payload` (256 MB).
const DEFAULT_MAX_LOAD_SIZE: u64 = 256 * 1024 * 1024;

impl<R: Read + Seek> StreamingBoxIterator<R> {
    /// Creates a new streaming iterator.
    ///
    /// The reader's position is reset to the beginning of the stream.
    pub fn new(mut reader: R) -> Result<Self, BoxReadError> {
        let file_size = reader.seek(SeekFrom::End(0))?;
        reader.seek(SeekFrom::Start(0))?;

        Ok(Self {
            src: ReaderSource { reader, pos: Some(0), buf: Vec::new() },
            walker: Walker::new(0, file_size),
            max_load_size: DEFAULT_MAX_LOAD_SIZE,
        })
    }

    /// Sets the maximum size allowed for [`load_box`](Self::load_box) and
    /// [`load_payload`](Self::load_payload) allocations.
    ///
    /// Defaults to 256 MB. Calls that would exceed this limit return
    /// [`ParseError::BoxTooLargeToLoad`].
    pub fn set_max_load_size(&mut self, max: u64) {
        self.max_load_size = max;
    }

    /// Reads the next box header and returns its info.
    ///
    /// This only reads the box header (8-16 bytes). The reader position
    /// is left at the start of the payload. Call [`skip_box`](Self::skip_box)
    /// to advance past the payload, or [`load_box`](Self::load_box) to read it.
    ///
    /// Returns `Ok(None)` when the end of the current scope is reached.
    /// Returns [`Err(ParseError::BoxExceedsScope)`](ParseError::BoxExceedsScope)
    /// if the box's declared size exceeds the remaining bytes in the scope.
    pub fn next_info(&mut self) -> Result<Option<BoxInfo>, BoxReadError> {
        let info = self.walker.next_info(&mut self.src)?;
        if let Some(info) = &info {
            self.src.seek(info.payload_offset())?;
        }
        Ok(info)
    }

    /// Returns the context for the boxes in the current scope.
    ///
    /// The context records the parent box, and what the iterator has learned
    /// from boxes it has passed: the file's brands, the track's handler type,
    /// and the version of an enclosing `stsd` or `iref`.
    pub fn context(&self) -> &BoxContext {
        self.walker.context()
    }

    /// Enters a box if it contains child boxes, and returns whether it did.
    ///
    /// Where the children start depends on the box type, the start of its
    /// payload, and the [`context`](Self::context): for example, a sample
    /// entry's layout depends on the track's handler type. Box types this
    /// crate does not know are treated as having no children.
    ///
    /// If the box has no children, the iterator is left where it was, and the
    /// caller should skip or load the box as usual. Entering does not depend
    /// on the iterator's position, so a box can be entered after it has been
    /// loaded.
    pub fn enter(&mut self, info: &BoxInfo) -> Result<bool, BoxReadError> {
        self.walker.enter(&mut self.src, info)
    }

    /// Returns the effective byte size of a box, resolving `BoxSize::ToEnd`
    /// to the remaining bytes in the current scope.
    pub fn effective_size(&self, info: &BoxInfo) -> u64 {
        self.walker.effective_size(info)
    }

    /// Skips past a box without reading its payload.
    ///
    /// After calling this, [`next_info`](Self::next_info) will return the next box.
    pub fn skip_box(&mut self, info: &BoxInfo) -> Result<(), BoxReadError> {
        self.walker.skip(info);
        Ok(())
    }

    /// Checks that `size` bytes may be loaded.
    fn load_len(&self, size: u64) -> Result<usize, BoxReadError> {
        if size > self.max_load_size {
            return Err(ParseError::BoxTooLargeToLoad { size, max: self.max_load_size }.into());
        }
        usize::try_from(size).map_err(|_| {
            ParseError::BoxTooLargeToLoad { size, max: usize::MAX as u64 }.into()
        })
    }

    /// Loads the entire box (header + payload) into memory.
    ///
    /// After calling this, [`next_info`](Self::next_info) will return the next box.
    pub fn load_box(&mut self, info: &BoxInfo) -> Result<Vec<u8>, BoxReadError> {
        let len = self.load_len(self.walker.effective_size(info))?;
        let data = self.src.read_vec(info.offset, len)?;
        self.walker.skip(info);
        Ok(data)
    }

    /// Loads only the payload of a box into memory.
    ///
    /// After calling this, [`next_info`](Self::next_info) will return the next box.
    pub fn load_payload(&mut self, info: &BoxInfo) -> Result<Vec<u8>, BoxReadError> {
        let (start, len) = self.walker.payload(info);
        let len = self.load_len(len)?;
        let data = self.src.read_vec(start, len)?;
        self.walker.skip(info);
        Ok(data)
    }

    /// Enters a container box, scoping iteration to its children.
    ///
    /// After calling this, `next_info()` will iterate over child boxes within
    /// the container. Call `exit_container()` when done to resume iteration
    /// after the container.
    ///
    /// `payload_skip` specifies how many bytes to skip at the start of the
    /// payload (e.g., 4 for FullBox containers that have version+flags before children).
    pub fn enter_container(&mut self, info: &BoxInfo, payload_skip: u64) -> Result<(), BoxReadError> {
        self.walker.enter_container(&mut self.src, info, payload_skip)
    }

    /// Exits the current container scope, resuming iteration after it.
    ///
    /// Does nothing at the top level.
    pub fn exit_container(&mut self) -> Result<(), BoxReadError> {
        self.walker.exit_container();
        Ok(())
    }

    /// Returns the current nesting depth (0 = top-level).
    pub fn depth(&self) -> usize {
        self.walker.depth()
    }

    /// Returns the current offset in the stream.
    pub fn current_offset(&self) -> u64 {
        self.walker.position()
    }

    /// Returns the total file size.
    pub fn file_size(&self) -> u64 {
        self.walker.file_size()
    }

    /// Returns a reference to the underlying reader.
    pub fn get_ref(&self) -> &R {
        &self.src.reader
    }

    /// Returns a mutable reference to the underlying reader.
    pub fn get_mut(&mut self) -> &mut R {
        self.src.pos = None;
        &mut self.src.reader
    }

    /// Consumes the iterator and returns the underlying reader.
    pub fn into_inner(self) -> R {
        self.src.reader
    }
}

#[derive(Clone, Copy)]
struct SliceSource<'a> {
    data: &'a [u8],
    base_offset: u64,
}

impl<'a> SliceSource<'a> {
    fn range(&self, offset: u64, len: u64) -> &'a [u8] {
        let start = offset.checked_sub(self.base_offset).expect(FOREIGN_INFO);
        let end = start.checked_add(len).expect(FOREIGN_INFO);
        let start = usize::try_from(start).expect(FOREIGN_INFO);
        let end = usize::try_from(end).expect(FOREIGN_INFO);
        self.data.get(start..end).expect(FOREIGN_INFO)
    }
}

impl ByteSource for SliceSource<'_> {
    type Error = ParseError;

    fn with_bytes<T>(
        &mut self,
        offset: u64,
        len: usize,
        f: impl FnOnce(&[u8]) -> T,
    ) -> Result<T, ParseError> {
        Ok(f(self.range(offset, len as u64)))
    }
}

/// A zero-copy box iterator over an in-memory byte slice.
///
/// Unlike [`StreamingBoxIterator`] which reads from a `Read + Seek` stream and
/// copies box data into `Vec<u8>`, this iterator returns `&[u8]` sub-slices of
/// the original data - no allocation or copying is needed.
///
/// # Example
///
/// ```no_run
/// use isobmff_syntax::streaming::SliceBoxIterator;
///
/// fn validate(data: &[u8]) -> Result<(), isobmff_syntax::error::ParseError> {
///     let mut iter = SliceBoxIterator::new(data);
///
///     while let Some(info) = iter.next_info()? {
///         let box_data = iter.load_box(&info);
///         println!("Box: {:?} ({} bytes)", info.box_type, box_data.len());
///     }
///     Ok(())
/// }
/// ```
pub struct SliceBoxIterator<'a> {
    src: SliceSource<'a>,
    walker: Walker,
}

impl<'a> SliceBoxIterator<'a> {
    /// Creates a new iterator over the given byte slice.
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            src: SliceSource { data, base_offset: 0 },
            walker: Walker::new(0, data.len() as u64),
        }
    }

    /// Creates a new iterator with a base offset applied to all reported positions.
    ///
    /// Use this when the slice represents data at a known offset within a larger
    /// file, so that all `BoxInfo::offset` values and error offsets reflect the
    /// true file position rather than being slice-relative.
    pub fn with_base_offset(data: &'a [u8], base_offset: u64) -> Result<Self, ParseError> {
        let total_size = base_offset.checked_add(data.len() as u64).ok_or(
            ParseError::BufferTooShort {
                expected: usize::MAX,
                found: data.len(),
            },
        )?;
        Ok(Self {
            src: SliceSource { data, base_offset },
            walker: Walker::new(base_offset, total_size),
        })
    }

    /// Reads the next box header and returns its info.
    ///
    /// Returns `Ok(None)` when the end of the current scope is reached.
    /// Returns [`Err(ParseError::BoxExceedsScope)`](ParseError::BoxExceedsScope)
    /// if the box's declared size exceeds the remaining bytes in the scope.
    pub fn next_info(&mut self) -> Result<Option<BoxInfo>, ParseError> {
        self.walker.next_info(&mut self.src)
    }

    /// Returns the context for the boxes in the current scope.
    ///
    /// The context records the parent box, and what the iterator has learned
    /// from boxes it has passed: the file's brands, the track's handler type,
    /// and the version of an enclosing `stsd` or `iref`.
    pub fn context(&self) -> &BoxContext {
        self.walker.context()
    }

    /// Enters a box if it contains child boxes, and returns whether it did.
    ///
    /// Where the children start depends on the box type, the start of its
    /// payload, and the [`context`](Self::context): for example, a sample
    /// entry's layout depends on the track's handler type. Box types this
    /// crate does not know are treated as having no children.
    ///
    /// If the box has no children, the iterator is left where it was, and the
    /// caller should skip or load the box as usual. Entering does not depend
    /// on the iterator's position, so a box can be entered after it has been
    /// loaded.
    pub fn enter(&mut self, info: &BoxInfo) -> Result<bool, ParseError> {
        self.walker.enter(&mut self.src, info)
    }

    /// Returns the effective byte size of a box, resolving `BoxSize::ToEnd`
    /// to the remaining bytes in the current scope.
    pub fn effective_size(&self, info: &BoxInfo) -> u64 {
        self.walker.effective_size(info)
    }

    /// Skips past a box without reading its data.
    pub fn skip_box(&mut self, info: &BoxInfo) {
        self.walker.skip(info);
    }

    /// Returns a sub-slice of the original data for the entire box (header + payload).
    ///
    /// This is zero-copy - no allocation or memcpy is performed.
    /// Advances the iterator past this box.
    pub fn load_box(&mut self, info: &BoxInfo) -> &'a [u8] {
        let data = self.src.range(info.offset, self.walker.effective_size(info));
        self.walker.skip(info);
        data
    }

    /// Returns a sub-slice of the original data for the box payload only.
    ///
    /// This is zero-copy - no allocation or memcpy is performed.
    /// Advances the iterator past this box.
    pub fn load_payload(&mut self, info: &BoxInfo) -> &'a [u8] {
        let (start, len) = self.walker.payload(info);
        let data = self.src.range(start, len);
        self.walker.skip(info);
        data
    }

    /// Enters a container box, scoping iteration to its children.
    ///
    /// `payload_skip` specifies how many bytes to skip at the start of the
    /// payload (e.g., 4 for FullBox containers that have version+flags before children).
    pub fn enter_container(&mut self, info: &BoxInfo, payload_skip: u64) -> Result<(), ParseError> {
        self.walker.enter_container(&mut self.src, info, payload_skip)
    }

    /// Exits the current container scope, resuming iteration after it.
    ///
    /// Does nothing at the top level.
    pub fn exit_container(&mut self) {
        self.walker.exit_container();
    }

    /// Returns the current nesting depth (0 = top-level).
    pub fn depth(&self) -> usize {
        self.walker.depth()
    }

    /// Returns the total data length.
    pub fn file_size(&self) -> u64 {
        self.walker.file_size()
    }

    /// Returns the absolute offset of the next box in the current scope.
    #[cfg(test)]
    pub(crate) fn position(&self) -> u64 {
        self.walker.position()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    //! Tests of how each iterator fetches bytes. How a walk proceeds is
    //! shared by both iterators, and tested in `walker`.

    use super::*;
    use std::io::Cursor;

    pub(crate) fn make_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = 8 + payload.len();
        let mut data = Vec::with_capacity(size);
        data.extend_from_slice(&(size as u32).to_be_bytes());
        data.extend_from_slice(box_type);
        data.extend_from_slice(payload);
        data
    }

    pub(crate) fn make_extended_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = 16 + payload.len();
        let mut data = Vec::with_capacity(size);
        data.extend_from_slice(&1u32.to_be_bytes()); // size = 1 indicates extended size
        data.extend_from_slice(box_type);
        data.extend_from_slice(&(size as u64).to_be_bytes());
        data.extend_from_slice(payload);
        data
    }

    /// `moov { tkhd }` followed by `mdat`, and the `tkhd` box alone.
    fn moov_then_mdat() -> (Vec<u8>, Vec<u8>) {
        let tkhd = make_box(b"tkhd", b"track header");
        let mut data = make_box(b"moov", &tkhd);
        data.extend(make_box(b"mdat", b"media data that should not leak"));
        (data, tkhd)
    }

    #[test]
    fn streaming_load_box_and_payload() {
        let (data, tkhd) = moov_then_mdat();
        let mut iter = StreamingBoxIterator::new(Cursor::new(data)).unwrap();

        let moov = iter.next_info().unwrap().unwrap();
        iter.enter_container(&moov, 0).unwrap();
        let info = iter.next_info().unwrap().unwrap();
        assert_eq!(iter.load_box(&info).unwrap(), tkhd);
        assert!(iter.next_info().unwrap().is_none());
        iter.exit_container().unwrap();

        let mdat = iter.next_info().unwrap().unwrap();
        assert_eq!(iter.load_payload(&mdat).unwrap(), b"media data that should not leak");
        assert!(iter.next_info().unwrap().is_none());
    }

    #[test]
    fn slice_load_box_and_payload() {
        let (data, tkhd) = moov_then_mdat();
        let mut iter = SliceBoxIterator::new(&data);

        let moov = iter.next_info().unwrap().unwrap();
        iter.enter_container(&moov, 0).unwrap();
        let info = iter.next_info().unwrap().unwrap();
        assert_eq!(iter.load_box(&info), tkhd);
        assert!(iter.next_info().unwrap().is_none());
        iter.exit_container();

        let mdat = iter.next_info().unwrap().unwrap();
        assert_eq!(iter.load_payload(&mdat), b"media data that should not leak");
        assert!(iter.next_info().unwrap().is_none());
    }

    /// A reader that returns at most one byte per `read`.
    struct Trickle(Cursor<Vec<u8>>);

    impl Read for Trickle {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(1);
            self.0.read(&mut buf[..n])
        }
    }

    impl Seek for Trickle {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.0.seek(pos)
        }
    }

    #[test]
    fn streaming_short_reads_leave_reader_at_payload() {
        let mut data = make_extended_box(b"free", b"abc");
        data.extend(make_box(b"ftyp", b"isom\0\0\0\0qt  "));
        let mut iter = StreamingBoxIterator::new(Trickle(Cursor::new(data))).unwrap();

        let free = iter.next_info().unwrap().unwrap();
        assert_eq!(free.header_size, 16);
        assert_eq!(iter.get_mut().stream_position().unwrap(), 16);
        iter.skip_box(&free).unwrap();

        // Reading the brands must not move the reader off the payload.
        let ftyp = iter.next_info().unwrap().unwrap();
        assert_eq!(iter.context().brand, crate::layout::FileBrand::QuickTime);
        assert_eq!(iter.get_mut().stream_position().unwrap(), ftyp.payload_offset());
        assert_eq!(iter.load_payload(&ftyp).unwrap(), b"isom\0\0\0\0qt  ");
        assert!(iter.next_info().unwrap().is_none());
    }

    #[test]
    fn streaming_reads_after_caller_moves_reader() {
        let mut data = make_box(b"free", b"abc");
        data.extend(make_box(b"mdat", b"xyz"));
        let mut iter = StreamingBoxIterator::new(Cursor::new(data)).unwrap();

        let free = iter.next_info().unwrap().unwrap();
        iter.get_mut().seek(SeekFrom::Start(13)).unwrap();
        assert_eq!(iter.load_payload(&free).unwrap(), b"abc");

        let mdat = iter.next_info().unwrap().unwrap();
        assert_eq!(mdat.box_type, BoxCode::MDAT);
        iter.get_mut().seek(SeekFrom::Start(0)).unwrap();
        assert_eq!(iter.load_payload(&mdat).unwrap(), b"xyz");
    }

    #[test]
    fn streaming_max_load_size() {
        let data = make_box(b"mdat", b"abcd");
        let mut iter = StreamingBoxIterator::new(Cursor::new(data)).unwrap();
        iter.set_max_load_size(4);

        let mdat = iter.next_info().unwrap().unwrap();
        assert!(matches!(
            iter.load_box(&mdat),
            Err(BoxReadError::Parse(ParseError::BoxTooLargeToLoad { size: 12, max: 4 }))
        ));
        assert_eq!(iter.load_payload(&mdat).unwrap(), b"abcd");
    }

    #[test]
    fn slice_with_base_offset_reports_file_offsets() {
        let (mut data, tkhd) = moov_then_mdat();
        data.extend([0, 0, 0, 100, b'f', b'r', b'e', b'e']);
        let mut iter = SliceBoxIterator::with_base_offset(&data, 1000).unwrap();

        let moov = iter.next_info().unwrap().unwrap();
        assert_eq!(moov.offset, 1000);
        iter.enter_container(&moov, 0).unwrap();
        let info = iter.next_info().unwrap().unwrap();
        assert_eq!(info.offset, 1008);
        assert_eq!(iter.load_box(&info), tkhd);
        iter.exit_container();

        let mdat = iter.next_info().unwrap().unwrap();
        assert_eq!(mdat.offset, 1000 + 8 + tkhd.len() as u64);
        assert_eq!(iter.load_payload(&mdat), b"media data that should not leak");

        let free_offset = 1000 + data.len() as u64 - 8;
        assert!(matches!(
            iter.next_info(),
            Err(ParseError::BoxExceedsScope { box_offset, .. }) if box_offset == free_offset
        ));
    }
}
