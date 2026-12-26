import type { Result } from "@origingame/engine";

/** A Result's value; a refusal is a bug in the game, so it throws with the engine's reason. */
export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}
