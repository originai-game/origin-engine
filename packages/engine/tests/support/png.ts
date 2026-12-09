// PNG frames the probe's capture answers, decoded for pixel assertions (the
// decoder is src/node/png.ts).
import { decodePng, type Image } from "../../src/node/png.ts";
import { readFileSync } from "node:fs";

export { decodePng, type Image };

declare function atob(data: string): string;

/** The RGB of one pixel. */
export function pixel(img: Image, x: number, y: number): [number, number, number] {
  const i = (Math.round(y) * img.width + Math.round(x)) * 4;
  return [img.rgba[i]!, img.rgba[i + 1]!, img.rgba[i + 2]!];
}

/** A capture's PNG (the probe answers base64 PNG bytes) decoded. */
export function decodeCapture(frame: unknown): Image {
  const f = frame as { png?: string } | null;
  if (!f || typeof f.png !== "string") throw new Error(`no frame: ${JSON.stringify(frame)?.slice(0, 200)}`);
  return decodePng(Uint8Array.from(atob(f.png), (c) => c.charCodeAt(0)));
}

// The tolerances and the recording tier are og-tests' (crates/og-tests/src/
// harness/compare.rs), parsed from it, so the two cannot drift apart.
const compareSource = readFileSync(
  new URL("../../../../crates/og-tests/src/harness/compare.rs", import.meta.url),
  "utf8",
);

function parse(what: string, pattern: RegExp): string {
  const got = compareSource.match(pattern)?.[1];
  if (got === undefined) throw new Error(`png.ts could not read ${what} out of crates/og-tests/src/harness/compare.rs`);
  return got;
}

function field(block: string, name: string): number {
  const got = block.match(new RegExp(`\\b${name}\\s*:\\s*([0-9.]+)`))?.[1];
  if (got === undefined) throw new Error(`png.ts could not read ${name} out of compare.rs`);
  return Number(got);
}

const defaultBlock = parse("Tolerance::default", /fn default\(\) -> Self \{\s*Tolerance \{([\s\S]*?)\}/);

/** og-tests' rule (compare.rs `Tolerance::default`), parsed from it: a channel off by more than 32/255 is an outlier; fail above 0.5 % outliers or an RGB RMSE above 0.01; no bias limit (1). */
export const TOLERANCE = {
  channel: field(defaultBlock, "channel"),
  outliers: field(defaultBlock, "max_outlier_fraction"),
  rmse: field(defaultBlock, "rmse"),
  bias: field(defaultBlock, "max_bias"),
} as const;

/** The tier reference frames are recorded on (compare.rs `RECORDING_TIER`), parsed from it: Metal. A tier without its own frame is judged against this one. */
export const RECORDING = parse("RECORDING_TIER", /pub const RECORDING_TIER: &str = "([^"]+)"/);

export type Tolerance = { readonly channel: number; readonly outliers: number; readonly rmse: number; readonly bias: number };

/** The standard deviation of a frame's luminance (Rec. 709, 0 to 1), og-tests' `luma_stats`. */
function deviation(image: Image): number {
  let sum = 0, squares = 0;
  const n = image.width * image.height;
  for (let p = 0; p < image.rgba.length; p += 4) {
    const y = (0.2126 * image.rgba[p]! + 0.7152 * image.rgba[p + 1]! + 0.0722 * image.rgba[p + 2]!) / 255;
    sum += y;
    squares += y * y;
  }
  return Math.sqrt(Math.max(0, squares / n - (sum / n) ** 2));
}

/** Under it a frame is one flat or near-flat colour (og_tests::compare's blank-frame threshold). */
const BLANK = 0.004;

/** Why a frame is broken on its own, without a picture to hold it to (compare.rs `broken_frame`): no pixels, or blank. */
export function blankFrame(actual: Image): string | undefined {
  if (actual.width * actual.height === 0) return "the frame has no pixels";
  const sd = deviation(actual);
  return sd < BLANK ? `the frame is effectively blank/one colour (luminance deviation ${sd.toFixed(5)})` : undefined;
}

/** The native gfx harness's broken-frame rule (compare.rs `broken`), not a quality score. */
export function frameProblem(actual: Image, reference: Image): string | undefined {
  if (actual.width !== reference.width || actual.height !== reference.height) return "frame dimensions do not match the reference";
  if (deviation(actual) < BLANK && deviation(reference) >= BLANK) return "frame is effectively blank/one colour where its reference is not";
  return undefined;
}

/**
 * Two frames under `limit` (og-tests' default unless given): the outliers' share (0 to 1), the RGB
 * RMSE, the largest mean signed difference of a channel (bias, 0 to 1), whether they match, and a difference image (raw RGBA, differences
 * ×4, outliers red). Frames of different sizes never match.
 */
export function compareFrames(a: Image, b: Image, limit: Tolerance = TOLERANCE): { outliers: number; rmse: number; bias: number; ok: boolean; diff: Uint8Array } {
  if (a.width !== b.width || a.height !== b.height) return { outliers: 1, rmse: 1, bias: 1, ok: false, diff: new Uint8Array(0) };
  const n = a.width * a.height;
  const diff = new Uint8Array(n * 4);
  let outliers = 0;
  let sum = 0;
  const signed = [0, 0, 0];
  for (let p = 0; p < n; p++) {
    let max = 0;
    for (let k = 0; k < 3; k++) {
      const s = a.rgba[p * 4 + k]! - b.rgba[p * 4 + k]!;
      signed[k]! += s;
      const d = Math.abs(s);
      max = Math.max(max, d);
      sum += (d / 255) ** 2;
      diff[p * 4 + k] = Math.min(255, d * 4);
    }
    diff[p * 4 + 3] = 255;
    if (max > limit.channel) {
      outliers++;
      diff.set([255, 0, 0, 255], p * 4);
    }
  }
  const share = outliers / n;
  const rmse = Math.sqrt(sum / (n * 3));
  const bias = Math.max(...signed.map((s) => Math.abs(s) / 255 / n));
  return { outliers: share, rmse, bias, ok: share <= limit.outliers && rmse <= limit.rmse && bias <= limit.bias, diff };
}
