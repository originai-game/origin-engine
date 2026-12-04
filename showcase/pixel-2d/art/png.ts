// A small PNG codec for the art preparation (art/prepare.ts): 8-bit RGB or
// RGBA, non-interlaced PNGs in; RGBA PNGs and animated PNGs out.
import { deflateSync, inflateSync } from "node:zlib";

export interface Image {
  w: number;
  h: number;
  /** RGBA8, row-major. */
  px: Uint8Array;
}

export function image(w: number, h: number): Image {
  return { w, h, px: new Uint8Array(w * h * 4) };
}

const CRC = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(b: Uint8Array): number {
  let c = 0xffffffff;
  for (const x of b) c = CRC[(c ^ x) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

export function decode(bytes: Uint8Array): Image {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 8;
  let w = 0, h = 0, type = 0;
  const idat: Uint8Array[] = [];
  while (at < bytes.length) {
    const len = v.getUint32(at);
    const kind = new TextDecoder().decode(bytes.subarray(at + 4, at + 8));
    const data = bytes.subarray(at + 8, at + 8 + len);
    if (kind === "IHDR") {
      w = v.getUint32(at + 8);
      h = v.getUint32(at + 12);
      if (data[8] !== 8 || data[12] !== 0) throw new Error("only 8-bit non-interlaced PNGs");
      type = data[9]!;
    } else if (kind === "IDAT") idat.push(data);
    at += 12 + len;
  }
  const channels = type === 6 ? 4 : type === 2 ? 3 : 0;
  if (!channels) throw new Error(`PNG colour type ${type} is not RGB or RGBA`);
  const raw = inflateSync(Buffer.concat(idat));
  const stride = w * channels;
  const out = image(w, h);
  const prev = new Uint8Array(stride);
  const cur = new Uint8Array(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)]!;
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let i = 0; i < stride; i++) {
      const a = i >= channels ? cur[i - channels]! : 0;
      const b = prev[i]!;
      const c = i >= channels ? prev[i - channels]! : 0;
      const p = a + b - c;
      const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const pred = f === 0 ? 0 : f === 1 ? a : f === 2 ? b : f === 3 ? (a + b) >> 1 : pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      cur[i] = (line[i]! + pred) & 0xff;
    }
    for (let x = 0; x < w; x++) {
      const o = (y * w + x) * 4;
      out.px[o] = cur[x * channels]!;
      out.px[o + 1] = cur[x * channels + 1]!;
      out.px[o + 2] = cur[x * channels + 2]!;
      out.px[o + 3] = channels === 4 ? cur[x * channels + 3]! : 255;
    }
    prev.set(cur);
  }
  return out;
}

function chunk(kind: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const v = new DataView(out.buffer);
  v.setUint32(0, data.length);
  out.set(new TextEncoder().encode(kind), 4);
  out.set(data, 8);
  v.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

function scanlines(img: Image): Uint8Array {
  const raw = new Uint8Array(img.h * (1 + img.w * 4));
  for (let y = 0; y < img.h; y++) raw.set(img.px.subarray(y * img.w * 4, (y + 1) * img.w * 4), y * (1 + img.w * 4) + 1);
  return deflateSync(raw, { level: 9 });
}

function header(w: number, h: number): Uint8Array {
  const ihdr = new Uint8Array(13);
  new DataView(ihdr.buffer).setUint32(0, w);
  new DataView(ihdr.buffer).setUint32(4, h);
  ihdr.set([8, 6, 0, 0, 0], 8);
  return ihdr;
}

const SIGNATURE = Uint8Array.from([137, 80, 78, 71, 13, 10, 26, 10]);

function join(parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let o = 0;
  for (const p of parts) out.set(p, o), (o += p.length);
  return out;
}

export function encode(img: Image): Uint8Array {
  return join([SIGNATURE, chunk("IHDR", header(img.w, img.h)), chunk("IDAT", scanlines(img)), chunk("IEND", new Uint8Array())]);
}

/** An animated PNG of equally sized frames, each shown `delayMs`, looping. */
export function encodeAnimated(frames: Image[], delayMs: number): Uint8Array {
  const { w, h } = frames[0]!;
  const actl = new Uint8Array(8);
  new DataView(actl.buffer).setUint32(0, frames.length);
  const parts = [SIGNATURE, chunk("IHDR", header(w, h)), chunk("acTL", actl)];
  let seq = 0;
  frames.forEach((f, i) => {
    if (f.w !== w || f.h !== h) throw new Error("animated frames differ in size");
    const fctl = new Uint8Array(26);
    const v = new DataView(fctl.buffer);
    v.setUint32(0, seq++);
    v.setUint32(4, w);
    v.setUint32(8, h);
    v.setUint16(20, delayMs);
    v.setUint16(22, 1000);
    parts.push(chunk("fcTL", fctl));
    const data = scanlines(f);
    if (i === 0) parts.push(chunk("IDAT", data));
    else {
      const fdat = new Uint8Array(4 + data.length);
      new DataView(fdat.buffer).setUint32(0, seq++);
      fdat.set(data, 4);
      parts.push(chunk("fdAT", fdat));
    }
  });
  parts.push(chunk("IEND", new Uint8Array()));
  return join(parts);
}
