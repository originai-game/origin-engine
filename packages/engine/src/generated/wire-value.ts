// Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate.
import * as IO from "../runtime/wire.ts";
export function writeWireValue(w: IO.WireWriter, value: unknown, depth = 0, ancestors = new Set<object>()): void {
  if (depth >= IO.MAX_WIRE_DEPTH) throw new Error("OGWire: nesting exceeds limit");
  if (value === null || value === undefined) { w.u8(IO.TAG_NULL); return; }
  if (typeof value === "boolean") { w.u8(value ? IO.TAG_TRUE : IO.TAG_FALSE); return; }
  if (typeof value === "number") { if ((value | 0) === value && !Object.is(value, -0)) { w.u8(IO.TAG_I32); w.i32(value); } else { w.u8(IO.TAG_F64); w.f64(value); } return; }
  if (typeof value === "string") { w.u8(IO.TAG_STR); w.string(value); return; }
  if (value instanceof Uint8Array) { w.typed(value, IO.TA_U8, 1, (dv, at, n) => dv.setUint8(at, n)); return; }
  if (value instanceof Int32Array) { w.typed(value, IO.TA_I32, 4, (dv, at, n) => dv.setInt32(at, n, true)); return; }
  if (value instanceof Uint32Array) { w.typed(value, IO.TA_U32, 4, (dv, at, n) => dv.setUint32(at, n, true)); return; }
  if (value instanceof Float32Array) { w.typed(value, IO.TA_F32, 4, (dv, at, n) => dv.setFloat32(at, n, true)); return; }
  if (value instanceof Float64Array) { w.typed(value, IO.TA_F64, 8, (dv, at, n) => dv.setFloat64(at, n, true)); return; }
  if (typeof value !== "object" || value === null || ArrayBuffer.isView(value) || value instanceof ArrayBuffer) throw new Error("OGWire: unsupported value");
  if (ancestors.has(value)) throw new Error("OGWire: cyclic value");
  ancestors.add(value);
  try {
    if (Array.isArray(value)) {
      w.u8(IO.TAG_ARRAY); w.u32(value.length);
      for (const item of value) writeWireValue(w, item, depth + 1, ancestors);
      return;
    }
    if (!Array.isArray(value)) {
      const object = value as Record<string, unknown>;
      const entries = Object.keys(object).map(key => [key, object[key]] as const).filter(([, v]) => v !== undefined);
      w.u8(IO.TAG_MAP); w.u32(entries.length);
      for (const [key, v] of entries) { w.string(key); writeWireValue(w, v, depth + 1, ancestors); }
      return;
    }
    throw new Error("OGWire: unsupported value");
  } finally { ancestors.delete(value); }
}

export function readWireValue(r: IO.WireReader, depth = 0): unknown {
  if (depth >= IO.MAX_WIRE_DEPTH) throw new Error("OGWire: nesting exceeds limit");
  switch (r.u8()) {
    case IO.TAG_NULL: return null;
    case IO.TAG_FALSE: return false;
    case IO.TAG_TRUE: return true;
    case IO.TAG_I32: return r.i32();
    case IO.TAG_U32: return r.u32();
    case IO.TAG_F32: return r.f32();
    case IO.TAG_F64: return r.f64();
    case IO.TAG_STR: return r.string();
    case IO.TAG_ARRAY: {
      const n = r.count(1); const out: unknown[] = [];
      for (let i = 0; i < n; i++) out.push(readWire(r, depth + 1));
      return out;
    }
    case IO.TAG_MAP: {
      const n = r.count(5); const out: Record<string, unknown> = {};
      for (let i = 0; i < n; i++) { const key = r.string(); Object.defineProperty(out, key, { value: readWire(r, depth + 1), enumerable: true, writable: true, configurable: true }); }
      return out;
    }
    case IO.TAG_VEC2: return { x: r.f32(), y: r.f32() };
    case IO.TAG_VEC3: return { x: r.f32(), y: r.f32(), z: r.f32() };
    case IO.TAG_VEC4: return { x: r.f32(), y: r.f32(), z: r.f32(), w: r.f32() };
    case IO.TAG_TYPED_ARRAY:
      switch (r.u8()) {
        case IO.TA_U8: return r.typed(Uint8Array, 1, (dv, at) => dv.getUint8(at));
        case IO.TA_I32: return r.typed(Int32Array, 4, (dv, at) => dv.getInt32(at, true));
        case IO.TA_U32: return r.typed(Uint32Array, 4, (dv, at) => dv.getUint32(at, true));
        case IO.TA_F32: return r.typed(Float32Array, 4, (dv, at) => dv.getFloat32(at, true));
        case IO.TA_F64: return r.typed(Float64Array, 8, (dv, at) => dv.getFloat64(at, true));
        default: throw new Error("OGWire: unknown TypedArray subtag");
      }
    default: throw new Error("OGWire: unknown primitive tag");
  }
}

export function readWire(r: IO.WireReader, depth = 0): unknown {
  if (depth >= IO.MAX_WIRE_DEPTH) throw new Error("OGWire: nesting exceeds limit");
  switch (r.peek()) {
    case IO.TAG_OK_VOID: r.u8(); return { ok: true };
    case IO.TAG_OK_VALUE: r.u8(); return { ok: true, value: readWire(r, depth + 1) };
    case IO.TAG_ERR: r.u8(); return { ok: false, reason: r.string() };
    default: return readWireValue(r, depth);
  }
}
