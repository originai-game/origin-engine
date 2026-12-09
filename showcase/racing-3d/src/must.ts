import type { Entity, Result, World } from "@origingame/engine";

/** A result's value, or a throw naming why there is none. */
export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The entity of this name, or a throw. */
export function named(world: World, name: string): Entity {
  const e = world.find(name);
  if (e === null) throw new Error(`no ${name}`);
  return e;
}
