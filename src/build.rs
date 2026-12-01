//! Building owned boxes from a [`SliceBoxIterator`].

use crate::container::OpaqueBoxOwned;
use crate::error::ParseError;
use crate::streaming::{BoxInfo, SliceBoxIterator};

/// An owned box that can be built from the box a [`SliceBoxIterator`] has
/// just returned.
pub trait BuildBox: Sized {
    /// Builds the box `info`, which `iter` has just returned from
    /// [`next_info`](SliceBoxIterator::next_info), along with all of its
    /// children.
    ///
    /// Afterwards, the iterator is positioned after the box.
    ///
    /// # Errors
    ///
    /// Returns the first error found in the box or any of its descendants
    fn build(iter: &mut SliceBoxIterator<'_>, info: &BoxInfo) -> Result<Self, ParseError>;
}

pub(crate) trait BuildChild: Sized {
    fn build_child(iter: &mut SliceBoxIterator<'_>, info: &BoxInfo) -> Result<Self, ParseError>;
}

pub(crate) fn typed<O: BuildBox, C>(
    iter: &mut SliceBoxIterator<'_>,
    info: &BoxInfo,
    wrap: impl FnOnce(O) -> C,
) -> Result<C, ParseError> {
    O::build(iter, info).map(wrap)
}

pub(crate) fn opaque(iter: &mut SliceBoxIterator<'_>, info: &BoxInfo) -> OpaqueBoxOwned {
    OpaqueBoxOwned::new(iter.load_box(info).to_vec())
        .expect("the iterator only returns boxes whose size matches their extent")
}

pub(crate) fn build_children<C: BuildChild>(
    iter: &mut SliceBoxIterator<'_>,
    info: &BoxInfo,
) -> Result<Vec<C>, ParseError> {
    if !iter.enter(info)? {
        iter.skip_box(info);
        return Ok(Vec::new());
    }
    let mut children = Vec::new();
    let result = loop {
        match iter.next_info() {
            Ok(Some(child)) => match C::build_child(iter, &child) {
                Ok(c) => children.push(c),
                Err(error) => break Err(error),
            },
            Ok(None) => break Ok(children),
            Err(error) => break Err(error),
        }
    };
    iter.exit_container();
    result
}

#[cfg(test)]
pub(crate) fn build_bytes<T: BuildBox>(data: &[u8]) -> T {
    let mut iter = SliceBoxIterator::new(data);
    let info = iter.next_info().unwrap().expect("no box");
    let built = T::build(&mut iter, &info).unwrap();
    assert!(iter.next_info().unwrap().is_none(), "more than one box");
    built
}
