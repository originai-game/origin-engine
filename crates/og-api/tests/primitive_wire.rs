//! The generated open-value ABI preserves floats and typed-array identity.
use og_api::wire::{self, WireValue as V};

#[test]
fn generated_open_values_preserve_binary_domains_and_reject_malformed_packets() {
    for number in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -0.0,
        9007199254740991.0,
    ] {
        let bytes = wire::encode_value(&V::Number(number));
        let V::Number(decoded) = wire::decode(Some(&bytes), "value").unwrap() else {
            panic!("number variant lost")
        };
        assert_eq!(decoded.to_bits(), number.to_bits());
    }
    let value = V::Object(
        [
            (
                "values".into(),
                V::Array(vec![V::Null, V::Bool(true), V::String("é".into())]),
            ),
            ("u8".into(), V::U8(vec![0, 255])),
            ("i32".into(), V::I32(vec![i32::MIN, i32::MAX])),
            ("u32".into(), V::U32(vec![0, u32::MAX])),
            ("f32".into(), V::F32(vec![-0.0, f32::INFINITY])),
            ("f64".into(), V::F64(vec![-0.0, f64::NEG_INFINITY])),
            ("vec2".into(), V::Vector2(glam::Vec2::new(1.0, 2.0))),
            ("vec3".into(), V::Vector3(glam::Vec3::new(1.0, 2.0, 3.0))),
            ("quat".into(), V::Quaternion(glam::Quat::IDENTITY)),
        ]
        .into(),
    );
    let bytes = wire::encode_value(&value);
    assert_eq!(wire::decode::<V>(Some(&bytes), "value").unwrap(), value);
    for end in 1..bytes.len() {
        assert!(wire::decode::<V>(Some(&bytes[..end]), "value").is_err());
    }
    let mut trailing = bytes;
    trailing.push(wire::TAG_NULL);
    assert!(
        wire::decode::<V>(Some(&trailing), "value")
            .unwrap_err()
            .contains("trailing")
    );
    let mut nested = Vec::new();
    for _ in 0..128 {
        nested.push(wire::TAG_ARRAY);
        nested.extend_from_slice(&1u32.to_le_bytes());
    }
    nested.push(wire::TAG_NULL);
    assert!(
        wire::decode::<V>(Some(&nested), "value")
            .unwrap_err()
            .contains("nesting")
    );
    let mut padded = wire::encode_value(&V::F64(vec![1.0]));
    padded[7] = 1;
    assert!(
        wire::decode::<V>(Some(&padded), "value")
            .unwrap_err()
            .contains("padding")
    );

    // JSON storage adapters are independent of the binary codec and never
    // substitute a JSON-shaped decoder for FromWire.
    let stored = serde_json::json!({
        "name": "stored", "items": [true, null],
        "tick": 600, "signed": -19, "fraction": 1.25,
        "u32": 4294967295u64, "safe": 9007199254740991u64,
        "large": 9223372036854775808u64, "min": i64::MIN
    });
    assert_eq!(
        serde_json::to_value(V::from(stored.clone())).unwrap(),
        stored
    );
    for (tag, value, json) in [
        (
            wire::TAG_VEC2,
            V::Vector2(glam::Vec2::new(1.0, 2.0)),
            serde_json::json!({"x": 1.0, "y": 2.0}),
        ),
        (
            wire::TAG_VEC3,
            V::Vector3(glam::Vec3::new(1.0, 2.0, 3.0)),
            serde_json::json!({"x": 1.0, "y": 2.0, "z": 3.0}),
        ),
        (
            wire::TAG_VEC4,
            V::Quaternion(glam::Quat::IDENTITY),
            serde_json::json!({"x": 0.0, "y": 0.0, "z": 0.0, "w": 1.0}),
        ),
    ] {
        let bytes = wire::encode_value(&value);
        assert_eq!(bytes[0], tag);
        assert_eq!(wire::decode::<V>(Some(&bytes), "math").unwrap(), value);
        assert_eq!(serde_json::to_value(&value).unwrap(), json);
        assert_eq!(
            V::from(serde_json::to_value(V::from(json.clone())).unwrap()),
            V::from(json)
        );
    }
    let special = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0];
    let bytes = wire::encode_value(&V::Quaternion(glam::Quat::from_array(special)));
    let V::Quaternion(decoded) = wire::decode::<V>(Some(&bytes), "math").unwrap() else {
        panic!("compact quaternion variant lost")
    };
    for (actual, expected) in decoded.to_array().iter().zip(special) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }

    // A descriptor's typed writer must also be readable as open data when
    // the ABI checks field presence, including compact quaternion tags.
    let desc = wire::SpawnDesc {
        position: glam::Vec3::new(1.0, 2.0, 3.0),
        ..Default::default()
    };
    let bytes = wire::encode_value(&desc);
    let V::Object(fields) = wire::decode::<V>(Some(&bytes), "desc").unwrap() else {
        panic!("descriptor object lost")
    };
    assert_eq!(fields.get("position"), Some(&V::Vector3(desc.position)));
    assert_eq!(
        fields.get("quaternion"),
        Some(&V::Quaternion(desc.quaternion))
    );
    assert_eq!(fields.get("scale"), Some(&V::Vector3(desc.scale)));
    assert_eq!(wire::encode_result::<()>(Ok(())), [wire::TAG_OK_VOID]);

    use wire::ToJson;
    assert_eq!(
        (-0.0f64).to_json().as_f64().unwrap().to_bits(),
        (-0.0f64).to_bits()
    );
    for number in [18446744073709551616.0f64, -18446744073709551616.0] {
        assert!(number.to_json().is_f64());
        assert_eq!(number.to_json().as_f64(), Some(number));
    }
}

#[test]
fn lifecycle_optional_nullable_outputs_preserve_absence_null_and_value() {
    use wire::{
        EngineCursorImage, EngineFrameAnswer, EngineTextTarget, FromWire, ToJson, WireReader,
    };

    for (text, cursor_image) in [
        (None, None),
        (Some(None), Some(None)),
        (
            Some(Some(EngineTextTarget {
                path: "input".into(),
                ..Default::default()
            })),
            Some(Some(EngineCursorImage {
                width: 2,
                height: 3,
                rgba: "pixels".into(),
                hotspot: [1, 2],
            })),
        ),
    ] {
        let answer = EngineFrameAnswer {
            ok: true,
            text,
            cursor_image,
            ..Default::default()
        };
        let bytes = wire::encode_value(&answer);
        let decoded: EngineFrameAnswer = wire::decode(Some(&bytes), "frame").unwrap();
        assert_eq!(decoded, answer);
        let raw: V = wire::decode(Some(&bytes), "frame").unwrap();
        let V::Object(fields) = &raw else {
            panic!("frame object lost")
        };
        for (key, present, null) in [
            ("text", answer.text.is_some(), answer.text == Some(None)),
            (
                "cursorImage",
                answer.cursor_image.is_some(),
                answer.cursor_image == Some(None),
            ),
        ] {
            assert_eq!(fields.contains_key(key), present);
            assert_eq!(fields.get(key) == Some(&V::Null), null);
        }
        assert_eq!(raw, V::from(answer.to_json()));

        // Partial reads preserve unchanged fields but explicit null clears
        // an existing value without erasing the fact that the key was sent.
        let base = EngineFrameAnswer {
            text: Some(Some(EngineTextTarget::default())),
            cursor_image: Some(Some(EngineCursorImage::default())),
            ..Default::default()
        };
        let mut reader = WireReader::new(&bytes);
        let patched = EngineFrameAnswer::from_wire_over(&mut reader, base.clone()).unwrap();
        assert_eq!(patched.text, answer.text.or(base.text));
        assert_eq!(
            patched.cursor_image,
            answer.cursor_image.or(base.cursor_image)
        );
    }

    let invalid = V::Object([("text".into(), V::Bool(true))].into());
    let bytes = wire::encode_value(&invalid);
    assert!(
        wire::decode::<EngineFrameAnswer>(Some(&bytes), "frame")
            .unwrap_err()
            .contains("frame.text")
    );
}

/// A desc's default for a nested desc names the fields that differ: the rest
/// stay the nested desc's own, and so does a field a partial value leaves out.
#[test]
fn a_nested_descs_own_default_outlasts_a_partial_value() {
    use og_api::wire::{MasonryDesc, StoneBridgeDesc};
    let own = MasonryDesc::default();
    assert!(own.relief > 0.0, "a wall's stones are weathered");
    let read = |masonry: Option<V>| -> MasonryDesc {
        let desc = V::Object(masonry.map(|m| ("masonry".into(), m)).into_iter().collect());
        wire::decode::<StoneBridgeDesc>(Some(&wire::encode_value(&desc)), "bridge")
            .unwrap()
            .masonry
    };
    let smooth = MasonryDesc {
        relief: 0.0,
        ..own.clone()
    };
    assert_eq!(read(None), smooth);
    assert_eq!(
        read(Some(V::Object([("course".into(), V::Number(0.4))].into()))),
        MasonryDesc {
            course: 0.4,
            ..smooth.clone()
        }
    );
    assert_eq!(
        read(Some(V::Object([("relief".into(), V::Number(0.03))].into()))),
        MasonryDesc {
            relief: 0.03,
            ..smooth
        }
    );
}
