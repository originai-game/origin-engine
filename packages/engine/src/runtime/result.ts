import { type ErrorCode, OgError, classifyRefusal } from "./error.ts";
export { type ErrorCode, OgError, classifyRefusal };

// ── results ───────────────────────────────────────────────────────────────

/** A CSS `cursor: url()` image the engine read from its texture: row-major RGBA8 (sRGB, straight alpha) in base64, and the pixel that is the pointer's position. */
export interface CursorImage {
  width: number;
  height: number;
  rgba: string;
  hotspot: [number, number];
}

export type Result<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly reason: string; readonly code?: ErrorCode; readonly hint?: string };

export function refused<T>(reason: string, code?: ErrorCode, hint?: string): Result<T> {
  return {
    ok: false,
    reason,
    ...(code !== undefined ? { code } : {}),
    ...(hint !== undefined ? { hint } : {}),
  };
}
