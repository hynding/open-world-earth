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
    let signed = |value: i16, most: f32| {
        if normalized {
            (f32::from(value) / most).max(-1.0)
        } else {
            f32::from(value)
        }
    };
    let value = match (kind, bytes) {
        (DataType::F32, [a, b, c, d]) => f32::from_le_bytes([*a, *b, *c, *d]),
        (DataType::U8, [a]) => whole(u32::from(*a), 255.0),
        (DataType::U16, [a, b]) => whole(u32::from(u16::from_le_bytes([*a, *b])), 65_535.0),
        (DataType::I8, [a]) => signed(i16::from(i8::from_le_bytes([*a])), 127.0),
        (DataType::I16, [a, b]) => signed(i16::from_le_bytes([*a, *b]), 32_767.0),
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

    /// The bytes of each of the values of an accessor, `size` of them each, or
    /// of those alone whose places `which` lists in order, lowest first.
    fn values<'b>(
        &self,
        accessor: &Accessor<'_>,
        size: usize,
        which: Option<&'b [u32]>,
    ) -> Result<impl Iterator<Item = &'a [u8]> + use<'a, 'b>, ModelError> {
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
        if (which.and_then(<[u32]>::last)).is_some_and(|last| *last as usize >= count) {
            return Err(not_there());
        }
        let all = which.map_or(count, <[u32]>::len);
        Ok((0..all).filter_map(move |number| {
            let place = which.map_or(number, |it| it.get(number).map_or(0, |it| *it as usize));
            // The last has only what is its own, and no gap after it.
            bytes.get(place * stride..place * stride + size)
        }))
    }

    /// Values of `N` numbers each, of all or of those that `which` lists in
    /// order. What is no number is 0.
    pub(crate) fn floats<const N: usize>(
        &self,
        accessor: &Accessor<'_>,
        which: Option<&[u32]>,
    ) -> Result<Vec<[f32; N]>, ModelError> {
        let kind = accessor.data_type();
        let has = accessor.dimensions();
        let long = match has {
            Dimensions::Vec2 => 2,
            Dimensions::Vec3 => 3,
            Dimensions::Vec4 => 4,
            _ => 0,
        };
        if long != N || kind == DataType::U32 {
            return Err(ModelError::Unsupported(format!(
                "values of {has:?} written as {kind:?}"
            )));
        }
        let each = kind.size();
        let normalized = accessor.normalized();
        let values = self.values(accessor, each * N, which)?;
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
    pub(crate) fn colors(
        &self,
        accessor: &Accessor<'_>,
        which: Option<&[u32]>,
    ) -> Result<Vec<[f32; 4]>, ModelError> {
        if accessor.dimensions() != Dimensions::Vec3 {
            return self.floats::<4>(accessor, which);
        }
        let colors = self.floats::<3>(accessor, which)?.into_iter();
        Ok(colors.map(|[r, g, b]| [r, g, b, 1.0]).collect())
    }

    /// Matrices of four columns.
    pub(crate) fn matrices(
        &self,
        accessor: &Accessor<'_>,
        most: usize,
    ) -> Result<Vec<[[f32; 4]; 4]>, ModelError> {
        if accessor.dimensions() != Dimensions::Mat4 || accessor.data_type() != DataType::F32 {
            return Err(malformed("the places of its bones are no matrices"));
        }
        if accessor.count() > most {
            return Err(ModelError::TooLarge("too many bones".to_owned()));
        }
        let values = self.values(accessor, 64, None)?;
        Ok(values
            .map(|bytes| {
                let mut matrix = [[0.0; 4]; 4];
                for (slot, bytes) in matrix.iter_mut().flatten().zip(bytes.chunks(4)) {
                    *slot = one(bytes, DataType::F32, false);
                }
                matrix
            })
            .collect())
    }

    /// The order of corners, as places in the lists of values.
    pub(crate) fn indices(&self, accessor: &Accessor<'_>) -> Result<Vec<u32>, ModelError> {
        let kind = accessor.data_type();
        if accessor.dimensions() != Dimensions::Scalar
            || !matches!(kind, DataType::U8 | DataType::U16 | DataType::U32)
        {
            return Err(malformed("the order of its corners is not whole numbers"));
        }
        let values = self.values(accessor, kind.size(), None)?;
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
