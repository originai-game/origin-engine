//! Compile-time offset reflection for `#[repr(C)]` built-in components and
//! resources whose in-memory byte layout matches packed ECS SoA columns
//! byte-for-byte (Seam 3).

use crate::error::{Error, Result};
use crate::error_code::ErrorCode;
use crate::reflect::{FieldType, Layout, Schema};
use crate::scope::StateScope;

/// Compact field kind tag carried in static [`PodFieldMeta`] tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FieldKindTag {
    F32 = 0,
    F64 = 1,
    I32 = 2,
    U32 = 3,
    I64 = 4,
    U64 = 5,
    Vec2 = 6,
    Vec3 = 7,
    Vec4 = 8,
    Quat = 9,
    Mat4 = 10,
    Bool8 = 11,
    Enum = 12,
    Ease = 13,
    Str = 14,
    List = 15,
}

impl FieldKindTag {
    /// Converts a runtime [`FieldType`] into its corresponding [`FieldKindTag`].
    pub const fn from_field_type(ty: FieldType) -> Self {
        match ty {
            FieldType::F32 => Self::F32,
            FieldType::F64 => Self::F64,
            FieldType::I32 => Self::I32,
            FieldType::U32 => Self::U32,
            FieldType::I64 => Self::I64,
            FieldType::U64 => Self::U64,
            FieldType::Vec2 => Self::Vec2,
            FieldType::Vec3 => Self::Vec3,
            FieldType::Vec4 => Self::Vec4,
            FieldType::Quat => Self::Quat,
            FieldType::Mat4 => Self::Mat4,
            FieldType::Bool => Self::Bool8,
            FieldType::Enum => Self::Enum,
            FieldType::Ease => Self::Ease,
            FieldType::Str(_) => Self::Str,
            FieldType::List(_, _) => Self::List,
        }
    }
}

/// Static metadata for one field of a [`PodComponent`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PodFieldMeta {
    pub name: &'static str,
    pub field_index: u8,
    pub offset: u16,
    pub size: u16,
    pub kind: FieldKindTag,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Marker trait for `#[repr(C)]` built-in components and resources whose
/// memory layout is identical to their packed ECS SoA column bytes.
///
/// # Safety
/// Implementors MUST guarantee:
/// 1. `#[repr(C)]` with no uninitialized padding bytes (explicit zeroed `_pad`
///    fields where alignment requires them) so byte hashes are deterministic.
/// 2. Every bit pattern valid for the packed ECS column is valid for `Self`
///    (e.g., use [`crate::Bool8`] instead of `bool`).
/// 3. `FIELD_OFFSETS` matches `Schema` field order, offsets, sizes, and kinds.
pub unsafe trait PodComponent: Copy + Default + 'static {
    const SCHEMA_NAME: &'static str;
    const SCOPE: StateScope;
    const ALIGN: usize = core::mem::align_of::<Self>();
    const SIZE: usize = core::mem::size_of::<Self>();
    const SCHEMA_HASH: u64;
    const FIELD_OFFSETS: &'static [PodFieldMeta];

    /// Views `self` as immutable packed bytes with zero allocation.
    #[inline]
    fn as_bytes(&self) -> &[u8] {
        // SAFETY: Trait contract forbids uninitialized padding bytes.
        unsafe { core::slice::from_raw_parts((self as *const Self).cast::<u8>(), Self::SIZE) }
    }

    /// Reinterprets a properly aligned packed slice as `&Self`.
    #[inline]
    fn from_bytes(bytes: &[u8]) -> &Self {
        debug_assert_eq!(bytes.len(), Self::SIZE);
        debug_assert_eq!(bytes.as_ptr().align_offset(Self::ALIGN), 0);
        // SAFETY: Caller guarantees size and alignment; trait guarantees Pod layout.
        unsafe { &*bytes.as_ptr().cast::<Self>() }
    }

    /// Reinterprets a properly aligned mutable packed slice as `&mut Self`.
    #[inline]
    fn from_bytes_mut(bytes: &mut [u8]) -> &mut Self {
        debug_assert_eq!(bytes.len(), Self::SIZE);
        debug_assert_eq!(bytes.as_mut_ptr().align_offset(Self::ALIGN), 0);
        // SAFETY: Caller guarantees size and alignment; trait guarantees Pod layout.
        unsafe { &mut *bytes.as_mut_ptr().cast::<Self>() }
    }

    /// Verifies at registration/test time that a runtime [`Schema`] matches
    /// this [`PodComponent`]'s compile-time size and field offsets exactly.
    fn validate_against_schema(schema: &Schema) -> Result<()> {
        if schema.name != Self::SCHEMA_NAME {
            return Err(Error::with_code(
                ErrorCode::SchemaMismatch,
                format!(
                    "PodComponent '{}' registered against schema '{}'",
                    Self::SCHEMA_NAME,
                    schema.name
                ),
            ));
        }
        let layout = Layout::of(schema);
        if layout.size() != Self::SIZE {
            return Err(Error::with_code(
                ErrorCode::SchemaMismatch,
                format!(
                    "PodComponent '{}' size {} != schema packed size {}",
                    Self::SCHEMA_NAME,
                    Self::SIZE,
                    layout.size()
                ),
            ));
        }
        if schema.fields.len() != Self::FIELD_OFFSETS.len() {
            return Err(Error::with_code(
                ErrorCode::SchemaMismatch,
                format!(
                    "PodComponent '{}' has {} fields, schema has {}",
                    Self::SCHEMA_NAME,
                    Self::FIELD_OFFSETS.len(),
                    schema.fields.len()
                ),
            ));
        }
        for (i, (meta, field)) in Self::FIELD_OFFSETS
            .iter()
            .zip(schema.fields.iter())
            .enumerate()
        {
            let range = layout.range(i);
            let expected_kind = FieldKindTag::from_field_type(field.ty);
            if meta.name != field.name
                || usize::from(meta.offset) != range.start
                || usize::from(meta.size) != range.len()
                || meta.kind != expected_kind
            {
                return Err(Error::with_code(
                    ErrorCode::SchemaMismatch,
                    format!(
                        "PodComponent '{}.{}' offset/size/kind mismatch (pod: {}..{} {:?}, schema: {}..{} {:?})",
                        Self::SCHEMA_NAME,
                        meta.name,
                        meta.offset,
                        meta.offset + meta.size,
                        meta.kind,
                        range.start,
                        range.end,
                        expected_kind
                    ),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reflect::FieldSchema;

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct SamplePod {
        x: f32,
        y: f32,
        flags: u32,
    }

    const SAMPLE_FIELDS: &[PodFieldMeta] = &[
        PodFieldMeta {
            name: "x",
            field_index: 0,
            offset: 0,
            size: 4,
            kind: FieldKindTag::F32,
            min: None,
            max: None,
        },
        PodFieldMeta {
            name: "y",
            field_index: 1,
            offset: 4,
            size: 4,
            kind: FieldKindTag::F32,
            min: None,
            max: None,
        },
        PodFieldMeta {
            name: "flags",
            field_index: 2,
            offset: 8,
            size: 4,
            kind: FieldKindTag::U32,
            min: None,
            max: None,
        },
    ];

    // SAFETY: `SamplePod` is `#[repr(C)]` with `Pod`+`Zeroable` and exact `SAMPLE_FIELDS` offsets.
    unsafe impl PodComponent for SamplePod {
        const SCHEMA_NAME: &'static str = "test.SamplePod";
        const SCOPE: StateScope = StateScope::Sim;
        const SCHEMA_HASH: u64 = 0x1234;
        const FIELD_OFFSETS: &'static [PodFieldMeta] = SAMPLE_FIELDS;
    }

    #[test]
    fn pod_roundtrip_and_schema_validation() {
        let schema = Schema {
            name: "test.SamplePod".into(),
            doc: String::new(),
            fields: vec![
                FieldSchema::new("x", FieldType::F32),
                FieldSchema::new("y", FieldType::F32),
                FieldSchema::new("flags", FieldType::U32),
            ],
        };
        SamplePod::validate_against_schema(&schema).unwrap();

        let v = SamplePod {
            x: 1.5,
            y: -2.25,
            flags: 7,
        };
        let bytes = v.as_bytes();
        assert_eq!(bytes.len(), 12);
        let mut aligned = [0u32; 3];
        let buf = bytemuck::cast_slice_mut::<u32, u8>(&mut aligned);
        buf.copy_from_slice(bytes);
        assert_eq!(*SamplePod::from_bytes(buf), v);
    }
}
