// Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate.
use og_api::wire::{self, FromWire, WireReader};

pub const FUNCTIONS: &[&str] = &[
    "noise",
    "noiseGrad",
    "curlNoise",
    "worley",
    "noiseGrid",
    "poissonDisk",
    "place",
    "bsp",
    "wfc",
    "caves",
    "roomGraph",
    "wfcOverlap",
    "heightmap",
    "terrainTile",
    "terrainVolume",
    "splineConform",
    "splineAlong",
    "splineRibbon",
    "building",
    "modular",
    "plant",
    "fracture",
];

pub const MODULE_SOURCE: &str = "\nconst invoke = globalThis.__procgen;\nconst LE = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;\nlet buf = new Uint8Array(4096), dv = new DataView(buf.buffer), pos = 0;\n// One growing buffer per module. A large typed array grows it to exactly\n// what it needs (doubling would overshoot the cook's memory limit at\n// 4097² heights), and encodeArgs drops a large buffer once it is sent.\nfunction grow(n) {\n  if (pos + n <= buf.length) return;\n  const next = new Uint8Array(Math.max(buf.length * 2, pos + n));\n  next.set(buf.subarray(0, pos));\n  buf = next;\n  dv = new DataView(buf.buffer);\n}\nfunction utf8Encode(s) {\n  const out = [];\n  for (let i = 0; i < s.length; i++) {\n    let c = s.charCodeAt(i);\n    if (c < 0x80) out.push(c);\n    else if (c < 0x800) out.push(0xc0 | (c >> 6), 0x80 | (c & 0x3f));\n    else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length) {\n      const c2 = s.charCodeAt(++i);\n      const cp = 0x10000 + ((c - 0xd800) << 10) + (c2 - 0xdc00);\n      out.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));\n    } else out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 0x3f), 0x80 | (c & 0x3f));\n  }\n  return out;\n}\nfunction utf8Decode(b, start, len) {\n  let s = '', i = start, end = start + len;\n  while (i < end) {\n    const c = b[i++];\n    if (c < 0x80) s += String.fromCharCode(c);\n    else if (c < 0xe0) s += String.fromCharCode(((c & 0x1f) << 6) | (b[i++] & 0x3f));\n    else if (c < 0xf0) s += String.fromCharCode(((c & 0x0f) << 12) | ((b[i++] & 0x3f) << 6) | (b[i++] & 0x3f));\n    else {\n      const cp = (((c & 0x07) << 18) | ((b[i++] & 0x3f) << 12) | ((b[i++] & 0x3f) << 6) | (b[i++] & 0x3f)) - 0x10000;\n      s += String.fromCharCode(0xd800 + (cp >> 10), 0xdc00 + (cp & 0x3ff));\n    }\n  }\n  return s;\n}\n// Each distinct string's length prefix and UTF-8 bytes, encoded once:\n// descriptor keys repeat on every call.\nconst strBytes = new Map();\nfunction writeStrRaw(s) {\n  let b = strBytes.get(s);\n  if (b === undefined) {\n    const u = utf8Encode(s);\n    b = new Uint8Array(4 + u.length);\n    new DataView(b.buffer).setUint32(0, u.length, true);\n    b.set(u, 4);\n    if (strBytes.size < 4096) strBytes.set(s, b);\n  }\n  grow(b.length);\n  buf.set(b, pos);\n  pos += b.length;\n}\nfunction writeNum(v) {\n  if (v - v !== 0) throw new Error('non-finite generator argument');\n  if ((v | 0) === v && (v !== 0 || 1 / v > 0)) {\n    grow(5); buf[pos++] = 0x03; dv.setInt32(pos, v, true); pos += 4;\n  } else {\n    grow(9); buf[pos++] = 0x05; dv.setFloat64(pos, v, true); pos += 8;\n  }\n}\nfunction writeVal(v) {\n  if (v === null || v === undefined) { grow(1); buf[pos++] = 0x00; return; }\n  const t = typeof v;\n  if (t === 'boolean') { grow(1); buf[pos++] = v ? 0x02 : 0x01; return; }\n  if (t === 'number') { writeNum(v); return; }\n  if (t === 'string') { grow(1); buf[pos++] = 0x06; writeStrRaw(v); return; }\n  if (ArrayBuffer.isView(v)) {\n    let sub = -1, stride = 1;\n    if (v instanceof Uint8Array) { sub = 0; stride = 1; }\n    else if (v instanceof Int32Array) { sub = 1; stride = 4; }\n    else if (v instanceof Uint32Array) { sub = 2; stride = 4; }\n    else if (v instanceof Float32Array) { sub = 3; stride = 4; }\n    else if (v instanceof Float64Array) { sub = 4; stride = 8; }\n    if (sub >= 0) {\n      if (sub >= 3) {\n        // x - x is 0 exactly for finite x; NaN for NaN and the infinities.\n        let bad = 0;\n        for (let i = 0, n = v.length; i < n; i++) { const x = v[i]; bad += x - x; }\n        if (bad !== 0) throw new Error('non-finite generator argument');\n      }\n      grow(7 + stride + v.byteLength);\n      buf[pos++] = 0x09; buf[pos++] = sub;\n      dv.setUint32(pos, v.length, true); pos += 4;\n      const pad = (stride - ((pos + 1) % stride)) % stride;\n      buf[pos++] = pad; buf.fill(0, pos, pos + pad); pos += pad;\n      if (LE || stride === 1) {\n        buf.set(new Uint8Array(v.buffer, v.byteOffset, v.byteLength), pos);\n        pos += v.byteLength;\n      } else {\n        for (let i = 0; i < v.length; i++) {\n          if (sub === 1) dv.setInt32(pos, v[i], true);\n          else if (sub === 2) dv.setUint32(pos, v[i], true);\n          else if (sub === 3) dv.setFloat32(pos, v[i], true);\n          else dv.setFloat64(pos, v[i], true);\n          pos += stride;\n        }\n      }\n      return;\n    }\n  }\n  if (Array.isArray(v)) {\n    grow(5); buf[pos++] = 0x07; dv.setUint32(pos, v.length, true); pos += 4;\n    for (let i = 0; i < v.length; i++) { const e = v[i]; if (typeof e === 'number') writeNum(e); else writeVal(e); }\n    return;\n  }\n  grow(5); buf[pos++] = 0x08;\n  const at = pos, keys = Object.keys(v);\n  let count = 0;\n  pos += 4;\n  for (let i = 0; i < keys.length; i++) {\n    const k = keys[i], val = v[k];\n    if (val === undefined) continue;\n    writeStrRaw(k);\n    if (typeof val === 'number') writeNum(val); else writeVal(val);\n    count++;\n  }\n  dv.setUint32(at, count, true);\n}\n// A view of the module's buffer, read synchronously by the host before any\n// JS runs again.\nfunction encodeArgs(args) {\n  pos = 0;\n  writeVal(args);\n  const out = buf.subarray(0, pos);\n  if (buf.length > 1 << 20) { buf = new Uint8Array(4096); dv = new DataView(buf.buffer); }\n  return out;\n}\nlet rp = null, rv = null, at = 0;\nfunction readStr() {\n  const len = rv.getUint32(at, true); at += 4;\n  const s = utf8Decode(rp, at, len); at += len;\n  return s;\n}\nfunction readVal() {\n  const p = rp, view = rv, tag = p[at++];\n  switch (tag) {\n    case 0x00: return null;\n    case 0x01: return false;\n    case 0x02: return true;\n    case 0x03: { const v = view.getInt32(at, true); at += 4; return v; }\n    case 0x04: { const v = view.getUint32(at, true); at += 4; return v; }\n    case 0x05: { const v = view.getFloat64(at, true); at += 8; return v; }\n    case 0x06: return readStr();\n    case 0x07: {\n      const n = view.getUint32(at, true); at += 4;\n      const arr = new Array(n);\n      for (let i = 0; i < n; i++) arr[i] = readVal();\n      return arr;\n    }\n    case 0x08: {\n      const n = view.getUint32(at, true); at += 4;\n      const obj = {};\n      for (let i = 0; i < n; i++) { const k = readStr(); obj[k] = readVal(); }\n      return obj;\n    }\n    case 0x09: {\n      const sub = p[at++];\n      const n = view.getUint32(at, true); at += 4;\n      const stride = sub === 0 ? 1 : sub === 4 ? 8 : 4;\n      at += 1 + p[at];\n      const byteLen = n * stride;\n      const absOff = p.byteOffset + at;\n      at += byteLen;\n      if (sub === 0) return new Uint8Array(p.buffer, absOff, n);\n      if (LE && absOff % stride === 0) {\n        if (sub === 1) return new Int32Array(p.buffer, absOff, n);\n        if (sub === 2) return new Uint32Array(p.buffer, absOff, n);\n        if (sub === 3) return new Float32Array(p.buffer, absOff, n);\n        return new Float64Array(p.buffer, absOff, n);\n      }\n      const copy = p.slice(at - byteLen, at);\n      if (sub === 1) return new Int32Array(copy.buffer, 0, n);\n      if (sub === 2) return new Uint32Array(copy.buffer, 0, n);\n      if (sub === 3) return new Float32Array(copy.buffer, 0, n);\n      return new Float64Array(copy.buffer, 0, n);\n    }\n    case 0x0a: return { ok: true };\n    case 0x0b: return { ok: true, value: readVal() };\n    case 0x0c: return { ok: false, reason: readStr() };\n    case 0x0d: { const v = view.getFloat32(at, true); at += 4; return v; }\n    case 0x0e: { const x = view.getFloat32(at, true), y = view.getFloat32(at + 4, true); at += 8; return { x, y }; }\n    case 0x0f: { const x = view.getFloat32(at, true), y = view.getFloat32(at + 4, true), z = view.getFloat32(at + 8, true); at += 12; return { x, y, z }; }\n    case 0x10: { const x = view.getFloat32(at, true), y = view.getFloat32(at + 4, true), z = view.getFloat32(at + 8, true), w = view.getFloat32(at + 12, true); at += 16; return { x, y, z, w }; }\n    default: throw new Error('unknown wire tag ' + tag);\n  }\n}\nfunction decodePacket(p) {\n  rp = p; rv = new DataView(p.buffer, p.byteOffset, p.byteLength); at = 0;\n  const v = readVal();\n  rp = null; rv = null;\n  return v;\n}\nexport const procgen = Object.freeze(Object.fromEntries([\"noise\",\"noiseGrad\",\"curlNoise\",\"worley\",\"noiseGrid\",\"poissonDisk\",\"place\",\"bsp\",\"wfc\",\"caves\",\"roomGraph\",\"wfcOverlap\",\"heightmap\",\"terrainTile\",\"terrainVolume\",\"splineConform\",\"splineAlong\",\"splineRibbon\",\"building\",\"modular\",\"plant\",\"fracture\"].map(name => [name, (...args) => decodePacket(invoke(name, encodeArgs(args)))])));\n";

pub fn invoke(name: &str, args_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut r = WireReader::new(args_bytes);
    let arg_count = r.read_array_len()?;
    let mut slices = Vec::with_capacity(arg_count);
    for _ in 0..arg_count {
        let start = r.pos();
        r.skip_value()?;
        slices.push(&args_bytes[start..r.pos()]);
    }
    Ok(match name {
        "noise" => {
            let a0 = slices.first().copied().unwrap_or(&[]);
            let a1 = { let mut r = WireReader::new(slices.get(1).copied().ok_or("og.procgen.noise.x: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("x: {e}"))? };
            let a2 = { let mut r = WireReader::new(slices.get(2).copied().ok_or("og.procgen.noise.y: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("y: {e}"))? };
            let a3 = { let mut r = WireReader::new(slices.get(3).copied().ok_or("og.procgen.noise.z: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("z: {e}"))? };
            wire::encode_result(crate::og_procgen_noise(a0, a1, a2, a3))
        }
        "noiseGrad" => {
            let a0 = slices.first().copied().unwrap_or(&[]);
            let a1 = { let mut r = WireReader::new(slices.get(1).copied().ok_or("og.procgen.noiseGrad.x: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("x: {e}"))? };
            let a2 = { let mut r = WireReader::new(slices.get(2).copied().ok_or("og.procgen.noiseGrad.y: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("y: {e}"))? };
            let a3 = { let mut r = WireReader::new(slices.get(3).copied().ok_or("og.procgen.noiseGrad.z: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("z: {e}"))? };
            wire::encode_result(crate::og_procgen_noise_grad(a0, a1, a2, a3))
        }
        "curlNoise" => {
            let a0 = slices.first().copied().unwrap_or(&[]);
            let a1 = { let mut r = WireReader::new(slices.get(1).copied().ok_or("og.procgen.curlNoise.x: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("x: {e}"))? };
            let a2 = { let mut r = WireReader::new(slices.get(2).copied().ok_or("og.procgen.curlNoise.y: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("y: {e}"))? };
            let a3 = { let mut r = WireReader::new(slices.get(3).copied().ok_or("og.procgen.curlNoise.z: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("z: {e}"))? };
            wire::encode_result(crate::og_procgen_curl_noise(a0, a1, a2, a3))
        }
        "worley" => {
            let a0 = { let mut r = WireReader::new(slices.first().copied().ok_or("og.procgen.worley.seed: required argument")?); <u32 as FromWire>::from_wire(&mut r).map_err(|e| format!("seed: {e}"))? };
            let a1 = { let mut r = WireReader::new(slices.get(1).copied().ok_or("og.procgen.worley.x: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("x: {e}"))? };
            let a2 = { let mut r = WireReader::new(slices.get(2).copied().ok_or("og.procgen.worley.y: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("y: {e}"))? };
            let a3 = { let mut r = WireReader::new(slices.get(3).copied().ok_or("og.procgen.worley.z: required argument")?); <f64 as FromWire>::from_wire(&mut r).map_err(|e| format!("z: {e}"))? };
            let a4 = { let mut r = WireReader::new(slices.get(4).copied().ok_or("og.procgen.worley.three_d: required argument")?); <bool as FromWire>::from_wire(&mut r).map_err(|e| format!("three_d: {e}"))? };
            let a5 = slices.get(5).copied();
            wire::encode_result(crate::og_procgen_worley(a0, a1, a2, a3, a4, a5))
        }
        "noiseGrid" => {
            let a0 = slices.first().copied();
            wire::encode_result_f32s(crate::og_procgen_noise_grid(a0))
        }
        "poissonDisk" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_poisson_disk(a0))
        }
        "place" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_place(a0))
        }
        "bsp" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_bsp(a0))
        }
        "wfc" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_wfc(a0))
        }
        "caves" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_caves(a0))
        }
        "roomGraph" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_room_graph(a0))
        }
        "wfcOverlap" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_wfc_overlap(a0))
        }
        "heightmap" => {
            let a0 = slices.first().copied();
            let a1 = slices.get(1).copied();
            let a2 = slices.get(2).copied();
            wire::encode_result(crate::og_procgen_heightmap(a0, a1, a2))
        }
        "terrainTile" => {
            let a0 = slices.first().copied().unwrap_or(&[]);
            let a1 = { let mut r = WireReader::new(slices.get(1).copied().ok_or("og.procgen.terrainTile.x: required argument")?); <u32 as FromWire>::from_wire(&mut r).map_err(|e| format!("x: {e}"))? };
            let a2 = { let mut r = WireReader::new(slices.get(2).copied().ok_or("og.procgen.terrainTile.z: required argument")?); <u32 as FromWire>::from_wire(&mut r).map_err(|e| format!("z: {e}"))? };
            let a3 = slices.get(3).copied();
            let a4 = slices.get(4).copied();
            wire::encode_result(crate::og_procgen_terrain_tile(a0, a1, a2, a3, a4))
        }
        "terrainVolume" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_terrain_volume(a0))
        }
        "splineConform" => {
            let a0 = slices.first().copied();
            let a1 = slices.get(1).copied();
            wire::encode_result(crate::og_procgen_spline_conform(a0, a1))
        }
        "splineAlong" => {
            let a0 = slices.first().copied();
            let a1 = slices.get(1).copied();
            wire::encode_result(crate::og_procgen_spline_along(a0, a1))
        }
        "splineRibbon" => {
            let a0 = slices.first().copied();
            let a1 = slices.get(1).copied();
            wire::encode_result(crate::og_procgen_spline_ribbon(a0, a1))
        }
        "building" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_building(a0))
        }
        "modular" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_modular(a0))
        }
        "plant" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_plant(a0))
        }
        "fracture" => {
            let a0 = slices.first().copied();
            wire::encode_result(crate::og_procgen_fracture(a0))
        }
        _ => return Err(format!("unknown pure generator: {name}")),
    })
}
