//! The pure generator host: the same IDL signatures as the live hosts,
//! without a world, renderer, filesystem or second parameter reader.
//! Crosses QuickJS <-> Rust using unified `OGWire` binary `Uint8Array`
//! payloads (zero JSON serialization, zero `Array.from`, zero `shapes` map).

use super::host::{Wire, signature};
use super::{GENERATED_BY, bindings};
use crate::index::Index;
use crate::json::Json;
use std::fmt::Write;

const QUICKJS_WIRE_CODEC: &str = r#"
const invoke = globalThis.__procgen;
const LE = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;
let buf = new Uint8Array(4096), dv = new DataView(buf.buffer), pos = 0;
// One growing buffer per module. A large typed array grows it to exactly
// what it needs (doubling would overshoot the cook's memory limit at
// 4097² heights), and encodeArgs drops a large buffer once it is sent.
function grow(n) {
  if (pos + n <= buf.length) return;
  const next = new Uint8Array(Math.max(buf.length * 2, pos + n));
  next.set(buf.subarray(0, pos));
  buf = next;
  dv = new DataView(buf.buffer);
}
function utf8Encode(s) {
  const out = [];
  for (let i = 0; i < s.length; i++) {
    let c = s.charCodeAt(i);
    if (c < 0x80) out.push(c);
    else if (c < 0x800) out.push(0xc0 | (c >> 6), 0x80 | (c & 0x3f));
    else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length) {
      const c2 = s.charCodeAt(++i);
      const cp = 0x10000 + ((c - 0xd800) << 10) + (c2 - 0xdc00);
      out.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
    } else out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 0x3f), 0x80 | (c & 0x3f));
  }
  return out;
}
function utf8Decode(b, start, len) {
  let s = '', i = start, end = start + len;
  while (i < end) {
    const c = b[i++];
    if (c < 0x80) s += String.fromCharCode(c);
    else if (c < 0xe0) s += String.fromCharCode(((c & 0x1f) << 6) | (b[i++] & 0x3f));
    else if (c < 0xf0) s += String.fromCharCode(((c & 0x0f) << 12) | ((b[i++] & 0x3f) << 6) | (b[i++] & 0x3f));
    else {
      const cp = (((c & 0x07) << 18) | ((b[i++] & 0x3f) << 12) | ((b[i++] & 0x3f) << 6) | (b[i++] & 0x3f)) - 0x10000;
      s += String.fromCharCode(0xd800 + (cp >> 10), 0xdc00 + (cp & 0x3ff));
    }
  }
  return s;
}
// Each distinct string's length prefix and UTF-8 bytes, encoded once:
// descriptor keys repeat on every call.
const strBytes = new Map();
function writeStrRaw(s) {
  let b = strBytes.get(s);
  if (b === undefined) {
    const u = utf8Encode(s);
    b = new Uint8Array(4 + u.length);
    new DataView(b.buffer).setUint32(0, u.length, true);
    b.set(u, 4);
    if (strBytes.size < 4096) strBytes.set(s, b);
  }
  grow(b.length);
  buf.set(b, pos);
  pos += b.length;
}
function writeNum(v) {
  if (v - v !== 0) throw new Error('non-finite generator argument');
  if ((v | 0) === v && (v !== 0 || 1 / v > 0)) {
    grow(5); buf[pos++] = 0x03; dv.setInt32(pos, v, true); pos += 4;
  } else {
    grow(9); buf[pos++] = 0x05; dv.setFloat64(pos, v, true); pos += 8;
  }
}
function writeVal(v) {
  if (v === null || v === undefined) { grow(1); buf[pos++] = 0x00; return; }
  const t = typeof v;
  if (t === 'boolean') { grow(1); buf[pos++] = v ? 0x02 : 0x01; return; }
  if (t === 'number') { writeNum(v); return; }
  if (t === 'string') { grow(1); buf[pos++] = 0x06; writeStrRaw(v); return; }
  if (ArrayBuffer.isView(v)) {
    let sub = -1, stride = 1;
    if (v instanceof Uint8Array) { sub = 0; stride = 1; }
    else if (v instanceof Int32Array) { sub = 1; stride = 4; }
    else if (v instanceof Uint32Array) { sub = 2; stride = 4; }
    else if (v instanceof Float32Array) { sub = 3; stride = 4; }
    else if (v instanceof Float64Array) { sub = 4; stride = 8; }
    if (sub >= 0) {
      if (sub >= 3) {
        // x - x is 0 exactly for finite x; NaN for NaN and the infinities.
        let bad = 0;
        for (let i = 0, n = v.length; i < n; i++) { const x = v[i]; bad += x - x; }
        if (bad !== 0) throw new Error('non-finite generator argument');
      }
      grow(7 + stride + v.byteLength);
      buf[pos++] = 0x09; buf[pos++] = sub;
      dv.setUint32(pos, v.length, true); pos += 4;
      const pad = (stride - ((pos + 1) % stride)) % stride;
      buf[pos++] = pad; buf.fill(0, pos, pos + pad); pos += pad;
      if (LE || stride === 1) {
        buf.set(new Uint8Array(v.buffer, v.byteOffset, v.byteLength), pos);
        pos += v.byteLength;
      } else {
        for (let i = 0; i < v.length; i++) {
          if (sub === 1) dv.setInt32(pos, v[i], true);
          else if (sub === 2) dv.setUint32(pos, v[i], true);
          else if (sub === 3) dv.setFloat32(pos, v[i], true);
          else dv.setFloat64(pos, v[i], true);
          pos += stride;
        }
      }
      return;
    }
  }
  if (Array.isArray(v)) {
    grow(5); buf[pos++] = 0x07; dv.setUint32(pos, v.length, true); pos += 4;
    for (let i = 0; i < v.length; i++) { const e = v[i]; if (typeof e === 'number') writeNum(e); else writeVal(e); }
    return;
  }
  grow(5); buf[pos++] = 0x08;
  const at = pos, keys = Object.keys(v);
  let count = 0;
  pos += 4;
  for (let i = 0; i < keys.length; i++) {
    const k = keys[i], val = v[k];
    if (val === undefined) continue;
    writeStrRaw(k);
    if (typeof val === 'number') writeNum(val); else writeVal(val);
    count++;
  }
  dv.setUint32(at, count, true);
}
// A view of the module's buffer, read synchronously by the host before any
// JS runs again.
function encodeArgs(args) {
  pos = 0;
  writeVal(args);
  const out = buf.subarray(0, pos);
  if (buf.length > 1 << 20) { buf = new Uint8Array(4096); dv = new DataView(buf.buffer); }
  return out;
}
let rp = null, rv = null, at = 0;
function readStr() {
  const len = rv.getUint32(at, true); at += 4;
  const s = utf8Decode(rp, at, len); at += len;
  return s;
}
function readVal() {
  const p = rp, view = rv, tag = p[at++];
  switch (tag) {
    case 0x00: return null;
    case 0x01: return false;
    case 0x02: return true;
    case 0x03: { const v = view.getInt32(at, true); at += 4; return v; }
    case 0x04: { const v = view.getUint32(at, true); at += 4; return v; }
    case 0x05: { const v = view.getFloat64(at, true); at += 8; return v; }
    case 0x06: return readStr();
    case 0x07: {
      const n = view.getUint32(at, true); at += 4;
      const arr = new Array(n);
      for (let i = 0; i < n; i++) arr[i] = readVal();
      return arr;
    }
    case 0x08: {
      const n = view.getUint32(at, true); at += 4;
      const obj = {};
      for (let i = 0; i < n; i++) { const k = readStr(); obj[k] = readVal(); }
      return obj;
    }
    case 0x09: {
      const sub = p[at++];
      const n = view.getUint32(at, true); at += 4;
      const stride = sub === 0 ? 1 : sub === 4 ? 8 : 4;
      at += 1 + p[at];
      const byteLen = n * stride;
      const absOff = p.byteOffset + at;
      at += byteLen;
      if (sub === 0) return new Uint8Array(p.buffer, absOff, n);
      if (LE && absOff % stride === 0) {
        if (sub === 1) return new Int32Array(p.buffer, absOff, n);
        if (sub === 2) return new Uint32Array(p.buffer, absOff, n);
        if (sub === 3) return new Float32Array(p.buffer, absOff, n);
        return new Float64Array(p.buffer, absOff, n);
      }
      const copy = p.slice(at - byteLen, at);
      if (sub === 1) return new Int32Array(copy.buffer, 0, n);
      if (sub === 2) return new Uint32Array(copy.buffer, 0, n);
      if (sub === 3) return new Float32Array(copy.buffer, 0, n);
      return new Float64Array(copy.buffer, 0, n);
    }
    case 0x0a: return { ok: true };
    case 0x0b: return { ok: true, value: readVal() };
    case 0x0c: return { ok: false, reason: readStr() };
    case 0x0d: { const v = view.getFloat32(at, true); at += 4; return v; }
    case 0x0e: { const x = view.getFloat32(at, true), y = view.getFloat32(at + 4, true); at += 8; return { x, y }; }
    case 0x0f: { const x = view.getFloat32(at, true), y = view.getFloat32(at + 4, true), z = view.getFloat32(at + 8, true); at += 12; return { x, y, z }; }
    case 0x10: { const x = view.getFloat32(at, true), y = view.getFloat32(at + 4, true), z = view.getFloat32(at + 8, true), w = view.getFloat32(at + 12, true); at += 16; return { x, y, z, w }; }
    default: throw new Error('unknown wire tag ' + tag);
  }
}
function decodePacket(p) {
  rp = p; rv = new DataView(p.buffer, p.byteOffset, p.byteLength); at = 0;
  const v = readVal();
  rp = null; rv = null;
  return v;
}
"#;

/// `og-generation`'s offline `OGWire` binary dispatcher and closed module exports.
pub fn rust(ix: &Index<'_>) -> String {
    let mut out = format!(
        "// {GENERATED_BY}\nuse og_api::wire::{{self, FromWire, WireReader}};\n\npub const FUNCTIONS: &[&str] = &[\n"
    );
    let all: Vec<_> = bindings(ix)
        .into_iter()
        .filter(|b| b.module.name == "procgen" && b.owner.is_none())
        // One that takes a world is a game's call, not a generator's.
        .filter(
            |b| !matches!(signature(ix, b).0.first(), Some(p) if matches!(p.wire, Wire::Object)),
        )
        .collect();
    for b in &all {
        let _ = writeln!(out, "    {:?},", b.name);
    }
    let names = Json::Arr(all.iter().map(|b| Json::str(b.name)).collect());
    let source = format!(
        "{QUICKJS_WIRE_CODEC}export const procgen = Object.freeze(Object.fromEntries({}.map(name => [name, (...args) => decodePacket(invoke(name, encodeArgs(args)))])));\n",
        names.compact()
    );
    let _ = writeln!(out, "];\n\npub const MODULE_SOURCE: &str = {source:?};");
    out.push_str(
        "\npub fn invoke(name: &str, args_bytes: &[u8]) -> Result<Vec<u8>, String> {\n\
         \x20   let mut r = WireReader::new(args_bytes);\n\
         \x20   let arg_count = r.read_array_len()?;\n\
         \x20   let mut slices = Vec::with_capacity(arg_count);\n\
         \x20   for _ in 0..arg_count {\n\
         \x20       let start = r.pos();\n\
         \x20       r.skip_value()?;\n\
         \x20       slices.push(&args_bytes[start..r.pos()]);\n\
         \x20   }\n\
         \x20   Ok(match name {\n",
    );
    for b in &all {
        let (params, _) = signature(ix, b);
        let f = b.function.expect("pure module function");
        let _ = writeln!(out, "        {:?} => {{", b.name);
        let mut names = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let name = format!("a{i}");
            let get = if i == 0 {
                "slices.first().copied()".to_string()
            } else {
                format!("slices.get({i}).copied()")
            };
            let required = format!(
                "{get}.ok_or({:?})?",
                format!("{}.{}: required argument", b.path, p.name)
            );
            let expression = match (p.wire, p.optional) {
                (Wire::Binary, true) => get,
                (Wire::Binary, false) => format!("{get}.unwrap_or(&[])"),
                (w @ (Wire::Bool | Wire::I32 | Wire::U32 | Wire::F64 | Wire::Text), optional) => {
                    let ty = match w {
                        Wire::Bool => "bool",
                        Wire::I32 => "i32",
                        Wire::U32 => "u32",
                        Wire::F64 => "f64",
                        _ => "String",
                    };
                    let read = |ty: &str, bytes: &str| {
                        format!(
                            "{{ let mut r = WireReader::new({bytes}); <{ty} as FromWire>::from_wire(&mut r).map_err(|e| format!(\"{}: {{e}}\"))? }}",
                            p.name
                        )
                    };
                    if optional {
                        let some = read(&format!("Option<{ty}>"), "b");
                        format!("match {get} {{ Some(b) => {some}, None => None }}")
                    } else {
                        read(ty, &required)
                    }
                }
                _ => panic!("{} is not a pure binary-callable signature", b.path),
            };
            let _ = writeln!(out, "            let {name} = {expression};");
            names.push(name);
        }
        let call = format!("crate::{}({})", b.symbol, names.join(", "));
        if f.returns.name() == "Result" {
            let inner = f.returns.args().first().map(|t| t.name()).unwrap_or("");
            match inner {
                "Float32Array" => {
                    let _ = writeln!(out, "            wire::encode_result_f32s({call})");
                }
                "Uint8Array" | "Bytes" => {
                    let _ = writeln!(out, "            wire::encode_result_bytes({call})");
                }
                "Uint32Array" => {
                    let _ = writeln!(out, "            wire::encode_result_u32s({call})");
                }
                _ => {
                    let _ = writeln!(out, "            wire::encode_result({call})");
                }
            }
        } else {
            let _ = writeln!(out, "            wire::encode_value(&{call})");
        }
        out.push_str("        }\n");
    }
    out.push_str(
        "        _ => return Err(format!(\"unknown pure generator: {name}\")),\n    })\n}\n",
    );
    out
}
