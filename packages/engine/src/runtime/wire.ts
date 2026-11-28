// OGWire: unified little-endian binary wire codec for the Origin Engine Host
// ABI (Self::Bytes / Uint8Array). Matches crates/og-api/src/wire/codec.rs
// byte-for-byte. Replaces both JSON text serialization and the OGBP envelope
// with one direct tagged binary stream: exact IEEE-754 floats (preserving NaN,
// Infinity and 53-bit handles), zero-copy stride-aligned TypedArray views, and
// 1-byte Result<void> Ok replies.

const TAG_NULL = 0x00;
const TAG_FALSE = 0x01;
const TAG_TRUE = 0x02;
const TAG_I32 = 0x03;
const TAG_U32 = 0x04;
const TAG_F64 = 0x05;
const TAG_STR = 0x06;
const TAG_ARRAY = 0x07;
const TAG_MAP = 0x08;
const TAG_TYPED_ARRAY = 0x09;
const TAG_OK_VOID = 0x0a;
const TAG_OK_VALUE = 0x0b;
const TAG_ERR = 0x0c;
const TAG_F32 = 0x0d;
const TAG_VEC2 = 0x0e;
const TAG_VEC3 = 0x0f;
const TAG_VEC4 = 0x10;

const TA_U8 = 0;
const TA_I32 = 1;
const TA_U32 = 2;
const TA_F32 = 3;
const TA_F64 = 4;

const IS_LE = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

type TypedView = Uint8Array | Int32Array | Uint32Array | Float32Array | Float64Array;

class Writer {
  buf: Uint8Array;
  dv: DataView;
  pos = 0;

  constructor(cap = 4096) {
    this.buf = new Uint8Array(cap);
    this.dv = new DataView(this.buf.buffer);
  }

  ensure(extra: number): void {
    const need = this.pos + extra;
    if (need <= this.buf.byteLength) return;
    let cap = this.buf.byteLength;
    while (cap < need) cap *= 2;
    const next = new Uint8Array(cap);
    next.set(this.buf.subarray(0, this.pos));
    this.buf = next;
    this.dv = new DataView(this.buf.buffer);
  }

  writeStrRaw(s: string): void {
    const maxBytes = s.length * 3;
    this.ensure(4 + maxBytes);
    const lenPos = this.pos;
    this.pos += 4;
    if (s.length > 0) {
      const res = encoder.encodeInto(s, this.buf.subarray(this.pos));
      this.dv.setUint32(lenPos, res.written, true);
      this.pos += res.written;
    } else {
      this.dv.setUint32(lenPos, 0, true);
    }
  }

  writeValue(v: unknown): void {
    if (v === null || v === undefined) {
      this.ensure(1);
      this.buf[this.pos++] = TAG_NULL;
      return;
    }
    const t = typeof v;
    if (t === "boolean") {
      this.ensure(1);
      this.buf[this.pos++] = v ? TAG_TRUE : TAG_FALSE;
      return;
    }
    if (t === "number") {
      const n = v as number;
      if ((n | 0) === n && (n !== 0 || 1 / n > 0)) {
        this.ensure(5);
        this.buf[this.pos++] = TAG_I32;
        this.dv.setInt32(this.pos, n, true);
        this.pos += 4;
      } else {
        this.ensure(9);
        this.buf[this.pos++] = TAG_F64;
        this.dv.setFloat64(this.pos, n, true);
        this.pos += 8;
      }
      return;
    }
    if (t === "string") {
      this.ensure(1);
      this.buf[this.pos++] = TAG_STR;
      this.writeStrRaw(v as string);
      return;
    }
    if (t !== "object") {
      this.ensure(1);
      this.buf[this.pos++] = TAG_NULL;
      return;
    }
    if (ArrayBuffer.isView(v)) {
      let sub = -1;
      let stride = 1;
      if (v instanceof Uint8Array) { sub = TA_U8; stride = 1; }
      else if (v instanceof Int32Array) { sub = TA_I32; stride = 4; }
      else if (v instanceof Uint32Array) { sub = TA_U32; stride = 4; }
      else if (v instanceof Float32Array) { sub = TA_F32; stride = 4; }
      else if (v instanceof Float64Array) { sub = TA_F64; stride = 8; }
      if (sub >= 0) {
        const view = v as TypedView;
        this.ensure(6 + stride + view.byteLength);
        this.buf[this.pos++] = TAG_TYPED_ARRAY;
        this.buf[this.pos++] = sub;
        this.dv.setUint32(this.pos, view.length, true);
        this.pos += 4;
        if (stride > 1) {
          const rem = this.pos % stride;
          if (rem !== 0) {
            const pad = stride - rem;
            this.buf.fill(0, this.pos, this.pos + pad);
            this.pos += pad;
          }
        }
        if (IS_LE || stride === 1) {
          this.buf.set(new Uint8Array(view.buffer, view.byteOffset, view.byteLength), this.pos);
          this.pos += view.byteLength;
        } else if (sub === TA_I32) {
          for (let i = 0; i < view.length; i++) { this.dv.setInt32(this.pos, view[i]!, true); this.pos += 4; }
        } else if (sub === TA_U32) {
          for (let i = 0; i < view.length; i++) { this.dv.setUint32(this.pos, view[i]!, true); this.pos += 4; }
        } else if (sub === TA_F32) {
          for (let i = 0; i < view.length; i++) { this.dv.setFloat32(this.pos, view[i]!, true); this.pos += 4; }
        } else {
          for (let i = 0; i < view.length; i++) { this.dv.setFloat64(this.pos, view[i]!, true); this.pos += 8; }
        }
        return;
      }
    }
    if (Array.isArray(v)) {
      this.ensure(5);
      this.buf[this.pos++] = TAG_ARRAY;
      this.dv.setUint32(this.pos, v.length, true);
      this.pos += 4;
      for (let i = 0; i < v.length; i++) this.writeValue(v[i]);
      return;
    }
    const obj = v as Record<string, unknown>;
    if (typeof obj.toJSON === "function") {
      this.writeValue((obj.toJSON as () => unknown)());
      return;
    }
    const keys = Object.keys(obj);
    this.ensure(5);
    this.buf[this.pos++] = TAG_MAP;
    const countPos = this.pos;
    this.pos += 4;
    let written = 0;
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i]!;
      const val = obj[k];
      if (val === undefined) continue;
      this.writeStrRaw(k);
      this.writeValue(val);
      written++;
    }
    this.dv.setUint32(countPos, written, true);
  }
}

const sharedWriter = new Writer(4096);
let writerActive = false;

/** Encode any structured argument (including nested TypedArrays) into an OGWire packet. */
export function encodeWire(value: unknown): Uint8Array {
  if (writerActive) {
    const w = new Writer(256);
    w.writeValue(value);
    return w.buf.slice(0, w.pos);
  }
  writerActive = true;
  try {
    sharedWriter.pos = 0;
    sharedWriter.writeValue(value);
    return sharedWriter.buf.slice(0, sharedWriter.pos);
  } finally {
    writerActive = false;
  }
}

/** Encode an optional structured argument, leaving `undefined` as `undefined`. */
export const encodeWireOpt = (value: unknown): Uint8Array | undefined =>
  value === undefined ? undefined : encodeWire(value);

/** Encode a binary `Result` refusal (`{ ok: false, reason }`). */
export function encodeWireRefused(reason: string): Uint8Array {
  const w = new Writer(8 + reason.length * 3);
  w.buf[w.pos++] = TAG_ERR;
  w.writeStrRaw(reason);
  return w.buf.slice(0, w.pos);
}

function makeTypedView(packet: Uint8Array, sub: number, count: number, offset: number, byteLen: number): TypedView {
  if (sub === TA_U8) {
    return new Uint8Array(packet.buffer, packet.byteOffset + offset, count);
  }
  const stride = sub === TA_F64 ? 8 : 4;
  const absOff = packet.byteOffset + offset;
  if (IS_LE && absOff % stride === 0) {
    if (sub === TA_I32) return new Int32Array(packet.buffer, absOff, count);
    if (sub === TA_U32) return new Uint32Array(packet.buffer, absOff, count);
    if (sub === TA_F32) return new Float32Array(packet.buffer, absOff, count);
    return new Float64Array(packet.buffer, absOff, count);
  }
  if (IS_LE) {
    const copy = packet.slice(offset, offset + byteLen);
    if (sub === TA_I32) return new Int32Array(copy.buffer, 0, count);
    if (sub === TA_U32) return new Uint32Array(copy.buffer, 0, count);
    if (sub === TA_F32) return new Float32Array(copy.buffer, 0, count);
    return new Float64Array(copy.buffer, 0, count);
  }
  const dv = new DataView(packet.buffer, absOff, byteLen);
  if (sub === TA_I32) {
    const a = new Int32Array(count);
    for (let i = 0; i < count; i++) a[i] = dv.getInt32(i * 4, true);
    return a;
  }
  if (sub === TA_U32) {
    const a = new Uint32Array(count);
    for (let i = 0; i < count; i++) a[i] = dv.getUint32(i * 4, true);
    return a;
  }
  if (sub === TA_F32) {
    const a = new Float32Array(count);
    for (let i = 0; i < count; i++) a[i] = dv.getFloat32(i * 4, true);
    return a;
  }
  const a = new Float64Array(count);
  for (let i = 0; i < count; i++) a[i] = dv.getFloat64(i * 8, true);
  return a;
}

/** Decode an OGWire binary packet returned by a host binding with zero-copy TypedArray views. */
export function decodeWire<T = unknown>(packet: Uint8Array): T {
  const dv = new DataView(packet.buffer, packet.byteOffset, packet.byteLength);
  let pos = 0;
  const readStr = (): string => {
    const len = dv.getUint32(pos, true);
    pos += 4;
    const s = decoder.decode(packet.subarray(pos, pos + len));
    pos += len;
    return s;
  };
  const readVal = (): unknown => {
    const tag = packet[pos++];
    switch (tag) {
      case TAG_NULL: return null;
      case TAG_FALSE: return false;
      case TAG_TRUE: return true;
      case TAG_I32: { const v = dv.getInt32(pos, true); pos += 4; return v; }
      case TAG_U32: { const v = dv.getUint32(pos, true); pos += 4; return v; }
      case TAG_F64: { const v = dv.getFloat64(pos, true); pos += 8; return v; }
      case TAG_STR: return readStr();
      case TAG_ARRAY: {
        const n = dv.getUint32(pos, true);
        pos += 4;
        const arr = new Array<unknown>(n);
        for (let i = 0; i < n; i++) arr[i] = readVal();
        return arr;
      }
      case TAG_MAP: {
        const n = dv.getUint32(pos, true);
        pos += 4;
        const obj: Record<string, unknown> = {};
        for (let i = 0; i < n; i++) {
          const k = readStr();
          obj[k] = readVal();
        }
        return obj;
      }
      case TAG_TYPED_ARRAY: {
        const sub = packet[pos++]!;
        const n = dv.getUint32(pos, true);
        pos += 4;
        const stride = sub === TA_U8 ? 1 : sub === TA_F64 ? 8 : 4;
        if (stride > 1) {
          const rem = pos % stride;
          if (rem !== 0) pos += stride - rem;
        }
        const byteLen = n * stride;
        const start = pos;
        pos += byteLen;
        return makeTypedView(packet, sub, n, start, byteLen);
      }
      case TAG_OK_VOID: return { ok: true };
      case TAG_OK_VALUE: return { ok: true, value: readVal() };
      case TAG_ERR: return { ok: false, reason: readStr() };
      case TAG_F32: { const v = dv.getFloat32(pos, true); pos += 4; return v; }
      case TAG_VEC2: {
        const x = dv.getFloat32(pos, true);
        const y = dv.getFloat32(pos + 4, true);
        pos += 8;
        return { x, y };
      }
      case TAG_VEC3: {
        const x = dv.getFloat32(pos, true);
        const y = dv.getFloat32(pos + 4, true);
        const z = dv.getFloat32(pos + 8, true);
        pos += 12;
        return { x, y, z };
      }
      case TAG_VEC4: {
        const x = dv.getFloat32(pos, true);
        const y = dv.getFloat32(pos + 4, true);
        const z = dv.getFloat32(pos + 8, true);
        const w = dv.getFloat32(pos + 12, true);
        pos += 16;
        return { x, y, z, w };
      }
      default:
        throw new Error(`OGWire: unknown tag 0x${(tag ?? -1).toString(16)} at offset ${pos - 1}`);
    }
  };
  return readVal() as T;
}

/** Exact byte equality check for cached wire replies (frameViewport, frameTheme). */
export function wireBytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.byteLength !== b.byteLength) return false;
  for (let i = 0; i < a.byteLength; i++) if (a[i] !== b[i]) return false;
  return true;
}
