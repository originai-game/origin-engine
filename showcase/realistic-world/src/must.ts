import type { Result } from "@origingame/engine";

/** The value of a call that cannot fail in this game; a failure is a bug, thrown. */
export function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}
