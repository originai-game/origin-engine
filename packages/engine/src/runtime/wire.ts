// OGWire byte primitives. Value classification and recursive dispatch are generated from the IDL.
import { readWire, writeWireValue } from "../generated/wire-value.ts";

export const TAG_NULL = 0x00;
export const TAG_FALSE = 0x01;
export const TAG_TRUE = 0x02;
export const TAG_I32 = 0x03;
export const TAG_U32 = 0x04;
export const TAG_F64 = 0x05;
export const TAG_STR = 0x06;
export const TAG_ARRAY = 0x07;
export const TAG_MAP = 0x08;
export const TAG_TYPED_ARRAY = 0x09;
export const TAG_OK_VOID = 0x0a;
export const TAG_OK_VALUE = 0x0b;
export const TAG_ERR = 0x0c;
export const TAG_F32 = 0x0d;
export const TAG_VEC2 = 0x0e;
export const TAG_VEC3 = 0x0f;
export const TAG_VEC4 = 0x10;
export const TA_U8 = 0;
export const TA_I32 = 1;
export const TA_U32 = 2;
export const TA_F32 = 3;
export const TA_F64 = 4;

const IS_LE = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;
// Read from globalThis, not the DOM lib's globals: games import this module
// (through @origingame/engine) and are typechecked with lib ES2022 alone,
// which has no TextEncoder/TextDecoder.
const utf8 = globalThis as unknown as {
  TextEncoder: new () => { encode(text: string): Uint8Array };
  TextDecoder: new (label?: string, options?: { fatal?: boolean; ignoreBOM?: boolean }) => { decode(bytes: Uint8Array): string };
};
const encoder = new utf8.TextEncoder();
const decoder = new utf8.TextDecoder("utf-8", { fatal: true });
export const MAX_WIRE_DEPTH = 128;

export type TypedView = Uint8Array | Int32Array | Uint32Array | Float32Array | Float64Array;
type TypedConstructor<T extends TypedView> = {
  new(buffer: ArrayBuffer, byteOffset: number, length: number): T;
  new(length: number): T;
};

/** Little-endian byte operations only; the generated writer selects their types and order. */
export class WireWriter {
  buf: Uint8Array;
  dv: DataView;
  pos = 0;

  constructor(cap = 4096) {
    this.buf = new Uint8Array(Math.max(1, cap));
    this.dv = new DataView(this.buf.buffer);
  }

  ensure(extra: number): void {
    if (!(this.pos + extra <= this.buf.length)) this.#grow(extra);
  }
  #grow(extra: number): void {
    const need = this.pos + extra;
    if (!Number.isSafeInteger(need) || need < this.pos) throw new Error("OGWire: length overflow");
    let cap = this.buf.byteLength;
    while (cap < need) cap *= 2;
    const next = new Uint8Array(cap);
    next.set(this.buf.subarray(0, this.pos));
    this.buf = next;
    this.dv = new DataView(next.buffer);
  }

  u8(v: number): void { this.ensure(1); this.buf[this.pos++] = v; }
  u32(v: number): void {
    if (!Number.isInteger(v) || v < 0 || v > 0xffffffff) throw new Error("OGWire: count exceeds uint32");
    this.ensure(4); this.dv.setUint32(this.pos, v, true); this.pos += 4;
  }
  /** Room for a count written once its entries are (setCount). */
  count(): number { this.ensure(4); const at = this.pos; this.pos += 4; return at; }
  setCount(at: number, n: number): void { this.dv.setUint32(at, n, true); }
  i32(v: number): void { this.ensure(4); this.dv.setInt32(this.pos, v, true); this.pos += 4; }
  f64(v: number): void { this.ensure(8); this.dv.setFloat64(this.pos, v, true); this.pos += 8; }

  string(s: string): void {
    // Write short ASCII fields straight into the packet. Don't make a temporary
    // Uint8Array for each map key; keep the native encoder for long text and UTF-8.
    if (s.length <= 64) {
      const start = this.pos + 4;
      this.ensure(4 + s.length);
      let i = 0;
      for (; i < s.length; i++) {
        const c = s.charCodeAt(i);
        if (c > 0x7f) break;
        this.buf[start + i] = c;
      }
      if (i === s.length) {
        this.dv.setUint32(this.pos, i, true);
        this.pos = start + i;
        return;
      }
    }
    const bytes = encoder.encode(s);
    this.u32(bytes.length);
    this.ensure(bytes.length);
    this.buf.set(bytes, this.pos);
    this.pos += bytes.length;
  }

  typed(view: TypedView, subtag: number, stride: number, set: (dv: DataView, offset: number, value: number) => void): void {
    this.u8(TAG_TYPED_ARRAY);
    this.u8(subtag);
    this.u32(view.length);
    const pad = (stride - (this.pos + 1) % stride) % stride;
    this.u8(pad);
    this.ensure(pad + view.byteLength);
    this.buf.fill(0, this.pos, this.pos + pad);
    this.pos += pad;
    if (IS_LE || stride === 1) {
      this.buf.set(new Uint8Array(view.buffer, view.byteOffset, view.byteLength), this.pos);
      this.pos += view.byteLength;
    } else {
      for (let i = 0; i < view.length; i++) { set(this.dv, this.pos, view[i]!); this.pos += stride; }
    }
  }
}

// Consecutive host replies repeat the same short field names. Retain only
// decoded ASCII keys, never a view into a reply or its backing buffer.
const fieldNames = new Array<string | undefined>(256);

/** Bounds-checked primitives over a packet, including unaligned typed-array slices. */
export class WireReader {
  readonly dv: DataView;
  readonly packet: Uint8Array;
  pos = 0;
  constructor(packet: Uint8Array) {
    this.packet = packet;
    this.dv = new DataView(packet.buffer, packet.byteOffset, packet.byteLength);
  }
  take(n: number): number {
    const start = this.pos;
    if (!Number.isSafeInteger(n) || n < 0 || n > this.packet.length - start) throw new Error("OGWire: truncated payload");
    this.pos += n;
    return start;
  }
  peek(): number {
    if (this.pos >= this.packet.length) throw new Error("OGWire: unexpected end of payload");
    return this.packet[this.pos]!;
  }
  u8(): number { return this.packet[this.take(1)]!; }
  u32(): number { return this.dv.getUint32(this.take(4), true); }
  i32(): number { return this.dv.getInt32(this.take(4), true); }
  f32(): number { return this.dv.getFloat32(this.take(4), true); }
  f64(): number { return this.dv.getFloat64(this.take(8), true); }
  string(field = false): string {
    const n = this.u32();
    const at = this.take(n);
    if (n === 0) return "";
    if (n <= 64) {
      const p = this.packet;
      const slot = (n * 31 + p[at]! * 17 + p[at + n - 1]!) & 255;
      const cached = field ? fieldNames[slot] : undefined;
      if (cached?.length === n) {
        let i = 0;
        while (i < n && cached.charCodeAt(i) === p[at + i]) i++;
        if (i === n) return cached;
      }
      let ascii = true;
      for (let i = at, end = at + n; i < end; i++) {
        if (p[i]! >= 0x80) { ascii = false; break; }
      }
      if (ascii) {
        let s = "";
        for (let i = at, end = at + n; i < end; i++) s += String.fromCharCode(p[i]!);
        if (field) fieldNames[slot] = s;
        return s;
      }
    }
    return decoder.decode(this.packet.subarray(at, at + n));
  }
  count(minBytes: number): number {
    const n = this.u32();
    if (n > Math.floor((this.packet.length - this.pos) / minBytes)) throw new Error("OGWire: count exceeds remaining payload");
    return n;
  }
  typed<T extends TypedView>(ctor: TypedConstructor<T>, stride: number, get: (dv: DataView, offset: number) => number): T {
    const count = this.u32();
    const pad = this.u8();
    if (pad >= stride) throw new Error("OGWire: invalid TypedArray padding");
    const padding = this.take(pad);
    for (let i = 0; i < pad; i++) if (this.packet[padding + i] !== 0) throw new Error("OGWire: nonzero TypedArray padding");
    const bytes = count * stride;
    const at = this.take(bytes);
    const abs = this.packet.byteOffset + at;
    if (IS_LE && abs % stride === 0) return new ctor(this.packet.buffer as ArrayBuffer, abs, count);
    if (IS_LE) {
      const copy = this.packet.slice(at, at + bytes);
      return new ctor(copy.buffer, 0, count);
    }
    const out = new ctor(count);
    for (let i = 0; i < count; i++) out[i] = get(this.dv, at + i * stride);
    return out;
  }
  finish(): void {
    if (this.pos !== this.packet.length) throw new Error("OGWire: trailing bytes in payload");
  }
}

/** Packets are views of a shared block: a buffer of its own costs a small packet more than everything written into it. */
const BLOCK = 64 * 1024;
let block = new WireWriter(BLOCK);
let writerActive = false;

/** Encode natural values using the IDL-generated primitive union. */
export function encodeWire(value: unknown): Uint8Array {
  const w = writerActive ? new WireWriter(256) : block;
  const active = writerActive;
  writerActive = true;
  // No byte of the block is written twice, so a packet a caller keeps stays as it was.
  const start = w.pos, buf = w.buf;
  try {
    writeWireValue(w, value);
    const packet = w.buf.subarray(start, w.pos);
    // Typed arrays align to the packet's start.
    w.pos = (w.pos + 7) & ~7;
    if (w === block && (w.buf !== buf || w.pos > BLOCK - 1024)) block = new WireWriter(BLOCK);
    return packet;
  } catch (e) {
    w.pos = start;
    throw e;
  } finally {
    writerActive = active;
  }
}

export const encodeWireOpt = (value: unknown): Uint8Array | undefined => value === undefined ? undefined : encodeWire(value);

/** Encode the protocol's Result refusal envelope. */
export function encodeWireRefused(reason: string): Uint8Array {
  const w = new WireWriter();
  w.u8(TAG_ERR);
  w.string(reason);
  return w.buf.slice(0, w.pos);
}

export function decodeWire<T = unknown>(packet: Uint8Array): T {
  const r = new WireReader(packet);
  const value = readWire(r);
  r.finish();
  return value as T;
}

/** Exact byte equality check for cached wire replies. */
export function wireBytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.byteLength !== b.byteLength) return false;
  for (let i = 0; i < a.byteLength; i++) if (a[i] !== b[i]) return false;
  return true;
}
