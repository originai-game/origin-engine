import { expect, test } from "bun:test";
import { og } from "@origingame/engine";
import {
  decodeField,
  encodeField,
  decodeComponentField,
  encodeComponentField,
} from "../src/runtime/record-bytes.ts";
import type { PackedLayoutField } from "../types/index.d.ts";

function field(kind: string, size: number, extra: Partial<PackedLayoutField> = {}): PackedLayoutField {
  return { name: "f", kind, offset: 0, size, ...extra } as PackedLayoutField;
}

test("fitText stops at a field's byte boundary without splitting a scalar or accepting NUL", () => {
  expect(og.fitText("禾🌾x", 6)).toBe("禾");
  expect(og.fitText("禾🌾x", 7)).toBe("禾🌾");
  expect(og.fitText("a\0b", 3)).toBe("a");
  expect(og.fitText("\uFEFFx", 3)).toBe("\uFEFF");
  expect(og.fitText("abc🌾", 4)).toBe("abc");
});

test("record-bytes: Color and Quaternion preserve consistent lane values across resource and component codecs", () => {
  const colorF = field("Color", 12);
  const resBuf = new Uint8Array(12);
  const compBuf = new Uint8Array(12);
  const resView = new DataView(resBuf.buffer);
  const compView = new DataView(compBuf.buffer);

  encodeField(resView, resBuf, colorF, { r: 0.25, g: 0.5, b: 0.75 });
  expect(encodeComponentField(compView, compBuf, colorF, { r: 0.25, g: 0.5, b: 0.75 })).toBeTrue();
  expect(compBuf).toEqual(resBuf);
  expect(decodeField(resView, resBuf, colorF)).toEqual({ r: 0.25, g: 0.5, b: 0.75 });
  expect(decodeComponentField(compView, compBuf, colorF)).toEqual({ r: 0.25, g: 0.5, b: 0.75 });
});

test("record-bytes: ease field is handled explicitly rather than silently decoding to {}", () => {
  const easeF = field("ease", 20);
  const buf = new Uint8Array(20);
  const view = new DataView(buf.buffer);
  // Both codecs must explicitly defer ease (return undefined / false) or handle it cleanly without returning {}.
  expect(decodeField(view, buf, easeF)).toBeUndefined();
  expect(decodeComponentField(view, buf, easeF)).toBeUndefined();
  expect(encodeComponentField(view, buf, easeF, "easeInOut")).toBeFalse();
  expect(() => encodeField(view, buf, easeF, "easeInOut")).toThrow(/ease/i);
});

test("record-bytes: round-trip parity for scalars, bool, handle, enum, str, vectors, Matrix4, and list", () => {
  const cases: Array<[PackedLayoutField, unknown]> = [
    [field("f32", 4), 1.5],
    [field("f64", 8), 3.125],
    [field("u32", 4), 42],
    [field("i32", 4), -17],
    [field("bool", 1), true],
    [field("handle", 8), 4294967297],
    [field("enum", 4, { variants: ["idle", "run", "jump"] }), "run"],
    [field("str", 16), "hello"],
    [field("Vector2", 8), { x: 1, y: -2 }],
    [field("Vector3", 12), { x: 1, y: 2, z: 3 }],
    [field("Quaternion", 16), { x: 0, y: 0, z: 0, w: 1 }],
    [field("Matrix4", 64), { elements: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] }],
    [field("list", 20, { element: "u32", capacity: 4 }), [10, 20, 30]],
  ];
  for (const [f, val] of cases) {
    const b1 = new Uint8Array(f.size);
    const b2 = new Uint8Array(f.size);
    const v1 = new DataView(b1.buffer);
    const v2 = new DataView(b2.buffer);
    encodeField(v1, b1, f, val);
    expect(encodeComponentField(v2, b2, f, val)).toBeTrue();
    expect(b2).toEqual(b1);
    expect(decodeField(v1, b1, f)).toEqual(val);
    expect(decodeComponentField(v2, b2, f)).toEqual(val);
  }
});
