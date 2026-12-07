// Zero-regex binary reader/writer for `cooked/bundle.ogb` (`og.BundleManifest`,
// matching `crates/og-blob/src/lib.rs` and `crates/og-bundle/src/format/manifest.rs`
// byte-for-byte).

export const MANIFEST_FILE = "bundle.ogb";

const MAGIC = [0x89, 0x4f, 0x47, 0x42, 0x32, 0x0a, 0x1a, 0x0a] as const;
const HEADER_SIZE = 56;
const SECTION_ENTRY_SIZE = 48;
const MAX_ALIGN = 4096;

const FNV_OFFSET = 0xcbf29ce484222325n;
const FNV_PRIME = 0x00000100000001b3n;
const MASK64 = 0xffffffffffffffffn;

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });

function fnv1aBytes(h: bigint, bytes: Uint8Array): bigint {
  for (let i = 0; i < bytes.length; i++) {
    h ^= BigInt(bytes[i]!);
    h = (h * FNV_PRIME) & MASK64;
  }
  return h;
}

function fnv1aU64(h: bigint, v: bigint): bigint {
  const buf = new Uint8Array(8);
  new DataView(buf.buffer).setBigUint64(0, v & MASK64, true);
  return fnv1aBytes(h, buf);
}

function tableHash(tag: string, stride: number): bigint {
  const h = fnv1aBytes(FNV_OFFSET, encoder.encode(tag));
  return fnv1aU64(h, BigInt(stride));
}

const META_HASH = tableHash("og.BundleManifestMeta:v2", 64);
const ASSET_HASH = tableHash("og.ManifestAssetRow:v2", 56);
const OUTPUT_HASH = tableHash("og.ManifestOutputRow:v2", 72);
const REF_HASH = tableHash("og.ManifestRefRow:v2", 16);
const STAT_HASH = tableHash("og.ManifestStatRow:v2", 40);
const STREAM_HASH = tableHash("og.ManifestStreamRow:v2", 112);
const STREAM_SOUND_HASH = tableHash("og.StreamSoundRow:v2", 24);
const FILE_HASH = tableHash("og.ManifestFileRow:v2", 32);
const KV_HASH = tableHash("og.KeyValueRow:v2", 16);
const STR_REF_HASH = tableHash("og.StrRef:v2", 8);

const MANIFEST_TYPE_HASH = [
  META_HASH,
  ASSET_HASH,
  OUTPUT_HASH,
  REF_HASH,
  STAT_HASH,
  STREAM_HASH,
  STREAM_SOUND_HASH,
  FILE_HASH,
  KV_HASH,
  STR_REF_HASH,
].reduce((h, x) => fnv1aU64(h, x), FNV_OFFSET);

export interface ManifestOutput {
  readonly id: string;
  readonly type: string;
  readonly file: string;
  readonly integrity: string;
  readonly group?: string;
  readonly bytes: number;
}

export interface ManifestAsset {
  readonly source: string;
  readonly kind: string;
  readonly sourceBytes: number;
  readonly modules: readonly string[];
  readonly dependencies: readonly string[];
  readonly outputs: readonly ManifestOutput[];
}

export interface ManifestStream {
  readonly name: string;
  readonly scene: string;
  readonly file: string;
  readonly integrity: string;
  readonly priority: number;
  readonly bytes: number;
  readonly memory: number;
  readonly assets: readonly string[];
}

export interface ManifestFile {
  readonly file: string;
  readonly integrity: string;
  readonly bytes: number;
}

export interface BundleManifest {
  readonly cooker: string;
  readonly profile: "2d" | "3d";
  readonly modules: readonly string[];
  readonly preload: readonly string[];
  readonly options: Readonly<Record<string, string>>;
  readonly lightmaps: Readonly<Record<string, string>>;
  readonly assets: readonly ManifestAsset[];
  readonly outputs: readonly ManifestOutput[];
  readonly streams: readonly ManifestStream[];
  readonly requires: readonly ManifestFile[];
  readonly motion: ManifestFile | null;
}

interface Section {
  offset: number;
  size: number;
  typeHash: bigint;
  stride: number;
}

function u64Number(dv: DataView, at: number): number {
  const lo = dv.getUint32(at, true);
  const hi = dv.getUint32(at + 4, true);
  return hi * 0x100000000 + lo;
}

function alignUp(v: number, align: number): number {
  return Math.ceil(v / align) * align;
}

export function decodeBundleManifest(bytes: Uint8Array): BundleManifest {
  if (bytes.byteLength < HEADER_SIZE) {
    throw new Error(`${MANIFEST_FILE}: ${bytes.byteLength} bytes, shorter than ${HEADER_SIZE}-byte header`);
  }
  for (let i = 0; i < MAGIC.length; i++) {
    if (bytes[i] !== MAGIC[i]) throw new Error(`${MANIFEST_FILE}: wrong magic (not an .ogb file)`);
  }
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (dv.getUint32(8, true) !== HEADER_SIZE) {
    throw new Error(`${MANIFEST_FILE}: unexpected header size`);
  }
  const count = dv.getUint32(12, true);
  const typeHash = dv.getBigUint64(16, true);
  if (typeHash !== MANIFEST_TYPE_HASH) {
    throw new Error(`${MANIFEST_FILE}: wrong blob type (expected og.BundleManifest)`);
  }
  if (dv.getUint32(24, true) !== 0 || dv.getUint32(52, true) !== 0) {
    throw new Error(`${MANIFEST_FILE}: reserved header fields are not zero`);
  }
  const headerMaxAlign = dv.getUint32(28, true);
  const totalLen = BigInt(bytes.byteLength);
  const fileSize = dv.getBigUint64(40, true);
  if (fileSize !== totalLen) {
    throw new Error(`${MANIFEST_FILE}: header says ${fileSize} bytes, got ${bytes.byteLength}`);
  }
  const namesSize = dv.getUint32(48, true);
  const tableEnd = BigInt(HEADER_SIZE) + BigInt(count) * BigInt(SECTION_ENTRY_SIZE);
  const namesEnd = tableEnd + BigInt(namesSize);
  if (namesEnd > totalLen) {
    throw new Error(`${MANIFEST_FILE}: section table overruns file`);
  }
  const namesBuf = bytes.subarray(Number(tableEnd), Number(namesEnd));
  const sections = new Map<string, Section>();
  let cursor = namesEnd;
  let maxAlign = 1;
  for (let i = 0; i < count; i++) {
    const e = HEADER_SIZE + i * SECTION_ENTRY_SIZE;
    const no = dv.getUint32(e, true);
    const nl = dv.getUint32(e + 4, true);
    if (nl === 0 || no + nl > namesBuf.byteLength) {
      throw new Error(`${MANIFEST_FILE}: section ${i} has an invalid name`);
    }
    const name = decoder.decode(namesBuf.subarray(no, no + nl));
    const offset = dv.getBigUint64(e + 8, true);
    const size = dv.getBigUint64(e + 16, true);
    const sTypeHash = dv.getBigUint64(e + 24, true);
    const stride = dv.getUint32(e + 32, true);
    const align = dv.getUint32(e + 36, true);
    const reserved = dv.getBigUint64(e + 40, true);
    if (reserved !== 0n) {
      throw new Error(`${MANIFEST_FILE}: section '${name}': reserved field is not zero`);
    }
    if (align === 0 || align > MAX_ALIGN || (align & (align - 1)) !== 0) {
      throw new Error(`${MANIFEST_FILE}: section '${name}': alignment ${align} is not a power of two up to ${MAX_ALIGN}`);
    }
    if (offset % BigInt(align) !== 0n) {
      throw new Error(`${MANIFEST_FILE}: section '${name}': offset ${offset} is not aligned to ${align}`);
    }
    if (offset < cursor) {
      throw new Error(`${MANIFEST_FILE}: section '${name}' overlaps the previous one`);
    }
    const end = offset + size;
    if (end > totalLen) {
      throw new Error(`${MANIFEST_FILE}: section '${name}' out of bounds`);
    }
    if (stride !== 0 && size % BigInt(stride) !== 0n) {
      throw new Error(`${MANIFEST_FILE}: section '${name}' misaligned rows`);
    }
    if (sections.has(name)) {
      throw new Error(`${MANIFEST_FILE}: section '${name}' appears twice`);
    }
    if (align > maxAlign) maxAlign = align;
    cursor = end;
    sections.set(name, { offset: Number(offset), size: Number(size), typeHash: sTypeHash, stride });
  }
  if (headerMaxAlign !== maxAlign) {
    throw new Error(`${MANIFEST_FILE}: header max_align ${headerMaxAlign} != the sections' ${maxAlign}`);
  }

  const reqTable = (name: string, expectedHash: bigint, expectedStride: number): Section & { rows: number } => {
    const s = sections.get(name);
    if (!s) throw new Error(`${MANIFEST_FILE}: missing section '${name}'`);
    if (s.typeHash !== expectedHash || s.stride !== expectedStride) {
      throw new Error(`${MANIFEST_FILE}: section '${name}' type or stride mismatch`);
    }
    return { ...s, rows: s.size / expectedStride };
  };

  const stringsSec = sections.get("strings");
  if (!stringsSec) throw new Error(`${MANIFEST_FILE}: missing section 'strings'`);
  const strings = bytes.subarray(stringsSec.offset, stringsSec.offset + stringsSec.size);

  const metaSec = reqTable("meta", META_HASH, 64);
  if (metaSec.rows !== 1) throw new Error(`${MANIFEST_FILE}: meta section has ${metaSec.rows} rows, expected 1`);
  const assetsSec = reqTable("assets", ASSET_HASH, 56);
  const outputsSec = reqTable("outputs", OUTPUT_HASH, 72);
  reqTable("refs", REF_HASH, 16);
  reqTable("stats", STAT_HASH, 40);
  const streamsSec = reqTable("streams", STREAM_HASH, 112);
  reqTable("stream_sounds", STREAM_SOUND_HASH, 24);
  const filesSec = reqTable("files", FILE_HASH, 32);
  const kvSec = reqTable("kv", KV_HASH, 16);
  const strRefsSec = reqTable("str_refs", STR_REF_HASH, 8);

  const readStr = (at: number): string => {
    const off = dv.getUint32(at, true);
    const len = dv.getUint32(at + 4, true);
    if (len === 0) return "";
    if (off + len > strings.byteLength) throw new Error(`${MANIFEST_FILE}: string ref out of range`);
    return decoder.decode(strings.subarray(off, off + len));
  };

  const readOptStr = (at: number): string | undefined => {
    const off = dv.getUint32(at, true);
    const len = dv.getUint32(at + 4, true);
    if (off === 0xffffffff && len === 0) return undefined;
    if (len === 0) return "";
    if (off + len > strings.byteLength) throw new Error(`${MANIFEST_FILE}: opt string ref out of range`);
    return decoder.decode(strings.subarray(off, off + len));
  };

  const checkSlice = (sec: { rows: number }, name: string, at: number): [number, number] => {
    const first = dv.getUint32(at, true);
    const cnt = dv.getUint32(at + 4, true);
    if (first + cnt > sec.rows) throw new Error(`${MANIFEST_FILE}: slice ref out of bounds in '${name}'`);
    return [first, cnt];
  };

  const readStrList = (at: number): string[] => {
    const [first, cnt] = checkSlice(strRefsSec, "str_refs", at);
    const out: string[] = [];
    for (let i = 0; i < cnt; i++) {
      out.push(readStr(strRefsSec.offset + (first + i) * 8));
    }
    return out;
  };

  const readKv = (at: number): Record<string, string> => {
    const [first, cnt] = checkSlice(kvSec, "kv", at);
    const out: Record<string, string> = {};
    for (let i = 0; i < cnt; i++) {
      const row = kvSec.offset + (first + i) * 16;
      out[readStr(row)] = readStr(row + 8);
    }
    return out;
  };

  const readFile = (index: number): ManifestFile => {
    const row = filesSec.offset + index * 32;
    return {
      file: readStr(row),
      integrity: readStr(row + 8),
      bytes: u64Number(dv, row + 16),
    };
  };

  const m = metaSec.offset;
  const cooker = readStr(m);
  const profileCode = dv.getUint32(m + 8, true);
  if (profileCode !== 0 && profileCode !== 1) {
    throw new Error(`${MANIFEST_FILE}: unknown profile code ${profileCode}`);
  }
  const profile: "2d" | "3d" = profileCode === 1 ? "2d" : "3d";
  if (dv.getUint32(m + 12, true) !== 0) {
    throw new Error(`${MANIFEST_FILE}: unsupported manifest flags`);
  }
  const modules = readStrList(m + 16);
  const preload = readStrList(m + 24);
  const options = readKv(m + 32);
  const lightmaps = readKv(m + 40);
  const [reqFirst, reqCnt] = checkSlice(filesSec, "files", m + 48);
  const requires: ManifestFile[] = [];
  for (let i = 0; i < reqCnt; i++) requires.push(readFile(reqFirst + i));
  const [motFirst, motCnt] = checkSlice(filesSec, "files", m + 56);
  if (motCnt > 1) throw new Error(`${MANIFEST_FILE}: multiple motion entries`);
  const motion = motCnt === 1 ? readFile(motFirst) : null;

  const readOutput = (index: number): ManifestOutput => {
    const o = outputsSec.offset + index * 72;
    const group = readOptStr(o + 32);
    return {
      id: readStr(o),
      type: readStr(o + 8),
      file: readStr(o + 16),
      integrity: readStr(o + 24),
      ...(group !== undefined ? { group } : {}),
      bytes: u64Number(dv, o + 56),
    };
  };

  const assets: ManifestAsset[] = [];
  const allOutputs: ManifestOutput[] = [];
  for (let i = 0; i < assetsSec.rows; i++) {
    const a = assetsSec.offset + i * 56;
    const [oFirst, oCnt] = checkSlice(outputsSec, "outputs", a + 48);
    const outs: ManifestOutput[] = [];
    for (let j = 0; j < oCnt; j++) {
      const out = readOutput(oFirst + j);
      outs.push(out);
      allOutputs.push(out);
    }
    assets.push({
      source: readStr(a),
      kind: readStr(a + 8),
      sourceBytes: u64Number(dv, a + 24),
      modules: readStrList(a + 32),
      dependencies: readStrList(a + 40),
      outputs: outs,
    });
  }

  const streams: ManifestStream[] = [];
  for (let i = 0; i < streamsSec.rows; i++) {
    const st = streamsSec.offset + i * 112;
    streams.push({
      name: readStr(st),
      scene: readStr(st + 8),
      file: readStr(st + 16),
      integrity: readStr(st + 24),
      priority: dv.getInt32(st + 44, true),
      bytes: u64Number(dv, st + 72),
      memory: u64Number(dv, st + 88),
      assets: readStrList(st + 96),
    });
  }

  return {
    cooker,
    profile,
    modules,
    preload,
    options,
    lightmaps,
    assets,
    outputs: allOutputs,
    streams,
    requires,
    motion,
  };
}

/** Subresource Integrity map (`{ "<file>": "sha384-…" }`) for every file in a manifest. */
export function manifestIntegrityMap(m: BundleManifest): Record<string, string> {
  const out: Record<string, string> = {};
  for (const o of m.outputs) out[o.file] = o.integrity;
  for (const g of m.streams) out[g.file] = g.integrity;
  for (const r of m.requires) out[r.file] = r.integrity;
  if (m.motion) out[m.motion.file] = m.motion.integrity;
  return out;
}

/** Encodes a `BundleManifest` into a valid `og.BundleManifest` `.ogb` blob (used by unit tests). */
export function encodeBundleManifest(input: {
  cooker?: string;
  profile?: "2d" | "3d";
  modules?: readonly string[];
  preload?: readonly string[];
  outputs?: readonly { id: string; type: string; file: string; integrity?: string; group?: string; bytes?: number }[];
  streams?: readonly { name: string; scene?: string; file: string; integrity?: string; priority?: number; bytes?: number; memory?: number; assets?: readonly string[] }[];
  requires?: readonly { file: string; integrity?: string; bytes?: number }[];
  motion?: { file: string; integrity?: string; bytes?: number } | null;
}): Uint8Array<ArrayBuffer> {
  const strChunks: Uint8Array[] = [];
  let strLen = 0;
  const interned = new Map<string, [number, number]>();
  const pushStr = (s: string): [number, number] => {
    if (s.length === 0) return [0, 0];
    const hit = interned.get(s);
    if (hit) return hit;
    const enc = encoder.encode(s);
    const ref: [number, number] = [strLen, enc.byteLength];
    strChunks.push(enc);
    strLen += enc.byteLength;
    interned.set(s, ref);
    return ref;
  };
  const pushOptStr = (s: string | undefined): [number, number] =>
    s === undefined ? [0xffffffff, 0] : pushStr(s);

  const strRefs: Array<[number, number]> = [];
  const pushStrList = (list: readonly string[]): [number, number] => {
    const first = strRefs.length;
    for (const s of list) strRefs.push(pushStr(s));
    return [first, list.length];
  };

  const fileRows: Array<{ file: [number, number]; integrity: [number, number]; bytes: number }> = [];
  const pushFiles = (list: readonly { file: string; integrity?: string; bytes?: number }[]): [number, number] => {
    const first = fileRows.length;
    for (const f of list) {
      fileRows.push({ file: pushStr(f.file), integrity: pushStr(f.integrity ?? ""), bytes: f.bytes ?? 0 });
    }
    return [first, list.length];
  };

  const cooker = pushStr(input.cooker ?? "");
  const profile = input.profile === "2d" ? 1 : 0;
  const modules = pushStrList(input.modules ?? []);
  const preload = pushStrList(input.preload ?? []);
  const requires = pushFiles(input.requires ?? []);
  const motion = pushFiles(input.motion ? [input.motion] : []);

  const outs = input.outputs ?? [];
  const outputBuf = new Uint8Array(outs.length * 72);
  const odv = new DataView(outputBuf.buffer);
  for (let i = 0; i < outs.length; i++) {
    const o = outs[i]!;
    const at = i * 72;
    const id = pushStr(o.id);
    const ty = pushStr(o.type);
    const file = pushStr(o.file);
    const integ = pushStr(o.integrity ?? "");
    const grp = pushOptStr(o.group);
    odv.setUint32(at, id[0], true); odv.setUint32(at + 4, id[1], true);
    odv.setUint32(at + 8, ty[0], true); odv.setUint32(at + 12, ty[1], true);
    odv.setUint32(at + 16, file[0], true); odv.setUint32(at + 20, file[1], true);
    odv.setUint32(at + 24, integ[0], true); odv.setUint32(at + 28, integ[1], true);
    odv.setUint32(at + 32, grp[0], true); odv.setUint32(at + 36, grp[1], true);
    const b = BigInt(o.bytes ?? 0);
    odv.setUint32(at + 56, Number(b & 0xffffffffn), true);
    odv.setUint32(at + 60, Number((b >> 32n) & 0xffffffffn), true);
  }

  const assetCount = outs.length > 0 ? 1 : 0;
  const assetBuf = new Uint8Array(assetCount * 56);
  if (assetCount === 1) {
    const adv = new DataView(assetBuf.buffer);
    const src = pushStr("synthetic");
    const kind = pushStr("bundle");
    adv.setUint32(0, src[0], true); adv.setUint32(4, src[1], true);
    adv.setUint32(8, kind[0], true); adv.setUint32(12, kind[1], true);
    adv.setUint32(48, 0, true); adv.setUint32(52, outs.length, true);
  }

  const streamsIn = input.streams ?? [];
  const streamBuf = new Uint8Array(streamsIn.length * 112);
  const sdv = new DataView(streamBuf.buffer);
  for (let i = 0; i < streamsIn.length; i++) {
    const g = streamsIn[i]!;
    const at = i * 112;
    const name = pushStr(g.name);
    const scene = pushStr(g.scene ?? "");
    const file = pushStr(g.file);
    const integ = pushStr(g.integrity ?? "");
    const assets = pushStrList(g.assets ?? []);
    sdv.setUint32(at, name[0], true); sdv.setUint32(at + 4, name[1], true);
    sdv.setUint32(at + 8, scene[0], true); sdv.setUint32(at + 12, scene[1], true);
    sdv.setUint32(at + 16, file[0], true); sdv.setUint32(at + 20, file[1], true);
    sdv.setUint32(at + 24, integ[0], true); sdv.setUint32(at + 28, integ[1], true);
    sdv.setInt32(at + 44, g.priority ?? 0, true);
    const b = BigInt(g.bytes ?? 0);
    sdv.setUint32(at + 72, Number(b & 0xffffffffn), true);
    sdv.setUint32(at + 76, Number((b >> 32n) & 0xffffffffn), true);
    const mem = BigInt(g.memory ?? 0);
    sdv.setUint32(at + 88, Number(mem & 0xffffffffn), true);
    sdv.setUint32(at + 92, Number((mem >> 32n) & 0xffffffffn), true);
    sdv.setUint32(at + 96, assets[0], true); sdv.setUint32(at + 100, assets[1], true);
  }

  const fileBuf = new Uint8Array(fileRows.length * 32);
  const fdv = new DataView(fileBuf.buffer);
  for (let i = 0; i < fileRows.length; i++) {
    const f = fileRows[i]!;
    const at = i * 32;
    fdv.setUint32(at, f.file[0], true); fdv.setUint32(at + 4, f.file[1], true);
    fdv.setUint32(at + 8, f.integrity[0], true); fdv.setUint32(at + 12, f.integrity[1], true);
    const b = BigInt(f.bytes);
    fdv.setUint32(at + 16, Number(b & 0xffffffffn), true);
    fdv.setUint32(at + 20, Number((b >> 32n) & 0xffffffffn), true);
  }

  const strRefBuf = new Uint8Array(strRefs.length * 8);
  const rdv = new DataView(strRefBuf.buffer);
  for (let i = 0; i < strRefs.length; i++) {
    rdv.setUint32(i * 8, strRefs[i]![0], true);
    rdv.setUint32(i * 8 + 4, strRefs[i]![1], true);
  }

  const metaBuf = new Uint8Array(64);
  const mdv = new DataView(metaBuf.buffer);
  mdv.setUint32(0, cooker[0], true); mdv.setUint32(4, cooker[1], true);
  mdv.setUint32(8, profile, true);
  mdv.setUint32(16, modules[0], true); mdv.setUint32(20, modules[1], true);
  mdv.setUint32(24, preload[0], true); mdv.setUint32(28, preload[1], true);
  mdv.setUint32(48, requires[0], true); mdv.setUint32(52, requires[1], true);
  mdv.setUint32(56, motion[0], true); mdv.setUint32(60, motion[1], true);

  const stringsBuf = new Uint8Array(strLen);
  let sp = 0;
  for (const c of strChunks) { stringsBuf.set(c, sp); sp += c.byteLength; }

  const pending = [
    { name: "meta", bytes: metaBuf, typeHash: META_HASH, stride: 64, align: 16 },
    { name: "assets", bytes: assetBuf, typeHash: ASSET_HASH, stride: 56, align: 16 },
    { name: "outputs", bytes: outputBuf, typeHash: OUTPUT_HASH, stride: 72, align: 16 },
    { name: "refs", bytes: new Uint8Array(0), typeHash: REF_HASH, stride: 16, align: 16 },
    { name: "stats", bytes: new Uint8Array(0), typeHash: STAT_HASH, stride: 40, align: 16 },
    { name: "streams", bytes: streamBuf, typeHash: STREAM_HASH, stride: 112, align: 16 },
    { name: "stream_sounds", bytes: new Uint8Array(0), typeHash: STREAM_SOUND_HASH, stride: 24, align: 16 },
    { name: "files", bytes: fileBuf, typeHash: FILE_HASH, stride: 32, align: 16 },
    { name: "kv", bytes: new Uint8Array(0), typeHash: KV_HASH, stride: 16, align: 16 },
    { name: "str_refs", bytes: strRefBuf, typeHash: STR_REF_HASH, stride: 8, align: 16 },
    { name: "strings", bytes: stringsBuf, typeHash: 0n, stride: 0, align: 1 },
  ];

  const nameChunks: Uint8Array[] = [];
  const nameSpans: Array<[number, number]> = [];
  let namesSize = 0;
  for (const s of pending) {
    const enc = encoder.encode(s.name);
    nameSpans.push([namesSize, enc.byteLength]);
    nameChunks.push(enc);
    namesSize += enc.byteLength;
  }

  let cursor = HEADER_SIZE + pending.length * SECTION_ENTRY_SIZE + namesSize;
  const offsets: number[] = [];
  let maxAlign = 1;
  for (const s of pending) {
    const at = alignUp(cursor, s.align);
    offsets.push(at);
    cursor = at + s.bytes.byteLength;
    maxAlign = Math.max(maxAlign, s.align);
  }

  const out = new Uint8Array(cursor);
  const dv = new DataView(out.buffer);
  out.set(MAGIC, 0);
  dv.setUint32(8, HEADER_SIZE, true);
  dv.setUint32(12, pending.length, true);
  dv.setBigUint64(16, MANIFEST_TYPE_HASH, true);
  dv.setUint32(24, 0, true);
  dv.setUint32(28, maxAlign, true);
  dv.setBigUint64(32, 0n, true);
  dv.setBigUint64(40, BigInt(cursor), true);
  dv.setUint32(48, namesSize, true);
  dv.setUint32(52, 0, true);

  for (let i = 0; i < pending.length; i++) {
    const s = pending[i]!;
    const e = HEADER_SIZE + i * SECTION_ENTRY_SIZE;
    dv.setUint32(e, nameSpans[i]![0], true);
    dv.setUint32(e + 4, nameSpans[i]![1], true);
    dv.setBigUint64(e + 8, BigInt(offsets[i]!), true);
    dv.setBigUint64(e + 16, BigInt(s.bytes.byteLength), true);
    dv.setBigUint64(e + 24, s.typeHash, true);
    dv.setUint32(e + 32, s.stride, true);
    dv.setUint32(e + 36, s.align, true);
  }

  let np = HEADER_SIZE + pending.length * SECTION_ENTRY_SIZE;
  for (const c of nameChunks) { out.set(c, np); np += c.byteLength; }
  for (let i = 0; i < pending.length; i++) out.set(pending[i]!.bytes, offsets[i]!);
  return out;
}
