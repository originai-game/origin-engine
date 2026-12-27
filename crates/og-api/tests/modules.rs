//! The engine modules' records are the IDL's: a world registers the IDL's
//! layout first and og-physics and og-audio adopt it only when the name, the
//! field order, the names, the storage types and an enum's variants agree
//! (og-ecs refuses the engine otherwise).

use og_api::host::{RECORDS, RecordDecl};
use og_core::reflect::{FieldSchema, FieldType, Reflect, Schema};

/// The IDL's current fields. Engine saves carry strict layouts.
fn idl_schema(decl: &RecordDecl) -> Schema {
    Schema {
        name: decl.schema.to_string(),
        doc: String::new(),
        fields: decl
            .fields
            .iter()
            .map(|f| {
                let ty = if !f.variants.is_empty() {
                    FieldType::Enum
                } else {
                    match f.column {
                        "f32" => FieldType::F32,
                        "f64" => FieldType::F64,
                        "u32" => FieldType::U32,
                        "i32" => FieldType::I32,
                        "bool" => FieldType::Bool,
                        "Vector2" => FieldType::Vec2,
                        "Vector3" | "Color" => FieldType::Vec3,
                        "Quaternion" => FieldType::Quat,
                        "Matrix4" => FieldType::Mat4,
                        "Entity" | "Geometry" | "Material" | "Asset" | "Sound"
                        | "SkeletonAsset" | "ClipAsset" | "GraphAsset" | "CrowdMakeup"
                        | "FlipbookSheet" | "Tween" | "VfxAsset" | "TilemapAsset" | "Rig2D"
                        | "InstanceSet" => FieldType::U64,
                        // Event text: og-anim's marker names and bone names are str64.
                        "String" | "str" => FieldType::Str(64),
                        other => panic!(
                            "{}.{}: column {other} has no storage type here",
                            decl.schema, f.name
                        ),
                    }
                };
                // A list column's `column` is its element's kind.
                let ty = if f.list > 0 {
                    FieldType::list(ty.scalar(), f.list as usize).expect("a list of numbers")
                } else {
                    ty
                };
                let mut s = FieldSchema::new(f.name, ty);
                s.variants = f.variants.iter().map(|v| v.to_string()).collect();
                s
            })
            .collect(),
    }
}

fn check<T: Reflect>(failures: &mut Vec<String>) {
    let module = T::schema();
    let Some(decl) = RECORDS.iter().find(|r| r.schema == module.name) else {
        failures.push(format!(
            "{} is not declared in api/<module>.rs",
            module.name
        ));
        return;
    };
    for native in &module.fields {
        let Some(idl) = decl.fields.iter().find(|f| f.name == native.name) else {
            continue;
        };
        if let Some(default) = &native.default {
            let json: serde_json::Value =
                serde_json::from_str(idl.default).expect("IDL default JSON");
            let value: Vec<f64> = match json {
                serde_json::Value::Number(n) => vec![n.as_f64().unwrap()],
                serde_json::Value::Bool(b) => vec![f64::from(b)],
                serde_json::Value::String(s) => vec![
                    idl.variants
                        .iter()
                        .position(|v| *v == s)
                        .expect("enum variant") as f64,
                ],
                serde_json::Value::Object(m) => {
                    let keys: &[&str] = match native.ty {
                        FieldType::Quat => &["x", "y", "z", "w"],
                        FieldType::Vec2 => &["x", "y"],
                        _ if idl.column == "Color" => &["r", "g", "b"],
                        _ => &["x", "y", "z"],
                    };
                    keys.iter().map(|k| m[*k].as_f64().unwrap()).collect()
                }
                serde_json::Value::Array(a) => a.iter().map(|v| v.as_f64().unwrap()).collect(),
                _ => continue,
            };
            if *default != value {
                failures.push(format!(
                    "{}.{} default: Reflection {default:?}, IDL {value:?}",
                    module.name, native.name
                ));
            }
        }
        if let Some(unit) = &native.unit {
            // Reflection uses SI symbols; the IDL names units from its table.
            let unit = match unit.as_str() {
                "1/s" => "perSecond",
                "kg/m3" => "kgPerM3",
                "m/s" => "mps",
                "m/s2" => "mps2",
                "rad/s" => "radps",
                "N*s" => "newtonSecond",
                "N" => "newton",
                "N*m" => "newtonMetre",
                other => other,
            };
            if unit != idl.unit {
                failures.push(format!(
                    "{}.{} unit: Reflection {unit:?}, IDL {:?}",
                    module.name, native.name, idl.unit
                ));
            }
        }
    }
    let idl = idl_schema(decl);
    if idl.layout_hash() != module.layout_hash() {
        let show = |s: &Schema| {
            s.fields
                .iter()
                .map(|f| format!("{} {}{:?}", f.name, f.ty.name(), f.variants))
                .collect::<Vec<_>>()
                .join(", ")
        };
        failures.push(format!(
            "{}: api/<module>.rs has fields [{}], the module registers [{}]",
            module.name,
            show(&idl),
            show(&module)
        ));
    }
}

#[test]
fn physics_audio_animation_and_input_records_have_the_idl_layouts() {
    let mut failures = Vec::new();
    check::<og_physics::Transform>(&mut failures);
    check::<og_physics::RigidBody>(&mut failures);
    check::<og_physics::Collider>(&mut failures);
    check::<og_physics::Velocity>(&mut failures);
    check::<og_physics::Physics>(&mut failures);
    check::<og_physics::CollisionStarted>(&mut failures);
    check::<og_physics::CollisionEnded>(&mut failures);
    check::<og_physics::SurfaceContact>(&mut failures);
    check::<og_physics::SurfaceContacts>(&mut failures);
    check::<og_play::response::ContactResponse>(&mut failures);
    check::<og_play::bounds::EdgeRule>(&mut failures);
    check::<og_play::bounds::EdgeEvent>(&mut failures);
    check::<og_physics::SensorEntered>(&mut failures);
    check::<og_physics::SensorExited>(&mut failures);
    check::<og_physics::Contact>(&mut failures);
    check::<og_physics::BodySlept>(&mut failures);
    check::<og_physics::BodyWoke>(&mut failures);
    check::<og_physics::Joint>(&mut failures);
    check::<og_physics::JointAxes>(&mut failures);
    check::<og_physics::JointBroken>(&mut failures);
    check::<og_physics::ContactHook>(&mut failures);
    check::<og_physics::GroundTread>(&mut failures);
    check::<og_physics::Vehicle>(&mut failures);
    check::<og_physics::VehicleWheel>(&mut failures);
    check::<og_physics::CharacterController>(&mut failures);
    check::<og_physics::SoftBody>(&mut failures);
    check::<og_physics::Garment>(&mut failures);
    check::<og_physics::Rope>(&mut failures);
    check::<og_physics::Cloth>(&mut failures);
    check::<og_physics::Buoyancy>(&mut failures);
    check::<og_physics::Fluid2D>(&mut failures);
    check::<og_physics::Fluid3D>(&mut failures);
    check::<og_physics::LocalFrame>(&mut failures);
    check::<og_audio::AudioSource>(&mut failures);
    check::<og_audio::AudioListener>(&mut failures);
    check::<og_audio::Audio>(&mut failures);
    check::<og_audio::SoundStarted>(&mut failures);
    check::<og_audio::SoundEnded>(&mut failures);
    check::<og_audio::AudioBusFx>(&mut failures);
    check::<og_audio::AudioBusNode>(&mut failures);
    check::<og_audio::AudioSnapshot>(&mut failures);
    check::<og_audio::AudioEvent>(&mut failures);
    check::<og_audio::SoundScatter>(&mut failures);
    check::<og_audio::LipSync>(&mut failures);
    check::<og_anim::Transform>(&mut failures);
    check::<og_anim::Skeleton>(&mut failures);
    check::<og_anim::AnimationPlayer>(&mut failures);
    check::<og_anim::AnimationGraph>(&mut failures);
    check::<og_anim::Blendshapes>(&mut failures);
    check::<og_anim::PoseMorph>(&mut failures);
    check::<og_anim::IkChain>(&mut failures);
    check::<og_anim::LookAt>(&mut failures);
    check::<og_anim::JointLimit>(&mut failures);
    check::<og_anim::FootLock>(&mut failures);
    check::<og_anim::Hang>(&mut failures);
    check::<og_anim::SpringBone>(&mut failures);
    check::<og_anim::SpringCollider>(&mut failures);
    check::<og_anim::MotionWarp>(&mut failures);
    check::<og_anim::Gait>(&mut failures);
    check::<og_anim::GaitLeg>(&mut failures);
    check::<og_anim::Stroke>(&mut failures);
    check::<og_anim::Fan>(&mut failures);
    check::<og_anim::AnimationEvent>(&mut failures);
    check::<og_anim::Flipbook>(&mut failures);
    check::<og_anim::FlipbookEvent>(&mut failures);
    check::<og_anim::Skeleton2D>(&mut failures);
    check::<og_anim::Skeleton2DEvent>(&mut failures);
    check::<og_anim::IkTarget2D>(&mut failures);
    check::<og_tween::TweenCompleted>(&mut failures);
    check::<og_input::Pointers>(&mut failures);
    check::<og_input::Gamepad>(&mut failures);
    check::<og_input::PointerDown>(&mut failures);
    check::<og_input::PointerUp>(&mut failures);
    check::<og_input::PointerMove>(&mut failures);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
