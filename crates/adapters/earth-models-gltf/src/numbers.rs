//! Reading the numbers of a file, wherever the file says they are.

use crate::malformed;
use gltf::Accessor;
use gltf::accessor::{DataType, Dimensions};
use gltf::buffer::{Source, View};
use ow_port_models::ModelError;

/// The bytes of a file that its text speaks of.
pub(crate) struct Numbers<'a> {
    bytes: &'a [u8],
}

/// One number as it is written.
fn one(bytes: &[u8], kind: DataType, normalized: bool) -> f32 {
    let whole = |value: u32, most: f32| {
        if normalized {
            value as f32 / most
        } else {
            value as f32
        }
    };
    let value = match (kind, bytes) {
        (DataType::F32, [a, b, c, d]) => f32::from_le_bytes([*a, *b, *c, *d]),
        (DataType::U8, [a]) => whole(u32::from(*a), 255.0),
        (DataType::U16, [a, b]) => whole(u32::from(u16::from_le_bytes([*a, *b])), 65_535.0),
        _ => 0.0,
    };
    if value.is_finite() { value } else { 0.0 }
}

impl<'a> Numbers<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    /// The bytes of a part of the file.
    pub(crate) fn view(&self, view: &View<'_>) -> Result<&'a [u8], ModelError> {
        if !matches!(view.buffer().source(), Source::Bin) || view.buffer().index() != 0 {
            return Err(ModelError::Unsupported("files beside it".to_owned()));
        }
        (view.offset().checked_add(view.length()))
            .and_then(|end| self.bytes.get(view.offset()..end))
            .ok_or_else(|| malformed("it speaks of bytes that are not there"))
    }

    /// The bytes of each of the values of an accessor, `size` of them each.
    fn values(
        &self,
        accessor: &Accessor<'_>,
        size: usize,
    ) -> Result<impl Iterator<Item = &'a [u8]> + use<'a>, ModelError> {
        let view = match accessor.view() {
            Some(view) if accessor.sparse().is_none() => view,
            _ => return Err(ModelError::Unsupported("sparse numbers".to_owned())),
        };
        let not_there = || malformed("it speaks of numbers that are not there");
        let stride = view.stride().unwrap_or(size);
        let count = accessor.count();
        if stride < size || count == 0 {
            return Err(not_there());
        }
        let end = (count - 1)
            .checked_mul(stride)
            .and_then(|last| last.checked_add(size))
            .and_then(|all| all.checked_add(accessor.offset()))
            .ok_or_else(not_there)?;
        let bytes = self.view(&view)?;
        let bytes = bytes.get(accessor.offset()..end).ok_or_else(not_there)?;
        // The last has only what is its own, and no gap after it.
        Ok(bytes.chunks(stride).filter_map(move |one| one.get(..size)))
    }

    /// Values of `N` numbers each. What is no number is 0.
    pub(crate) fn floats<const N: usize>(
        &self,
        accessor: &Accessor<'_>,
    ) -> Result<Vec<[f32; N]>, ModelError> {
        let kind = accessor.data_type();
        let has = accessor.dimensions();
        let long = match has {
            Dimensions::Vec2 => 2,
            Dimensions::Vec3 => 3,
            Dimensions::Vec4 => 4,
            _ => 0,
        };
        if long != N || !matches!(kind, DataType::F32 | DataType::U8 | DataType::U16) {
            return Err(ModelError::Unsupported(format!(
                "values of {has:?} written as {kind:?}"
            )));
        }
        let each = kind.size();
        let normalized = accessor.normalized();
        let values = self.values(accessor, each * N)?;
        Ok(values
            .map(|bytes| {
                let mut value = [0.0; N];
                for (slot, bytes) in value.iter_mut().zip(bytes.chunks(each)) {
                    *slot = one(bytes, kind, normalized);
                }
                value
            })
            .collect())
    }

    /// Colours, with an alpha of 1 where they have none.
    pub(crate) fn colors(&self, accessor: &Accessor<'_>) -> Result<Vec<[f32; 4]>, ModelError> {
        if accessor.dimensions() != Dimensions::Vec3 {
            return self.floats::<4>(accessor);
        }
        let colors = self.floats::<3>(accessor)?.into_iter();
        Ok(colors.map(|[r, g, b]| [r, g, b, 1.0]).collect())
    }

    pub(crate) fn indices(&self, accessor: &Accessor<'_>) -> Result<Vec<u32>, ModelError> {
        let kind = accessor.data_type();
        if accessor.dimensions() != Dimensions::Scalar
            || !matches!(kind, DataType::U8 | DataType::U16 | DataType::U32)
        {
            return Err(malformed("the order of its corners is not whole numbers"));
        }
        let values = self.values(accessor, kind.size())?;
        Ok(values
            .map(|bytes| match bytes {
                [a] => u32::from(*a),
                [a, b] => u32::from(u16::from_le_bytes([*a, *b])),
                [a, b, c, d] => u32::from_le_bytes([*a, *b, *c, *d]),
                _ => 0,
            })
            .collect())
    }
}
