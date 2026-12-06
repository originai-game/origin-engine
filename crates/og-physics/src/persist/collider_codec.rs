//! Narrow asset-shape codec scoped exclusively to `rapier::ColliderSet`.
//!
//! Instead of intercepting the entire simulation tree with raw byte-offset
//! splicing, [`ColliderSetAssetCodec`] serializes ONLY `ColliderSet` into
//! explicit typed segments separated at asset-backed collider shapes
//! (`TriMesh`, `HeightField`, `ConvexPolyhedron`, `Polyline`). Multi-MB
//! geometry is never encoded into snapshots and is rebuilt on decode from
//! the registered assets via [`ShapeKey`].

use crate::shared::ShapeKey;
use og_core::{Error, ErrorKind, Result};
use og_physics_data::{codec, encode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// A serialized `rapier::ColliderSet` with asset-backed `SharedShape` values
/// factored out as explicit [`ShapeKey`] entries between byte segments.
///
/// Invariant: `segments.len() == asset_shapes.len() + 1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct EncodedColliderSet {
    pub segments: Vec<Vec<u8>>,
    pub asset_shapes: Vec<ShapeKey>,
}

/// Encodes a `rapier::ColliderSet`, factoring out every collider whose
/// corresponding slot entry in `slot_keys` is `Some(key)`.
pub(crate) fn encode_collider_set<C: Serialize>(
    colliders: &C,
    slot_keys: &[Option<ShapeKey>],
) -> Result<EncodedColliderSet> {
    if slot_keys.iter().all(Option::is_none) {
        let mut bytes = Vec::new();
        encode(&mut bytes, colliders).map_err(|e| {
            Error::new(
                ErrorKind::Invalid,
                format!("collider set failed to serialize: {e}"),
            )
        })?;
        return Ok(EncodedColliderSet {
            segments: vec![bytes],
            asset_shapes: Vec::new(),
        });
    }
    let mut ser = ColliderSetSerializer {
        segments: Vec::with_capacity(slot_keys.iter().filter(|k| k.is_some()).count() + 1),
        current: Vec::new(),
        asset_shapes: Vec::new(),
        slot_keys,
        slot_cursor: 0,
        in_colliders: false,
        saw_collider_set: false,
    };
    colliders.serialize(&mut ser).map_err(|e| {
        Error::new(
            ErrorKind::Invalid,
            format!("collider set failed to serialize: {e}"),
        )
    })?;
    if !ser.saw_collider_set {
        return Err(Error::new(
            ErrorKind::Invalid,
            "ColliderSetAssetCodec did not observe Rapier's ColliderSet struct",
        ));
    }
    if ser.slot_cursor != slot_keys.len() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "ColliderSetAssetCodec slot count mismatch: visited {}, expected {}",
                ser.slot_cursor,
                slot_keys.len()
            ),
        ));
    }
    ser.segments.push(ser.current);
    Ok(EncodedColliderSet {
        segments: ser.segments,
        asset_shapes: ser.asset_shapes,
    })
}

/// Reconstructs a `rapier::ColliderSet` from an [`EncodedColliderSet`],
/// invoking `rebuild_shape` for each [`ShapeKey`] in order.
pub(crate) fn decode_collider_set<C, S>(
    encoded: &EncodedColliderSet,
    mut rebuild_shape: impl FnMut(ShapeKey) -> Result<S>,
) -> Result<C>
where
    C: DeserializeOwned,
    S: Serialize,
{
    use bincode::Options;
    let parse = |e: bincode::Error| {
        Error::new(
            ErrorKind::Parse,
            format!("the collider set does not decode: {e}"),
        )
    };
    if encoded.segments.len() != encoded.asset_shapes.len() + 1 {
        return Err(Error::new(
            ErrorKind::Parse,
            format!(
                "encoded collider set segment count {} does not match {} asset shapes",
                encoded.segments.len(),
                encoded.asset_shapes.len()
            ),
        ));
    }
    if encoded.asset_shapes.is_empty() {
        return codec().deserialize(&encoded.segments[0]).map_err(parse);
    }
    let total_base: usize = encoded.segments.iter().map(Vec::len).sum();
    let mut full = Vec::with_capacity(total_base + encoded.asset_shapes.len() * 64);
    for (seg, &key) in encoded.segments.iter().zip(&encoded.asset_shapes) {
        full.extend_from_slice(seg);
        let built = rebuild_shape(key)?;
        encode(&mut full, &built).map_err(parse)?;
    }
    full.extend_from_slice(encoded.segments.last().expect("non-empty segments"));
    codec().deserialize(&full).map_err(parse)
}

struct ColliderSetSerializer<'a> {
    segments: Vec<Vec<u8>>,
    current: Vec<u8>,
    asset_shapes: Vec<ShapeKey>,
    slot_keys: &'a [Option<ShapeKey>],
    slot_cursor: usize,
    in_colliders: bool,
    saw_collider_set: bool,
}

impl ColliderSetSerializer<'_> {
    fn inner(&mut self) -> bincode::Serializer<&mut Vec<u8>, impl bincode::Options> {
        bincode::Serializer::new(&mut self.current, codec())
    }
}

enum CodecStruct<'a, 'b> {
    Plain(&'b mut ColliderSetSerializer<'a>),
    ColliderSet(&'b mut ColliderSetSerializer<'a>),
    Collider {
        ser: &'b mut ColliderSetSerializer<'a>,
        key: Option<ShapeKey>,
    },
}

impl<'a, 'b> serde::Serializer for &'b mut ColliderSetSerializer<'a> {
    type Ok = ();
    type Error = bincode::Error;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = CodecStruct<'a, 'b>;
    type SerializeStructVariant = Self;

    fn serialize_bool(self, v: bool) -> bincode::Result<()> {
        serde::Serializer::serialize_bool(&mut self.inner(), v)
    }
    fn serialize_i8(self, v: i8) -> bincode::Result<()> {
        serde::Serializer::serialize_i8(&mut self.inner(), v)
    }
    fn serialize_i16(self, v: i16) -> bincode::Result<()> {
        serde::Serializer::serialize_i16(&mut self.inner(), v)
    }
    fn serialize_i32(self, v: i32) -> bincode::Result<()> {
        serde::Serializer::serialize_i32(&mut self.inner(), v)
    }
    fn serialize_i64(self, v: i64) -> bincode::Result<()> {
        serde::Serializer::serialize_i64(&mut self.inner(), v)
    }
    fn serialize_i128(self, v: i128) -> bincode::Result<()> {
        serde::Serializer::serialize_i128(&mut self.inner(), v)
    }
    fn serialize_u8(self, v: u8) -> bincode::Result<()> {
        serde::Serializer::serialize_u8(&mut self.inner(), v)
    }
    fn serialize_u16(self, v: u16) -> bincode::Result<()> {
        serde::Serializer::serialize_u16(&mut self.inner(), v)
    }
    fn serialize_u32(self, v: u32) -> bincode::Result<()> {
        serde::Serializer::serialize_u32(&mut self.inner(), v)
    }
    fn serialize_u64(self, v: u64) -> bincode::Result<()> {
        serde::Serializer::serialize_u64(&mut self.inner(), v)
    }
    fn serialize_u128(self, v: u128) -> bincode::Result<()> {
        serde::Serializer::serialize_u128(&mut self.inner(), v)
    }
    fn serialize_f32(self, v: f32) -> bincode::Result<()> {
        serde::Serializer::serialize_f32(&mut self.inner(), v)
    }
    fn serialize_f64(self, v: f64) -> bincode::Result<()> {
        serde::Serializer::serialize_f64(&mut self.inner(), v)
    }
    fn serialize_char(self, v: char) -> bincode::Result<()> {
        serde::Serializer::serialize_char(&mut self.inner(), v)
    }
    fn serialize_str(self, v: &str) -> bincode::Result<()> {
        serde::Serializer::serialize_str(&mut self.inner(), v)
    }
    fn serialize_bytes(self, v: &[u8]) -> bincode::Result<()> {
        serde::Serializer::serialize_bytes(&mut self.inner(), v)
    }
    fn serialize_none(self) -> bincode::Result<()> {
        serde::Serializer::serialize_none(&mut self.inner())
    }
    fn serialize_some<T: ?Sized + Serialize>(self, v: &T) -> bincode::Result<()> {
        self.current.push(1);
        v.serialize(self)
    }
    fn serialize_unit(self) -> bincode::Result<()> {
        Ok(())
    }
    fn serialize_unit_struct(self, _name: &'static str) -> bincode::Result<()> {
        Ok(())
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
    ) -> bincode::Result<()> {
        serde::Serializer::serialize_unit_variant(&mut self.inner(), name, variant_index, variant)
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> bincode::Result<()> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> bincode::Result<()> {
        serde::Serializer::serialize_unit_variant(&mut self.inner(), name, variant_index, variant)?;
        value.serialize(self)
    }
    fn serialize_seq(self, len: Option<usize>) -> bincode::Result<Self::SerializeSeq> {
        let _ = serde::Serializer::serialize_seq(&mut self.inner(), len)?;
        Ok(self)
    }
    fn serialize_tuple(self, _len: usize) -> bincode::Result<Self::SerializeTuple> {
        Ok(self)
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> bincode::Result<Self::SerializeTupleStruct> {
        Ok(self)
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        _len: usize,
    ) -> bincode::Result<Self::SerializeTupleVariant> {
        serde::Serializer::serialize_unit_variant(&mut self.inner(), name, variant_index, variant)?;
        Ok(self)
    }
    fn serialize_map(self, len: Option<usize>) -> bincode::Result<Self::SerializeMap> {
        let _ = serde::Serializer::serialize_map(&mut self.inner(), len)?;
        Ok(self)
    }
    fn serialize_struct(
        self,
        name: &'static str,
        _len: usize,
    ) -> bincode::Result<Self::SerializeStruct> {
        if name == "ColliderSet" {
            self.saw_collider_set = true;
            return Ok(CodecStruct::ColliderSet(self));
        }
        if self.in_colliders && name == "Collider" {
            let key = self.slot_keys.get(self.slot_cursor).copied().flatten();
            self.slot_cursor += 1;
            return Ok(CodecStruct::Collider { ser: self, key });
        }
        Ok(CodecStruct::Plain(self))
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        _len: usize,
    ) -> bincode::Result<Self::SerializeStructVariant> {
        serde::Serializer::serialize_unit_variant(&mut self.inner(), name, variant_index, variant)?;
        Ok(self)
    }
    fn is_human_readable(&self) -> bool {
        false
    }
}

impl serde::ser::SerializeSeq for &mut ColliderSetSerializer<'_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> bincode::Result<()> {
        value.serialize(&mut **self)
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

impl serde::ser::SerializeTuple for &mut ColliderSetSerializer<'_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> bincode::Result<()> {
        value.serialize(&mut **self)
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

impl serde::ser::SerializeTupleStruct for &mut ColliderSetSerializer<'_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> bincode::Result<()> {
        value.serialize(&mut **self)
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

impl serde::ser::SerializeTupleVariant for &mut ColliderSetSerializer<'_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> bincode::Result<()> {
        value.serialize(&mut **self)
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

impl serde::ser::SerializeMap for &mut ColliderSetSerializer<'_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> bincode::Result<()> {
        key.serialize(&mut **self)
    }
    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> bincode::Result<()> {
        value.serialize(&mut **self)
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

impl serde::ser::SerializeStructVariant for &mut ColliderSetSerializer<'_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        _key: &'static str,
        value: &T,
    ) -> bincode::Result<()> {
        value.serialize(&mut **self)
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

impl serde::ser::SerializeStruct for CodecStruct<'_, '_> {
    type Ok = ();
    type Error = bincode::Error;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> bincode::Result<()> {
        match self {
            CodecStruct::Plain(ser) => value.serialize(&mut **ser),
            CodecStruct::ColliderSet(ser) => {
                let was = ser.in_colliders;
                if key == "colliders" {
                    ser.in_colliders = true;
                }
                let res = value.serialize(&mut **ser);
                ser.in_colliders = was;
                res
            }
            CodecStruct::Collider { ser, key: shape } => {
                if key == "shape"
                    && let Some(k) = *shape
                {
                    ser.segments.push(std::mem::take(&mut ser.current));
                    ser.asset_shapes.push(k);
                    return Ok(());
                }
                value.serialize(&mut **ser)
            }
        }
    }
    fn end(self) -> bincode::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key(mesh: u64) -> ShapeKey {
        ShapeKey {
            shape: crate::SHAPE_TRIMESH,
            mesh,
            scale: [1.0f32.to_bits(); 3],
            round_radius: 0,
        }
    }

    #[cfg(feature = "dim3")]
    #[test]
    fn collider_set_asset_codec_canary_3d() {
        use rapier3d::prelude::*;
        let mut set = ColliderSet::new();
        let h_prim = set.insert(ColliderBuilder::ball(0.5).user_data(11).build());
        let h_asset = set.insert(ColliderBuilder::cuboid(1.0, 2.0, 3.0).user_data(22).build());
        let slot_keys: Vec<Option<ShapeKey>> = set
            .iter()
            .map(|(h, _)| (h == h_asset).then(|| test_key(777)))
            .collect();
        let encoded = encode_collider_set(&set, &slot_keys).unwrap();
        assert_eq!(encoded.asset_shapes, vec![test_key(777)]);
        assert_eq!(encoded.segments.len(), 2);

        let decoded: ColliderSet = decode_collider_set(&encoded, |k| {
            assert_eq!(k, test_key(777));
            Ok(SharedShape::cuboid(1.0, 2.0, 3.0))
        })
        .unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[h_prim].user_data, 11);
        assert_eq!(decoded[h_asset].user_data, 22);
        assert_eq!(decoded[h_asset].shape().shape_type(), ShapeType::Cuboid);
    }

    #[cfg(feature = "dim2")]
    #[test]
    fn collider_set_asset_codec_canary_2d() {
        use rapier2d::prelude::*;
        let mut set = ColliderSet::new();
        let h_prim = set.insert(ColliderBuilder::ball(0.5).user_data(11).build());
        let h_asset = set.insert(ColliderBuilder::cuboid(1.0, 2.0).user_data(22).build());
        let slot_keys: Vec<Option<ShapeKey>> = set
            .iter()
            .map(|(h, _)| (h == h_asset).then(|| test_key(888)))
            .collect();
        let encoded = encode_collider_set(&set, &slot_keys).unwrap();
        assert_eq!(encoded.asset_shapes, vec![test_key(888)]);
        assert_eq!(encoded.segments.len(), 2);

        let decoded: ColliderSet = decode_collider_set(&encoded, |k| {
            assert_eq!(k, test_key(888));
            Ok(SharedShape::cuboid(1.0, 2.0))
        })
        .unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[h_prim].user_data, 11);
        assert_eq!(decoded[h_asset].user_data, 22);
        assert_eq!(decoded[h_asset].shape().shape_type(), ShapeType::Cuboid);
    }
}
