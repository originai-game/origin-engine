// Shared session request/event wire contract between `session-pool.ts`,
// `session-worker.ts`, `session-client.ts`, and `og-cli/src/commands/session.rs`.

export type SessionRequest = {
  kind: "run" | "ui";
  build: string;
  cwd: string;
  argv: string[];
  env: Record<string, string>;
};

export type SessionEvent =
  | { event: "accepted" | "busy" }
  | { event: "stdout" | "stderr"; text: string }
  | { event: "exit"; code: number }
  | { event: "rejected"; reason: string };

/** Flags that require a dedicated process rather than the resident session pool.
 * Kept in exact parity with `REJECTED_SESSION_FLAGS` in `crates/og-cli/src/commands/session.rs`. */
export const REJECTED_SESSION_FLAGS = [
  "--handoff",
  "--port",
  "--project",
  "--realtime",
  "--restore",
  "--room",
  "--shared",
  "--shared-token-file",
  "--trace-append",
  "--watch",
  "--watch-refresh",
] as const;

export function parseSessionRequest(value: unknown): SessionRequest {
  if (
    typeof value !== "object" ||
    value === null ||
    !("build" in value) ||
    !("cwd" in value) ||
    !("argv" in value) ||
    !("env" in value)
  ) {
    throw new Error("expected build, cwd, argv and env");
  }
  const kind = "kind" in value ? value.kind : "run";
  if (kind !== "run" && kind !== "ui") throw new Error("unknown session command kind");
  const { build, cwd, argv, env } = value;
  if (
    typeof build !== "string" ||
    typeof cwd !== "string" ||
    !Array.isArray(argv) ||
    !argv.every((arg): arg is string => typeof arg === "string")
  ) {
    throw new Error("invalid session request");
  }
  if (typeof env !== "object" || env === null) throw new Error("invalid environment");
  const environment: Record<string, string> = {};
  for (const [key, val] of Object.entries(env)) {
    if (typeof val !== "string") throw new Error("invalid environment value");
    environment[key] = val;
  }
  if (argv.some((arg) => (REJECTED_SESSION_FLAGS as readonly string[]).includes(arg))) {
    throw new Error("interactive, shared, restore, project and trace-append runs use a dedicated process");
  }
  return { kind, build, cwd, argv, env: environment };
}
