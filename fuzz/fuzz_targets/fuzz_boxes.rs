#![no_main]

use isobmff_syntax::boxes;
use isobmff_syntax::container::{BoxIterator, RawBox, TypedBoxView};
use isobmff_syntax::header::{BoxHeader, FullBoxHeader};
use isobmff_syntax::streaming::{BoxInfo, SliceBoxIterator, StreamingBoxIterator};
use libfuzzer_sys::fuzz_target;
use isobmff_syntax::boxes::hdlr::HandlerReferenceBox as _;
use mp4ra_rust::{BoxCode, HandlerCode};
use std::fmt::Write as _;
use std::io::Cursor;

/// Prevent deeply nested input overflowing the stack inside the harness itself, and being
/// mistaken for a library defect.
const MAX_DEPTH: u32 = 16;

/// A `fmt::Write` sink that discards its input, so `Debug` can drive a view's
/// accessors without allocating a string for every box.
struct NullSink;

impl std::fmt::Write for NullSink {
    fn write_str(&mut self, _: &str) -> std::fmt::Result {
        Ok(())
    }
}

/// Reads every field of `$view`.
macro_rules! exercise {
    ($view:expr, $Owned:ty) => {{
        let view = $view;
        let _ = write!(NullSink, "{:?}", view);
        let _ = <$Owned>::try_from(&view);
    }};
}

macro_rules! define_drive_registered {
    ( $( $module:ident :: { $View:ident, $Owned:ident } ),* $(,)? ) => {
        fn drive_registered(box_type: BoxCode, data: &[u8]) -> Option<Option<BoxIterator<'_>>> {
            match box_type {
                $(
                    boxes::$module::BOX_TYPE => {
                        let view =
                            <boxes::$module::$View as TypedBoxView>::from_raw_box(data).ok()?;
                        let children = view.child_boxes();
                        exercise!(view, boxes::$module::$Owned);
                        Some(children)
                    }
                )*
                _ => None,
            }
        }
    };
}

isobmff_syntax::for_each_box_view!(define_drive_registered);

/// Drives the parts of `RawBox` and the header decoders that are reachable for
/// any box
fn drive_raw(raw: &RawBox) {
    let data = raw.data();
    let _ = raw.header();
    let _ = raw.size();
    let _ = raw.box_type();
    let _ = raw.header_size();
    let _ = raw.payload();

    // The checked constructor; the iterator itself uses `new_unchecked`.
    let _ = RawBox::new(data);

    if let Ok(header) = BoxHeader::parse(data, data.len()) {
        let _ = header.payload_size();
        let _ = header.has_extended_size();
        let _ = header.box_type_bytes();
    }
    if let Ok(header) = FullBoxHeader::parse(data, data.len()) {
        let _ = header.payload_size();
        let _ = header.payload_offset();
        let _ = header.total_header_size();
    }
}

/// What the walker knows about the position of the boxes it is visiting.
///
/// Every box is visited exactly once, so the work done per input is bounded by
/// the input's size.
#[derive(Clone, Copy)]
struct Context {
    parent: Option<BoxCode>,
    /// The enclosing track's `mdia/hdlr` handler type, once seen
    handler: Option<HandlerCode>,
    depth: u32,
}

impl Context {
    fn child(self, parent: BoxCode, handler: Option<HandlerCode>) -> Self {
        Self {
            parent: Some(parent),
            handler,
            depth: self.depth + 1,
        }
    }
}

/// The header-only iterators from `streaming`, stepped in lockstep with the
/// `BoxIterator` walk so that all three are checked against each other.
///
/// The in-memory walk is the reference: the streaming iterators are told where
/// each container's children start using the offset it found, so they descend
/// exactly as far as the views do.
struct Streams<'a> {
    input: &'a [u8],
    stream: StreamingBoxIterator<Cursor<&'a [u8]>>,
    slice: SliceBoxIterator<'a>,
}

impl<'a> Streams<'a> {
    fn new(input: &'a [u8]) -> Option<Self> {
        Some(Self {
            input,
            stream: StreamingBoxIterator::new(Cursor::new(input)).ok()?,
            slice: SliceBoxIterator::new(input),
        })
    }

    /// Advances both streaming iterators and checks that they, and `raw` (the
    /// box `BoxIterator` produced, or `None` once it has finished), describe the
    /// same box.
    ///
    /// Returns `None` once the streaming iterators have finished. An error is
    /// treated as finishing: after one, the two iterators do not agree on what
    /// comes next, and neither does `BoxIterator`, which just stops.
    fn next(&mut self, raw: Option<&RawBox<'a>>) -> Option<BoxInfo> {
        let from_stream = self.stream.next_info().ok().flatten();
        let from_slice = self.slice.next_info().ok().flatten();
        let info = match (from_stream, from_slice) {
            (Some(a), Some(b)) => {
                assert_eq!(
                    (a.box_type, a.size, a.header_size, a.offset),
                    (b.box_type, b.size, b.header_size, b.offset),
                    "StreamingBoxIterator and SliceBoxIterator disagree"
                );
                Some(b)
            }
            (None, None) => None,
            (a, b) => panic!(
                "StreamingBoxIterator and SliceBoxIterator disagree: {a:?} vs {b:?}"
            ),
        };

        match (raw, &info) {
            (Some(raw), Some(info)) => {
                let offset = raw.data().as_ptr() as usize - self.input.as_ptr() as usize;
                assert_eq!(
                    (raw.box_type(), offset as u64, raw.header_size(), raw.size()),
                    (
                        info.box_type,
                        info.offset,
                        info.header_size as usize,
                        self.slice.effective_size(info)
                    ),
                    "BoxIterator and SliceBoxIterator disagree"
                );
            }
            (Some(raw), None) => {
                // The one deliberate difference: inside a container that stops
                // short of the end of the file, `BoxIterator` takes size 0 to
                // mean the end of the container, while the streaming iterators
                // reject it, as the box would extend past its parent.
                assert_eq!(
                    raw.data()[..4],
                    [0; 4],
                    "BoxIterator produced {:?} where SliceBoxIterator found none",
                    raw.box_type()
                );
            }
            (None, Some(info)) => {
                panic!("SliceBoxIterator produced {info:?} where BoxIterator found none")
            }
            (None, None) => {}
        }
        info
    }

    /// Enters the container `info`, whose children start `payload_skip` bytes
    /// into its payload. Returns whether both iterators entered it.
    fn enter(&mut self, info: &BoxInfo, payload_skip: u64) -> bool {
        let entered_stream = self.stream.enter_container(info, payload_skip).is_ok();
        let entered_slice = self.slice.enter_container(info, payload_skip).is_ok();
        assert_eq!(
            entered_stream, entered_slice,
            "only one of StreamingBoxIterator and SliceBoxIterator entered {info:?}"
        );
        entered_stream
    }

    fn exit(&mut self) {
        let _ = self.stream.exit_container();
        self.slice.exit_container();
    }

    /// Reads a leaf box's payload through both iterators, checking that it is
    /// the payload `BoxIterator` found.
    fn load_payload(&mut self, info: &BoxInfo, raw: &RawBox<'a>) {
        let from_slice = self.slice.load_payload(info);
        assert_eq!(from_slice, raw.payload(), "SliceBoxIterator payload differs");
        match self.stream.load_payload(info) {
            Ok(from_stream) => {
                assert_eq!(from_stream, from_slice, "StreamingBoxIterator payload differs")
            }
            Err(e) => panic!("StreamingBoxIterator failed to load {info:?}: {e:?}"),
        }
    }
}

/// Walks `iter`, and with it `streams`, positioned at the same list of boxes.
fn walk<'a>(iter: BoxIterator<'a>, ctx: Context, mut streams: Option<&mut Streams<'a>>) {
    if ctx.depth >= MAX_DEPTH {
        return;
    }
    // `hdlr` is a sibling of the `minf` that leads to `stsd`, so a handler type
    // found in this list applies to the boxes after it.
    let mut handler = ctx.handler;
    for raw in iter {
        let info = streams.as_deref_mut().and_then(|s| s.next(Some(&raw)));
        if info.is_none() {
            // The streaming iterators stop here, at a box only `BoxIterator`
            // accepts.
            streams = None;
        }

        drive_raw(&raw);
        let box_type = raw.box_type();
        let box_data = raw.data();

        let registered = match drive_registered(box_type, box_data) {
            Some(children) => children,
            None => {
                // Unrecognised type: still fuzz the version/flags decode.
                let _ = FullBoxHeader::parse(box_data, box_data.len());
                None
            }
        };
        if box_type == BoxCode::HDLR && ctx.parent == Some(BoxCode::MDIA) {
            if let Ok(v) = boxes::hdlr::HandlerReferenceBoxView::new(box_data) {
                handler = Some(v.handler_type());
            }
        }
        let box_ctx = Context { handler, ..ctx };
        let children = drive_unregistered(box_type, box_data, box_ctx).or(registered);

        let Some(children) = children else {
            if let (Some(s), Some(info)) = (streams.as_deref_mut(), &info) {
                s.load_payload(info, &raw);
            }
            continue;
        };

        // Drive the lookup helpers with a type taken from the input.
        if let Some(first) = children.clone().next() {
            let wanted = first.box_type();
            let _ = children.clone().find_by_type(wanted);
            let _ = children.clone().filter_by_type(wanted);
        }

        // A new track starts without a known handler type.
        let child_handler = if box_type == BoxCode::MDIA { None } else { handler };
        let child_ctx = ctx.child(box_type, child_handler);

        match (streams.as_deref_mut(), &info) {
            (Some(s), Some(info)) => {
                let payload_skip = (children.remaining().as_ptr() as usize)
                    .checked_sub(raw.payload().as_ptr() as usize)
                    .filter(|&skip| skip <= raw.payload().len())
                    .unwrap_or_else(|| {
                        panic!("{box_type:?} children do not lie within its payload")
                    });
                if s.enter(info, payload_skip as u64) {
                    walk(children, child_ctx, Some(&mut *s));
                    s.exit();
                } else {
                    walk(children, child_ctx, None);
                }
            }
            _ => walk(children, child_ctx, None),
        }
    }

    // `BoxIterator` has finished, so the streaming iterators must have too.
    if let Some(s) = streams {
        s.next(None);
    }
}

/// Drives the view types the canonical list cannot carry, because their new()
/// needs additional context: `free`/`skip` share one view, the `iref` reference views
/// have to be told the item-ID width, and the `tref`/`trgr`/`grpl`/`stsd` child
/// views take their type from whatever the parent contains.
///
/// `ctx` describes the position of the box itself. Returns the box's children,
/// for a sample entry.
fn drive_unregistered(box_type: BoxCode, data: &[u8], ctx: Context) -> Option<BoxIterator<'_>> {
    if box_type == BoxCode::FREE || box_type == BoxCode::SKIP {
        if let Ok(v) = boxes::free::FreeSpaceBoxView::new(data) {
            exercise!(v, boxes::FreeSpaceBoxOwned);
        }
    }

    // Item reference boxes carry either 16- or 32-bit item IDs, selected by the
    // enclosing `iref` version, so drive both widths.
    for large_ids in [false, true] {
        match box_type {
            boxes::cdsc::BOX_TYPE => {
                if let Ok(v) = boxes::cdsc::ContentDescriptionReferenceBoxView::new(data, large_ids)
                {
                    exercise!(v, boxes::ContentDescriptionReferenceBoxOwned);
                }
            }
            boxes::dimg::BOX_TYPE => {
                if let Ok(v) = boxes::dimg::DerivedImageReferenceBoxView::new(data, large_ids) {
                    exercise!(v, boxes::DerivedImageReferenceBoxOwned);
                }
            }
            boxes::thmb::BOX_TYPE => {
                if let Ok(v) = boxes::thmb::ThumbnailReferenceBoxView::new(data, large_ids) {
                    exercise!(v, boxes::ThumbnailReferenceBoxOwned);
                }
            }
            _ => {}
        }
    }

    match ctx.parent {
        Some(BoxCode::TREF) => {
            if let Ok(v) = boxes::tref::TrackReferenceTypeBoxView::new(data) {
                exercise!(v, boxes::TrackReferenceTypeBoxOwned);
            }
        }
        Some(BoxCode::TRGR) => {
            if let Ok(v) = boxes::trgr::TrackGroupTypeBoxView::new(data) {
                exercise!(v, boxes::TrackGroupTypeBoxOwned);
            }
        }
        Some(BoxCode::GRPL) => {
            if let Ok(v) = boxes::grpl::EntityGroupEntryBoxView::new(data) {
                exercise!(v, boxes::EntityGroupEntryBoxOwned);
            }
        }
        Some(BoxCode::STSD) => return drive_sample_entry(data, ctx),
        _ => {}
    }
    None
}

/// Drives a sample entry, returning its children under the layout selected by
/// the track's handler type.
///
/// Only the layout the handler type selects is decoded. Without a recognised
/// handler type, the generic view picks the layout from the entry's fourcc.
fn drive_sample_entry(data: &[u8], ctx: Context) -> Option<BoxIterator<'_>> {
    use boxes::sample_entry::{AudioSampleEntryView, SampleEntryView, VisualSampleEntryView};

    match ctx.handler {
        Some(HandlerCode::VIDE) => VisualSampleEntryView::new(data).ok().map(|v| {
            exercise!(v, boxes::VisualSampleEntryOwned);
            v.children()
        }),
        Some(HandlerCode::SOUN) => AudioSampleEntryView::new(data).ok().map(|v| {
            exercise!(v, boxes::AudioSampleEntryOwned);
            v.children()
        }),
        _ => SampleEntryView::new(data).ok().map(|v| {
            let _ = write!(NullSink, "{:?}", v);
            let _ = v.kind();
            let _ = v.header_size();
            let _ = v.children_data();
            v.children()
        }),
    }
}

fuzz_target!(|data: &[u8]| {
    let mut streams = Streams::new(data);
    walk(
        BoxIterator::new(data),
        Context {
            parent: None,
            handler: None,
            depth: 0,
        },
        streams.as_mut(),
    );
});
