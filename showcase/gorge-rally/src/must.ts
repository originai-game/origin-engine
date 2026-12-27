import type { Result } from "@origingame/engine";

/** The value of a result, or a throw that names why it was refused. */
export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.hint ? `${r.reason} (${r.hint})` : r.reason);
  return r.value;
}
