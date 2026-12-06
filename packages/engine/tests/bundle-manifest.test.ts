import { expect, test } from "bun:test";
import { decodeBundleManifest, encodeBundleManifest } from "../src/bundle-manifest.ts";

const HEADER_SIZE = 56;
const SECTION_ENTRY_SIZE = 48;

function baseManifest(): Uint8Array {
  return encodeBundleManifest({
    cooker: "0.1.1",
    profile: "3d",
    modules: ["core"],
    preload: ["hero"],
    outputs: [{ id: "hero", type: "mesh", file: "hero.ogb", integrity: "sha384-abc", bytes: 128 }],
  });
}

test("decodeBundleManifest roundtrips a valid manifest", () => {
  const bytes = baseManifest();
  const m = decodeBundleManifest(bytes);
  expect(m.cooker).toBe("0.1.1");
  expect(m.profile).toBe("3d");
  expect(m.modules).toEqual(["core"]);
  expect(m.outputs[0]?.id).toBe("hero");
});

test("invariant 1: rejects empty section name (nl === 0)", () => {
  const bytes = baseManifest();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  dv.setUint32(HEADER_SIZE + 4, 0, true); // section 0 name length = 0
  expect(() => decodeBundleManifest(bytes)).toThrow(/invalid name/);
});

test("invariant 2: rejects non-zero section reserved u64", () => {
  const bytes = baseManifest();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  dv.setBigUint64(HEADER_SIZE + 40, 1n, true);
  expect(() => decodeBundleManifest(bytes)).toThrow(/reserved field is not zero/);
});

test("invariant 3: rejects non-power-of-two align and align > 4096", () => {
  for (const badAlign of [0, 3, 6, 8192]) {
    const bytes = baseManifest();
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    dv.setUint32(HEADER_SIZE + 36, badAlign, true);
    expect(() => decodeBundleManifest(bytes)).toThrow(/alignment .* not a power of two/);
  }
});

test("invariant 4: rejects section offset not aligned to section align", () => {
  const bytes = baseManifest();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  // Section 0 ("meta") has align 16; bump align to 4096 while keeping small offset.
  dv.setUint32(HEADER_SIZE + 36, 4096, true);
  dv.setUint32(28, 4096, true);
  expect(() => decodeBundleManifest(bytes)).toThrow(/not aligned to 4096/);
});

test("invariant 5: rejects overlapping / non-monotonic section offset (< cursor)", () => {
  const bytes = baseManifest();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  // Point section 1 ("assets") to section 0's offset (which is < section 0's end).
  const sec0Offset = dv.getBigUint64(HEADER_SIZE + 8, true);
  dv.setBigUint64(HEADER_SIZE + SECTION_ENTRY_SIZE + 8, sec0Offset, true);
  expect(() => decodeBundleManifest(bytes)).toThrow(/overlaps the previous one/);
});

test("invariant 6: rejects duplicate section names", () => {
  const bytes = baseManifest();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  // Copy section 0's name span onto section 1 so both are named "meta".
  dv.setUint32(HEADER_SIZE + SECTION_ENTRY_SIZE, dv.getUint32(HEADER_SIZE, true), true);
  dv.setUint32(HEADER_SIZE + SECTION_ENTRY_SIZE + 4, dv.getUint32(HEADER_SIZE + 4, true), true);
  expect(() => decodeBundleManifest(bytes)).toThrow(/appears twice/);
});

test("invariant 7: rejects header max_align mismatch", () => {
  const bytes = baseManifest();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  // Sections have max_align 16; corrupt header max_align to 32.
  dv.setUint32(28, 32, true);
  expect(() => decodeBundleManifest(bytes)).toThrow(/header max_align 32 != the sections' 16/);
});

test("bigint u64 arithmetic rejects >4 GiB and >2^53 section offsets without overflow or precision loss", () => {
  // > 4 GiB offset (aligned to 16) must fail bounds check cleanly.
  {
    const bytes = baseManifest();
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    dv.setBigUint64(HEADER_SIZE + 8, 0x1_0000_0000n, true);
    expect(() => decodeBundleManifest(bytes)).toThrow(/out of bounds/);
  }
  // > 2^53 misaligned offset: Number((1n << 53n) + 1n) would lose the +1 bit and look aligned!
  {
    const bytes = baseManifest();
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    dv.setBigUint64(HEADER_SIZE + 8, (1n << 53n) + 1n, true);
    expect(() => decodeBundleManifest(bytes)).toThrow(/not aligned to 16/);
  }
  // u64 wrap-around attempt: offset = 2^64 - 16, size = 16 -> bigint end is 2^64 (> totalLen).
  {
    const bytes = baseManifest();
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    dv.setBigUint64(HEADER_SIZE + 8, 0xffffffff_fffffff0n, true);
    dv.setBigUint64(HEADER_SIZE + 16, 16n, true);
    expect(() => decodeBundleManifest(bytes)).toThrow(/out of bounds/);
  }
});
