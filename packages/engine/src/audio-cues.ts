// og.audio.defineCues and og.audio.cue (IDL `audio`, host false): a game's
// named sound cues, synthesised once (og.audio.createSynthSound) in the order
// given, so they play at once and their handles are the same on every launch
// and across restores, then played as presentation feedback
// (og.audio.playFeedback). The bank is a presentation store (og.ui.scope
// `og.audio.cues`), never world state.

import type { Sound, World } from "@origingame/engine";
import { calls, ui } from "./runtime.ts";

type W = { readonly id: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason: string };
type Done = { ok: true; value: undefined } | { ok: false; reason: string };

interface CueDesc {
  readonly pitch?: number;
  readonly gain?: number;
  readonly combo?: number;
}

function bank(world: World) {
  const scope = ui.scope(world as unknown as W, "og.audio.cues");
  return {
    scope,
    sounds: scope.writable<Record<string, number>>("sounds", {}),
    specs: scope.writable<Record<string, unknown>>("specs", {}),
  };
}

const synth = (world: World, spec: unknown) => calls.audio.createSynthSound(world as unknown as W, spec as never) as Got<Sound>;
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

export function defineCues(world: World, cues: Readonly<Record<string, unknown>>): void {
  const { scope, sounds, specs } = bank(world);
  specs.set({ ...(scope.get(specs) as Record<string, unknown>), ...cues });
  const current = scope.get(sounds) as Record<string, number>;
  let next: Record<string, number> | null = null;
  for (const name of Object.keys(cues)) {
    if (current[name] !== undefined) continue;
    const made = synth(world, cues[name]);
    if (!made.ok) continue;
    if (next === null) next = { ...current };
    next[name] = made.value as unknown as number;
  }
  if (next !== null) sounds.set(next);
}

export function cue(world: World, name: string, desc?: CueDesc): Done {
  const { scope, sounds, specs } = bank(world);
  const current = scope.get(sounds) as Record<string, number>;
  let handle = current[name] as unknown as Sound | undefined;
  if (handle === undefined) {
    const spec = (scope.get(specs) as Record<string, unknown>)[name];
    if (spec === undefined) return { ok: false, reason: `og.audio.cue: no cue '${name}' (og.audio.defineCues names them)` };
    const made = synth(world, spec);
    if (!made.ok) return { ok: false, reason: `og.audio.cue: '${name}': ${made.reason}` };
    handle = made.value;
    sounds.set({ ...current, [name]: made.value as unknown as number });
  }
  const combo = desc?.combo ?? 0;
  const comboScale = combo > 0 ? Math.min(2, Math.pow(1.06, Math.min(combo, 12))) : 1;
  const playbackRate = clamp((desc?.pitch ?? 1) * comboScale, 0.25, 4);
  const volume = clamp(desc?.gain ?? 1, 0, 2);
  return calls.audio.playFeedback(world as unknown as W, handle, { volume, playbackRate } as never) as Done;
}
