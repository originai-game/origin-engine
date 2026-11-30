// Stable game server error codes matching crates/og-api/api/server.rs.

export const SERVER_ERROR_CODES = [
  "offline",
  "timeout",
  "invalid",
  "unauthorized",
  "not_found",
  "conflict",
  "too_large",
  "rate_limited",
  "unavailable",
  "failed",
] as const;

export type ServerErrorCode = (typeof SERVER_ERROR_CODES)[number];

const RETRYABLE_SET: ReadonlySet<string> = new Set([
  "offline",
  "timeout",
  "unavailable",
  "rate_limited",
]);

export function isRetryableServerError(code: string): boolean {
  return RETRYABLE_SET.has(code);
}

/** Structured refusal thrown inside game server queries, mutations or actions. */
export class ServerError extends Error {
  readonly code: ServerErrorCode;
  readonly retryable: boolean;

  constructor(code: ServerErrorCode, message: string, retryable?: boolean) {
    super(message);
    this.name = "ServerError";
    this.code = code;
    this.retryable = retryable ?? isRetryableServerError(code);
  }
}
