// Canonical 14-variant ErrorCode and structured OgError (Seam 4 — RFC-00 §2.3, RFC-01 §3.3.2).
// Zero OrThrow / try* aliases: Tier 1 contract bugs throw OgError, Tier 2 returns T | null,
// Tier 3 external/IO/load/platform/net/restore returns Result<T, OgError>.

export type ErrorCode =
  | "DEAD_HANDLE"
  | "NOT_FOUND"
  | "ACCESS_DENIED"
  | "VIEW_BORROW_CONFLICT"
  | "OUT_OF_BOUNDS"
  | "RANGE_VIOLATION"
  | "SCHEMA_MISMATCH"
  | "PARSE_FAILED"
  | "IO_FAILED"
  | "PLATFORM_ERROR"
  | "NET_ERROR"
  | "INVALID_ARGUMENT"
  | "DETERMINISM_VIOLATION"
  | "INTERNAL";

/** Numeric wire-code -> canonical ErrorCode name mapping (matches `og_core::ErrorCode` #[repr(u32)]). */
const CODE_BY_ID: Readonly<Record<number, ErrorCode>> = {
  1: "DEAD_HANDLE",
  2: "NOT_FOUND",
  3: "ACCESS_DENIED",
  4: "VIEW_BORROW_CONFLICT",
  5: "OUT_OF_BOUNDS",
  6: "RANGE_VIOLATION",
  7: "SCHEMA_MISMATCH",
  8: "PARSE_FAILED",
  9: "IO_FAILED",
  10: "PLATFORM_ERROR",
  11: "NET_ERROR",
  12: "INVALID_ARGUMENT",
  13: "DETERMINISM_VIOLATION",
  99: "INTERNAL",
};

export function errorCodeFromId(id: number): ErrorCode {
  return CODE_BY_ID[id] ?? "INTERNAL";
}

export interface OgErrorData {
  readonly code: ErrorCode;
  readonly message: string;
  readonly hint?: string;
  readonly entity?: number;
  readonly component?: string;
  readonly system?: string;
}

/** Structured runtime/engine error thrown on Tier 1 contract violations and returned in Tier 3 `Result`. */
export class OgError extends Error {
  readonly code: ErrorCode;
  readonly hint: string | undefined;
  readonly entity: number | undefined;
  readonly component: string | undefined;
  readonly system: string | undefined;

  constructor(data: OgErrorData) {
    super(data.message);
    this.name = "OgError";
    this.code = data.code;
    this.hint = data.hint;
    this.entity = data.entity;
    this.component = data.component;
    this.system = data.system;
  }
}

export type OgResult<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly error: OgError };

export function okResult<T>(value: T): OgResult<T> {
  return { ok: true, value };
}

export function errResult<T = never>(error: OgError): OgResult<T> {
  return { ok: false, error };
}

/** Classifies a legacy wire refusal message into a structured `OgError` when needed. */
export function classifyRefusal(reason: string, fallbackCode: ErrorCode = "INVALID_ARGUMENT"): OgError {
  const lower = reason.toLowerCase();
  let code: ErrorCode = fallbackCode;
  if (lower.includes("took a column view") || lower.includes("is borrowed")) code = "VIEW_BORROW_CONFLICT";
  else if (lower.includes("not alive") || lower.includes("stale") || lower.includes("dead")) code = "DEAD_HANDLE";
  else if (lower.includes("did not declare") || lower.includes("access")) code = "ACCESS_DENIED";
  else if (lower.includes("below the minimum") || lower.includes("above the maximum")) code = "RANGE_VIOLATION";
  else if (lower.includes("determinism")) code = "DETERMINISM_VIOLATION";
  else if (lower.includes("not found") || lower.includes("no type named") || lower.includes("not a registered")) code = "NOT_FOUND";
  else if (lower.includes("schema") || lower.includes("layout")) code = "SCHEMA_MISMATCH";
  else if (lower.includes("parse") || lower.includes("snapshot")) code = "PARSE_FAILED";
  return new OgError({ code, message: reason });
}
