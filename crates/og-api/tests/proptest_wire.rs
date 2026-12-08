//! Property-based tests for the OGWire binary codec (`og-api`).
//!
//! Guards:
//! 1. Lossless bit-exact round-trip of arbitrary nested `WireValue` trees
//!    (including `-0.0`, `NaN`, `±Infinity`, typed arrays, math vectors, and maps).
//! 2. Lossless round-trip of typed IDL records (`Transform`, `UiOp`).
//! 3. Panic-free decoding on arbitrary/truncated byte slices.

use glam::{Quat, Vec2, Vec3};
use og_api::wire::record::Transform;
use og_api::wire::{
    UiCreateOp, UiEventKind, UiHostTag, UiInsertOp, UiListenOp, UiOp, UiPropOp, UiTextOp,
    WireValue, decode, encode_value,
};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn arb_f64() -> impl Strategy<Value = f64> {
    prop_oneof![
        any::<f64>(),
        Just(0.0_f64),
        Just(-0.0_f64),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(f64::NAN),
        Just(9_007_199_254_740_991.0_f64), // MAX_SAFE_INTEGER (53-bit handle)
    ]
}

fn arb_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        any::<f32>(),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(f32::NAN),
    ]
}

fn arb_finite_f32() -> impl Strategy<Value = f32> {
    (-1.0e6_f32..1.0e6_f32).prop_filter("finite", |v| v.is_finite())
}

fn arb_wire_value() -> impl Strategy<Value = WireValue> {
    let leaf = prop_oneof![
        Just(WireValue::Null),
        any::<bool>().prop_map(WireValue::Bool),
        arb_f64().prop_map(WireValue::Number),
        ".{0,32}".prop_map(WireValue::String),
        (arb_f32(), arb_f32()).prop_map(|(x, y)| WireValue::Vector2(Vec2::new(x, y))),
        (arb_f32(), arb_f32(), arb_f32())
            .prop_map(|(x, y, z)| WireValue::Vector3(Vec3::new(x, y, z))),
        (arb_f32(), arb_f32(), arb_f32(), arb_f32())
            .prop_map(|(x, y, z, w)| WireValue::Quaternion(Quat::from_xyzw(x, y, z, w))),
        prop::collection::vec(any::<u8>(), 0..32).prop_map(WireValue::U8),
        prop::collection::vec(any::<i32>(), 0..16).prop_map(WireValue::I32),
        prop::collection::vec(any::<u32>(), 0..16).prop_map(WireValue::U32),
        prop::collection::vec(arb_f32(), 0..16).prop_map(WireValue::F32),
        prop::collection::vec(arb_f64(), 0..16).prop_map(WireValue::F64),
    ];

    leaf.prop_recursive(
        3,  // max depth
        48, // target node count
        6,  // items per collection
        |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..6).prop_map(WireValue::Array),
                prop::collection::btree_map("[a-zA-Z0-9_]{0,12}", inner, 0..6)
                    .prop_map(WireValue::Object),
            ]
        },
    )
}

fn f32_bits_eq(a: f32, b: f32) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

fn f64_bits_eq(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

fn wire_value_bits_eq(a: &WireValue, b: &WireValue) -> bool {
    match (a, b) {
        (WireValue::Null, WireValue::Null) => true,
        (WireValue::Bool(x), WireValue::Bool(y)) => x == y,
        (WireValue::Number(x), WireValue::Number(y)) => f64_bits_eq(*x, *y),
        (WireValue::String(x), WireValue::String(y)) => x == y,
        (WireValue::Array(x), WireValue::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| wire_value_bits_eq(l, r))
        }
        (WireValue::Object(x), WireValue::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((lk, lv), (rk, rv))| lk == rk && wire_value_bits_eq(lv, rv))
        }
        (WireValue::Vector2(x), WireValue::Vector2(y)) => {
            f32_bits_eq(x.x, y.x) && f32_bits_eq(x.y, y.y)
        }
        (WireValue::Vector3(x), WireValue::Vector3(y)) => {
            f32_bits_eq(x.x, y.x) && f32_bits_eq(x.y, y.y) && f32_bits_eq(x.z, y.z)
        }
        (WireValue::Quaternion(x), WireValue::Quaternion(y)) => {
            f32_bits_eq(x.x, y.x)
                && f32_bits_eq(x.y, y.y)
                && f32_bits_eq(x.z, y.z)
                && f32_bits_eq(x.w, y.w)
        }
        (WireValue::U8(x), WireValue::U8(y)) => x == y,
        (WireValue::I32(x), WireValue::I32(y)) => x == y,
        (WireValue::U32(x), WireValue::U32(y)) => x == y,
        (WireValue::F32(x), WireValue::F32(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| f32_bits_eq(*l, *r))
        }
        (WireValue::F64(x), WireValue::F64(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| f64_bits_eq(*l, *r))
        }
        _ => false,
    }
}

fn arb_host_tag() -> impl Strategy<Value = UiHostTag> {
    prop_oneof![
        Just(UiHostTag::View),
        Just(UiHostTag::Text),
        Just(UiHostTag::Image),
        Just(UiHostTag::Scroll),
        Just(UiHostTag::Input),
        Just(UiHostTag::Icon),
        Just(UiHostTag::Line),
        Just(UiHostTag::Effect),
        Just(UiHostTag::Path),
    ]
}

fn arb_ui_op() -> impl Strategy<Value = UiOp> {
    prop_oneof![
        (any::<u32>(), arb_host_tag()).prop_map(|(id, tag)| UiOp::Create(UiCreateOp { id, tag })),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| UiOp::CreateText(UiTextOp { id, text })),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| UiOp::SetClass(UiTextOp { id, text })),
        (any::<u32>(), "[a-zA-Z]{1,12}", ".{0,24}")
            .prop_map(|(id, name, value)| UiOp::SetProp(UiPropOp { id, name, value })),
        (any::<u32>(), any::<bool>()).prop_map(|(id, on)| UiOp::Listen(UiListenOp {
            id,
            event: UiEventKind::Press,
            on,
        })),
        (any::<u32>(), any::<u32>(), any::<u32>()).prop_map(
            |(parent, child, before)| UiOp::Insert(UiInsertOp {
                parent,
                child,
                before,
            })
        ),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn wire_value_roundtrips_bit_exact(val in arb_wire_value()) {
        let encoded = encode_value(&val);
        let decoded: WireValue = decode(Some(&encoded), "proptest.wire_value")
            .expect("encoded WireValue must decode cleanly");
        prop_assert!(
            wire_value_bits_eq(&val, &decoded),
            "round-trip mismatch:\n  in:  {val:?}\n  out: {decoded:?}"
        );
    }

    #[test]
    fn transform_record_roundtrips_exact(
        px in arb_finite_f32(),
        py in arb_finite_f32(),
        pz in arb_finite_f32(),
        qx in arb_finite_f32(),
        qy in arb_finite_f32(),
        qz in arb_finite_f32(),
        qw in arb_finite_f32(),
        sx in arb_finite_f32(),
        sy in arb_finite_f32(),
        sz in arb_finite_f32(),
    ) {
        let tf = Transform {
            position: Vec3::new(px, py, pz),
            quaternion: Quat::from_xyzw(qx, qy, qz, qw),
            scale: Vec3::new(sx, sy, sz),
        };
        let encoded = encode_value(&tf);
        let decoded: Transform = decode(Some(&encoded), "proptest.transform")
            .expect("encoded Transform must decode cleanly");
        prop_assert!(f32_bits_eq(tf.position.x, decoded.position.x));
        prop_assert!(f32_bits_eq(tf.position.y, decoded.position.y));
        prop_assert!(f32_bits_eq(tf.position.z, decoded.position.z));
        prop_assert!(f32_bits_eq(tf.quaternion.x, decoded.quaternion.x));
        prop_assert!(f32_bits_eq(tf.quaternion.y, decoded.quaternion.y));
        prop_assert!(f32_bits_eq(tf.quaternion.z, decoded.quaternion.z));
        prop_assert!(f32_bits_eq(tf.quaternion.w, decoded.quaternion.w));
        prop_assert!(f32_bits_eq(tf.scale.x, decoded.scale.x));
        prop_assert!(f32_bits_eq(tf.scale.y, decoded.scale.y));
        prop_assert!(f32_bits_eq(tf.scale.z, decoded.scale.z));
    }

    #[test]
    fn ui_op_vec_roundtrips_exact(ops in prop::collection::vec(arb_ui_op(), 0..24)) {
        let encoded = encode_value(&ops);
        let decoded: Vec<UiOp> = decode(Some(&encoded), "proptest.ui_ops")
            .expect("encoded Vec<UiOp> must decode cleanly");
        prop_assert_eq!(ops, decoded);
    }

    #[test]
    fn wire_decode_never_panics_on_arbitrary_bytes(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
        let _ = decode::<WireValue>(Some(&bytes), "fuzz");
    }

    #[test]
    fn wire_decode_never_panics_on_truncated_payloads(
        val in arb_wire_value(),
        cut_ratio in 0usize..100,
    ) {
        let encoded = encode_value(&val);
        if !encoded.is_empty() {
            let cut = (encoded.len() * cut_ratio) / 100;
            if cut < encoded.len() {
                let res = decode::<WireValue>(Some(&encoded[..cut]), "truncated");
                // Truncated streams must fail cleanly or succeed without panicking.
                let _ = res;
            }
        }
    }
}

#[test]
fn btreemap_key_order_roundtrips_deterministically() {
    let mut map = BTreeMap::new();
    map.insert("neg_zero".to_string(), WireValue::Number(-0.0));
    map.insert("pos_zero".to_string(), WireValue::Number(0.0));
    map.insert("nan".to_string(), WireValue::Number(f64::NAN));
    map.insert("inf".to_string(), WireValue::Number(f64::INFINITY));
    map.insert("ninf".to_string(), WireValue::Number(f64::NEG_INFINITY));
    let val = WireValue::Object(map);
    let b1 = encode_value(&val);
    let b2 = encode_value(&val);
    assert_eq!(b1, b2);
    let decoded: WireValue = decode(Some(&b1), "specials").unwrap();
    assert!(wire_value_bits_eq(&val, &decoded));
}
