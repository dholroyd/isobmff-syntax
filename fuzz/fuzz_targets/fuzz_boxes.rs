#![no_main]

use isobmff_syntax::boxes;
use isobmff_syntax::container::{RawBox, TypedBoxView};
use isobmff_syntax::header::{BoxHeader, FullBoxHeader};
use isobmff_syntax::layout::BoxContext;
use isobmff_syntax::streaming::{SliceBoxIterator, StreamingBoxIterator};
use libfuzzer_sys::fuzz_target;
use mp4ra_rust::BoxCode;
use std::fmt::Write as _;
use std::io::Cursor;

/// Prevent deeply nested input overflowing the stack inside the harness itself, and being
/// mistaken for a library defect.
const MAX_DEPTH: usize = 16;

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
        fn drive_registered(box_type: BoxCode, data: &[u8]) -> bool {
            match box_type {
                $(
                    boxes::$module::BOX_TYPE => {
                        if let Ok(view) =
                            <boxes::$module::$View as TypedBoxView>::from_raw_box(data)
                        {
                            let _ = write!(NullSink, "{:?}", view);
                        }
                        true
                    }
                )*
                _ => false,
            }
        }
    };
}

isobmff_syntax::for_each_box_view!(define_drive_registered);

/// Drives the parts of `RawBox` and the header decoders that are reachable for
/// any box
fn drive_raw(data: &[u8]) {
    if let Ok(raw) = RawBox::new(data) {
        let _ = raw.header();
        let _ = raw.size();
        let _ = raw.box_type();
        let _ = raw.header_size();
        let _ = raw.payload();
    }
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

fn drive_box(box_type: BoxCode, data: &[u8], ctx: &BoxContext) {
    drive_raw(data);
    match ctx.parent {
        Some(BoxCode::STSD) => drive_sample_entry(box_type, data, ctx),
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
        Some(BoxCode::IREF) => drive_item_reference(box_type, data, ctx.large_item_ids().unwrap_or(false)),
        _ => {
            if box_type == BoxCode::FREE || box_type == BoxCode::SKIP {
                if let Ok(v) = boxes::free::FreeSpaceBoxView::new(data) {
                    exercise!(v, boxes::FreeSpaceBoxOwned);
                }
            } else {
                drive_registered(box_type, data);
            }
        }
    }
}

fn drive_item_reference(box_type: BoxCode, data: &[u8], large_ids: bool) {
    match box_type {
        boxes::cdsc::BOX_TYPE => {
            if let Ok(v) = boxes::cdsc::ContentDescriptionReferenceBoxView::new(data, large_ids) {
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

/// Drives a sample entry under the layout the library chooses: from the
/// entry's code, or from the track's handler type when the code is not a known
/// sample entry type.
fn drive_sample_entry(box_type: BoxCode, data: &[u8], ctx: &BoxContext) {
    use boxes::sample_entry::{
        AudioSampleEntryView, SampleEntryKind, SampleEntryView, VisualSampleEntryView,
    };

    match SampleEntryKind::resolve(box_type, ctx.handler) {
        SampleEntryKind::Visual => {
            if let Ok(v) = VisualSampleEntryView::new(data) {
                exercise!(v, boxes::VisualSampleEntryOwned);
            }
        }
        SampleEntryKind::Audio => {
            if let Ok(v) = AudioSampleEntryView::with_context(data, ctx) {
                exercise!(v, boxes::AudioSampleEntryOwned);
            }
        }
        _ => {
            if let Ok(v) = SampleEntryView::new(data) {
                let _ = write!(NullSink, "{:?}", v);
                let _ = v.kind();
                let _ = v.header_size();
                let _ = v.children_data();
            }
        }
    }
}

/// Walks the boxes in the current scope of `iter`, driving the views of each
/// box, and descending into each box the iterator finds children in.
fn walk(iter: &mut SliceBoxIterator<'_>) {
    while let Ok(Some(info)) = iter.next_info() {
        let ctx = iter.context().clone();
        let data = iter.load_box(&info);
        drive_box(info.box_type, data, &ctx);

        // Entering does not depend on the iterator's position, so works on a
        // box it has already moved past.
        if iter.depth() < MAX_DEPTH && iter.enter(&info).unwrap_or(false) {
            walk(iter);
            iter.exit_container();
        }
    }
}

/// Walks the whole tree with the streaming iterator, which shares its parsing
/// with `SliceBoxIterator`, to cover the code that reads from a stream.
fn walk_stream(iter: &mut StreamingBoxIterator<Cursor<&[u8]>>) {
    while let Ok(Some(info)) = iter.next_info() {
        if iter.depth() < MAX_DEPTH && iter.enter(&info).unwrap_or(false) {
            walk_stream(iter);
            let _ = iter.exit_container();
        } else {
            let _ = iter.load_payload(&info);
        }
    }
}

fuzz_target!(|data: &[u8]| {
    walk(&mut SliceBoxIterator::new(data));

    if let Ok(mut iter) = StreamingBoxIterator::new(Cursor::new(data)) {
        walk_stream(&mut iter);
    }
});
