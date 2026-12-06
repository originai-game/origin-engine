//! Primitive unions are a public IDL and binary codec contract, not a JSON AST.

#[path = "../../../tests/temp.rs"]
mod temp;

const PRELUDE: &str = concat!(
    include_str!("../../og-api/api/prelude.rs"),
    r#"
/// Codec fixture.
#[og::module(core(FieldOptions, Vector2, Vector3, Quaternion))]
pub mod fixture {
    /// Options required by the declaration generator.
    pub struct FieldOptions {}
    /// Two-component math value.
    pub struct Vector2 {
        /// Horizontal component.
        pub x: f32,
        /// Vertical component.
        pub y: f32,
    }
    /// Three-component math value.
    pub struct Vector3 {
        /// Horizontal component.
        pub x: f32,
        /// Vertical component.
        pub y: f32,
        /// Depth component.
        pub z: f32,
    }
    /// Four-component math value.
    pub struct Quaternion {
        /// First vector component.
        pub x: f32,
        /// Second vector component.
        pub y: f32,
        /// Third vector component.
        pub z: f32,
        /// Scalar component.
        #[og::default(1)]
        pub w: f32,
    }
}
"#
);

#[test]
fn primitive_union_tags_are_unambiguous_and_payload_types_are_checked() {
    use og_idl::model::{Item, UnionRepr};
    let api = og_idl::parse(PRELUDE).unwrap();
    let u = api
        .modules
        .iter()
        .flat_map(|m| &m.items)
        .find_map(|i| match i {
            Item::Union(u) if u.name == "WireValue" => Some(u),
            _ => None,
        })
        .unwrap();
    assert_eq!(u.repr, UnionRepr::Primitive);
    assert_eq!(
        u.cases
            .iter()
            .find(|c| c.name == "Object")
            .unwrap()
            .payload
            .as_ref()
            .unwrap()
            .to_string(),
        "Map<WireValue>"
    );
    for (source, reason) in [
        (
            PRELUDE.replace(
                "Number(f64),",
                "Number(f64),\n/// Overlapping number tag.\nInteger(i32),",
            ),
            "ambiguous primitive union tag domain",
        ),
        (
            PRELUDE.replace(
                "Vector2(Vector2),",
                "Vector2(Vector2),\n/// Overlapping vector tag.\nPoint(Vector2),",
            ),
            "ambiguous primitive union tag domain `vec2`",
        ),
        (
            PRELUDE.replace(
                "Vector3(Vector3),",
                "Vector3(Vector3),\n/// Overlapping vector tag.\nPoint(Vector3),",
            ),
            "ambiguous primitive union tag domain `vec3`",
        ),
        (
            PRELUDE.replace(
                "Quaternion(Quaternion),",
                "Quaternion(Quaternion),\n/// Overlapping vector tag.\nRotation(Quaternion),",
            ),
            "ambiguous primitive union tag domain `vec4`",
        ),
        (PRELUDE.replace("        Null,", ""), "requires a null"),
        (
            PRELUDE.replace("Map<WireValue>", "Map<WireValue, bool>"),
            "takes 1 type argument",
        ),
        (
            PRELUDE.replace("Number(f64)", "Number(Option<f64>)"),
            "primitive union payload",
        ),
    ] {
        let errors = og_idl::parse(&source).unwrap_err();
        assert!(
            errors.iter().any(|d| d.message.contains(reason)),
            "expected {reason}: {errors:?}"
        );
    }
}

#[test]
fn generated_primitive_dispatch_preserves_natural_values_and_refuses_bad_packets() {
    let api = og_idl::parse(PRELUDE).unwrap();
    let files = og_idl::generate(&api);
    let source = |path: &str| {
        files
            .iter()
            .find(|f| f.path == path)
            .unwrap()
            .contents
            .as_str()
    };
    let rust = source("crates/og-api/src/generated/wire.rs");
    syn::parse_file(rust).unwrap();
    assert!(rust.contains("impl FromWire for WireValue"));
    assert!(rust.contains("impl ToWire for WireValue"));
    assert!(rust.contains("impl From<Value> for WireValue"));
    assert!(rust.contains("impl serde::Serialize for WireValue"));
    assert!(!rust.contains("FromJson"));
    for (tag, variant, ty) in [
        ("TAG_VEC2", "Vector2", "Vec2"),
        ("TAG_VEC3", "Vector3", "Vec3"),
        ("TAG_VEC4", "Quaternion", "Quat"),
    ] {
        assert!(rust.contains(&format!("{tag} => Self::{variant}(<{ty}>::from_wire(r)?)")));
        assert!(rust.contains(&format!("Self::{variant}(v) => v.to_wire(w)")));
    }
    let dts = source("packages/engine/types/index.d.ts");
    assert!(dts.contains("export type WireValue ="));
    assert!(dts.contains("Float64Array"));

    let root = temp::TempDir::new("primitive-wire");
    std::fs::create_dir(root.join("generated")).unwrap();
    std::fs::create_dir(root.join("runtime")).unwrap();
    std::fs::write(
        root.join("generated/wire-value.ts"),
        source("packages/engine/src/generated/wire-value.ts"),
    )
    .unwrap();
    std::fs::write(
        root.join("runtime/wire.ts"),
        include_str!("../../../packages/engine/src/runtime/wire.ts"),
    )
    .unwrap();
    std::fs::write(root.join("contract.ts"), r#"
import {strict as a} from 'node:assert';
import * as W from './runtime/wire.ts';
import {readWireValue} from './generated/wire-value.ts';
const round = (v: unknown) => W.decodeWire(W.encodeWire(v));
for (const n of [NaN, Infinity, -Infinity, -0, 0, -2147483648, 4294967295, 9007199254740991]) a(Object.is(round(n), n));
for (const C of [Uint8Array, Int32Array, Uint32Array, Float32Array, Float64Array]) {
  const v = new C([0, 1, 42]);
  const decoded = round(v);
  a(decoded instanceof C); a.deepEqual([...decoded as any], [...v]);
  const bytes = W.encodeWire(v); const unaligned = new Uint8Array(bytes.length + 1); unaligned.set(bytes, 1);
  a.deepEqual(W.decodeWire(unaligned.subarray(1)), v);
}
for (const C of [Float32Array, Float64Array]) {
  const out = round(new C([NaN, Infinity, -Infinity, -0])) as any;
  a(Number.isNaN(out[0])); a.equal(out[1], Infinity); a.equal(out[2], -Infinity); a(Object.is(out[3], -0));
}
a.deepEqual(round({nested: [null, true, 'é', {bytes: new Uint8Array([9])}]}), {nested: [null, true, 'é', {bytes: new Uint8Array([9])}]});
const proto = Object.create(null); proto.__proto__ = {safe: true};
const decoded = round(proto) as any;
a(Object.hasOwn(decoded, '__proto__')); a.equal(Object.getPrototypeOf(decoded), Object.prototype);
let deep: any = null; for (let i = 0; i < 127; i++) deep = [deep]; round(deep);
a.throws(() => round([deep]), /nesting/);
const nested = new W.WireWriter(); for (let i = 0; i < 128; i++) { nested.u8(W.TAG_ARRAY); nested.u32(1); } nested.u8(W.TAG_NULL);
a.throws(() => W.decodeWire(nested.buf.slice(0, nested.pos)), /nesting/);
const cyclic: any = []; cyclic.push(cyclic); a.throws(() => W.encodeWire(cyclic), /cyclic/);
for (const bad of [new Int16Array(1), new DataView(new ArrayBuffer(1)), 1n, Symbol('x'), () => {}]) a.throws(() => W.encodeWire(bad), /unsupported/);
const valid = W.encodeWire({nested: [1, new Float64Array([2, 3])], label: 'é'});
for (let n = 0; n < valid.length; n++) a.throws(() => W.decodeWire(valid.subarray(0, n)));
a.throws(() => W.decodeWire(new Uint8Array([...valid, 0])), /trailing/);
a.throws(() => W.decodeWire(new Uint8Array([W.TAG_ARRAY, 255, 255, 255, 255])), /count/);
a.throws(() => W.decodeWire(new Uint8Array([W.TAG_TYPED_ARRAY, 99])), /subtag/);
const padded = W.encodeWire(new Float64Array([1])); padded[7] = 1;
a.throws(() => W.decodeWire(padded), /padding/);
const invalidUtf8 = new W.WireWriter(); invalidUtf8.u8(W.TAG_STR); invalidUtf8.u32(1); invalidUtf8.u8(255);
a.throws(() => W.decodeWire(invalidUtf8.buf.slice(0, invalidUtf8.pos)));
a.deepEqual(W.decodeWire(new Uint8Array([W.TAG_OK_VOID])), {ok: true});
const result = new W.WireWriter(); result.u8(W.TAG_OK_VALUE); result.u8(W.TAG_F64); result.f64(-0);
const answer = W.decodeWire(result.buf.slice(0, result.pos)) as any; a(answer.ok); a(Object.is(answer.value, -0));
a.deepEqual(W.decodeWire(W.encodeWireRefused('refused')), {ok: false, reason: 'refused'});
for (const [tag, count] of [[W.TAG_VEC2, 2], [W.TAG_VEC3, 3], [W.TAG_VEC4, 4]]) {
  const packet = new Uint8Array(1 + count * 4); packet[0] = tag;
  const dv = new DataView(packet.buffer); for (let i = 0; i < count; i++) dv.setFloat32(1 + i * 4, i + 1, true);
  const expected = Object.fromEntries(['x', 'y', 'z', 'w'].slice(0, count).map((key, i) => [key, i + 1]));
  a.deepEqual(W.decodeWire(packet), expected);
  a.deepEqual(readWireValue(new W.WireReader(packet)), expected);
  a.deepEqual(round(expected), expected);
  const nested = new W.WireWriter(); nested.u8(W.TAG_MAP); nested.u32(1); nested.string('position');
  for (const byte of packet) nested.u8(byte);
  a.deepEqual(W.decodeWire(nested.buf.slice(0, nested.pos)), {position: expected});
  for (let end = 1; end < packet.length; end++) a.throws(() => readWireValue(new W.WireReader(packet.subarray(0, end))));
  const special = [NaN, Infinity, -Infinity, -0];
  for (let i = 0; i < count; i++) dv.setFloat32(1 + i * 4, special[i], true);
  Object.values(readWireValue(new W.WireReader(packet)) as object).forEach((v, i) => a(Object.is(v, special[i])));
}
"#).unwrap();
    let result = std::process::Command::new("bun")
        .arg("contract.ts")
        .current_dir(&root)
        .output()
        .expect("Bun runs the public TypeScript codec contract");
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
