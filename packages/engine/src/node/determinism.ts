// 11th cross-host determinism domain (`tsMath`) and shared 11-domain contract.
//
// Computes 50,000 rounds of `sincos` and `sinCos64` from `packages/engine/src/math.ts`
// over the exact same splitmix64-derived IEEE-754 `f64` input sequence that
// `crates/og-runtime/src/author/determinism/mod.rs` (`sin_cos64_ref_digest`)
// feeds into `og_core::math::double::sin_cos`.
//
// Zero Node-only imports so the same module runs in Bun (JSC), Node (V8),
// and Web Workers.

import { sinCos64, sincos } from "../math.ts";

/** Canonical sorted list of all 11 Native-vs-WASM determinism domains. */
export const DETERMINISM_DOMAINS = [
  "ai",
  "anim",
  "boxes",
  "math",
  "physics2d",
  "physics3d",
  "shape",
  "story",
  "text",
  "tsMath",
  "worldgen",
] as const;

export type DeterminismDomain = (typeof DETERMINISM_DOMAINS)[number];

/** Rounds hashed per `tsMath` check (matches Rust `determinism::ROUNDS`). */
export const TS_MATH_ROUNDS = 50_000;

/** Shared seed matching Rust `determinism::SIN_COS64_SEED`. */
export const SIN_COS64_SEED = 0x51a7_c056_4d61_7468n;

const MASK64 = 0xffff_ffff_ffff_ffffn;
const GOLDEN64 = 0x9e37_79b9_7f4a_7c15n;
const FNV_OFFSET = 0xcbf2_9ce4_8422_2325n;
const FNV_PRIME = 0x0000_0100_0000_01b3n;
const INV_POW2_52 = 4_503_599_627_370_496;

export interface TsMathDigests {
  readonly tsMath: string;
  readonly sinCos64: string;
  readonly sincos: string;
  readonly rounds: number;
}

function mix64(z: bigint): bigint {
  z = ((z ^ (z >> 30n)) * 0xbf58_476d_1ce4_e5b9n) & MASK64;
  z = ((z ^ (z >> 27n)) * 0x94d0_49bb_1331_11ebn) & MASK64;
  return (z ^ (z >> 31n)) & MASK64;
}

function hashF64Pair(hash: bigint, a: number, b: number, buf: ArrayBuffer, view: DataView, bytes: Uint8Array): bigint {
  view.setFloat64(0, a, true);
  view.setFloat64(8, b, true);
  for (let i = 0; i < 16; i++) {
    hash = ((hash ^ BigInt(bytes[i]!)) * FNV_PRIME) & MASK64;
  }
  return hash;
}

function hashU64(hash: bigint, value: bigint): bigint {
  for (let shift = 0n; shift < 64n; shift += 8n) {
    hash = ((hash ^ ((value >> shift) & 0xffn)) * FNV_PRIME) & MASK64;
  }
  return hash;
}

function hex64(value: bigint): string {
  return value.toString(16).padStart(16, "0");
}

/**
 * Computes 50,000-round FNV-1a 64-bit digests for `sinCos64` and `sincos`
 * in `packages/engine/src/math.ts`, plus their combined `tsMath` digest.
 */
export function tsMathDigest(rounds = TS_MATH_ROUNDS): TsMathDigests {
  const pairBuf = new ArrayBuffer(16);
  const pairView = new DataView(pairBuf);
  const pairBytes = new Uint8Array(pairBuf);

  const scaleBuf = new ArrayBuffer(8);
  const scaleView = new DataView(scaleBuf);

  let state = SIN_COS64_SEED;
  let h64 = FNV_OFFSET;
  let hSc = FNV_OFFSET;

  for (let i = 0; i < rounds; i++) {
    let x: number;
    if (i === 0) {
      x = -0.0;
    } else if (i === 1) {
      x = 0.0;
    } else {
      state = (state + GOLDEN64) & MASK64;
      const z = mix64(state);
      const sign = (z & 1n) === 1n ? -1.0 : 1.0;
      const frac = Number(z >> 12n) / INV_POW2_52;
      const k = (i % 46) - 24;
      scaleView.setBigUint64(0, BigInt(1023 + k) << 52n, true);
      const scale = scaleView.getFloat64(0, true);
      x = sign * (1.0 + frac) * scale;
    }
    const [s64, c64] = sinCos64(x);
    h64 = hashF64Pair(h64, s64, c64, pairBuf, pairView, pairBytes);

    const [s, c] = sincos(x);
    hSc = hashF64Pair(hSc, s, c, pairBuf, pairView, pairBytes);
  }

  let combined = FNV_OFFSET;
  combined = hashU64(combined, h64);
  combined = hashU64(combined, hSc);

  return {
    tsMath: hex64(combined),
    sinCos64: hex64(h64),
    sincos: hex64(hSc),
    rounds,
  };
}

/**
 * Verifies that TS `sinCos64` matches Rust `og_core::math::double::sin_cos`
 * (`sinCos64Ref` from `dump_determinism`) bit for bit across all 50,000 rounds,
 * and returns the TS math digests.
 */
export function assertSinCos64Parity(rustSinCos64Ref: string): TsMathDigests {
  if (!/^[0-9a-f]{16}$/.test(rustSinCos64Ref)) {
    throw new Error(`dump_determinism omitted valid sinCos64Ref hex digest (got ${JSON.stringify(rustSinCos64Ref)})`);
  }
  const result = tsMathDigest();
  if (result.sinCos64 !== rustSinCos64Ref) {
    throw new Error(
      `TS math.ts sinCos64 diverged from Rust og_core::math::double::sin_cos over ${result.rounds} rounds: ts=${result.sinCos64} rust=${rustSinCos64Ref}`,
    );
  }
  return result;
}

const isMain =
  Boolean((import.meta as { main?: boolean }).main) ||
  (typeof process !== "undefined" && Array.isArray(process.argv) && process.argv.includes("--print"));

if (isMain) {
  console.log(JSON.stringify(tsMathDigest()));
}
