// Only the TypeScript descriptor accepts names. The host and og.Vfx still
// receive the same short, declaration-ordered list of scalars.
import type { Entity, Result, VfxInfo, VfxSpawnDesc, World } from "@origingame/engine";
import { calls } from "./runtime.ts";
import { refused } from "./runtime/result.ts";

export function spawnVfx(world: World, desc?: VfxSpawnDesc): Result<Entity> {
  const w = world as unknown as { readonly id: number };
  if (!desc || (!desc.solo && !desc.mute && (desc.params === undefined || Array.isArray(desc.params)))) {
    return calls.vfx.spawn(w, desc) as Result<Entity>;
  }
  const { params = [], solo = [], mute = [], ...rest } = desc;
  const info = calls.vfx.info(w, desc.asset ?? 0) as Result<VfxInfo>;
  if (!info.ok) return info;
  const { params: names, switches, defaults } = info.value;
  const values: number[] = [];
  if (Array.isArray(params)) {
    if (params.length > 4) return refused("og.vfx.spawn: give at most four params");
    values.push(...params);
  } else {
    for (const [name, value] of Object.entries(params)) {
      const i = names.indexOf(name);
      if (i < 0) return refused(`og.vfx.spawn: unknown param '${name}'; declared: ${names.join(", ")}`);
      if (typeof value !== "number" || !Number.isFinite(Math.fround(value))) return refused(`og.vfx.spawn: '${name}' needs a finite scalar`);
      values[i] = value;
    }
  }
  for (const name of [...solo, ...mute]) {
    if (!switches.includes(name)) return refused(`og.vfx.spawn: '${name}' is not a when switch; declared: ${switches.join(", ")}`);
  }
  for (const name of switches) {
    const i = names.indexOf(name);
    if (mute.includes(name) || (solo.length && !solo.includes(name))) values[i] = 0;
    else if (solo.includes(name)) values[i] ??= 1;
  }
  // The native list defaults only a missing suffix. Never pad holes with
  // zero: that would silently change e.g. an amount before a muted switch.
  for (let i = 0; i < values.length; i++) {
    values[i] ??= defaults[i]!;
  }
  return calls.vfx.spawn(w, { ...rest, params: values }) as Result<Entity>;
}
