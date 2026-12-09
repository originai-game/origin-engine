// The cavern's composed effects (content/fx): loaded once at the start and
// played where something happens: a feature emits a cue, PlayFx spawns it
// (og.vfx.spawn, layered into the sprite order), and og.VfxEnded counts the
// bursts that played out.
import { og, bool, defineEvent, defineResource, defineSystem, f32, i32, u32, VfxAsset, type World } from "@origingame/engine";
import { LAYER, must } from "./state.ts";

const NAMES = ["dust", "hit", "poof", "pickup", "slash", "slam", "shrine", "shrine-glow", "victory", "fireflies", "leaves"] as const;
type FxName = (typeof NAMES)[number];

/** The effects' handles, in NAMES order, and how many bursts played to their end. */
export const Fx = defineResource("CavernFx", {
  dust: VfxAsset(), hit: VfxAsset(), poof: VfxAsset(), pickup: VfxAsset(), slash: VfxAsset(), slam: VfxAsset(),
  shrine: VfxAsset(), shrineGlow: VfxAsset(), victory: VfxAsset(), fireflies: VfxAsset(), leaves: VfxAsset(),
  ended: u32(),
});

type Handle = "dust" | "hit" | "poof" | "pickup" | "slash" | "slam" | "shrine" | "shrineGlow" | "victory" | "fireflies" | "leaves";
const field = (name: FxName): Handle => (name === "shrine-glow" ? "shrineGlow" : name);

export function startFx(world: World): void {
  const fx = must(world.resource(Fx));
  for (const name of NAMES) fx[field(name)] = must(og.load.vfx(world, `base/fx/${name}`));
}

/** An effect asked for at a point: played by PlayFx, so any system may ask without access to the effects. */
export const FxCue = defineEvent("CavernFxCue", { effect: u32(), x: f32(), y: f32(), mirror: bool(), layer: i32(), stay: bool() });

/** Play an effect at a point, in front of the creatures; `mirror` turns it to face left. */
export function burst(world: World, name: FxName, x: number, y: number, mirror = false, layer: number = LAYER.vfx): void {
  must(world.emit(FxCue, { effect: NAMES.indexOf(name), x, y, mirror, layer, stay: false }));
}

/** A looping effect that stays where it is put (fireflies, leaves, the woken shrine's glow). */
export function ambient(world: World, name: FxName, x: number, y: number, layer: number = LAYER.ambient): void {
  must(world.emit(FxCue, { effect: NAMES.indexOf(name), x, y, mirror: false, layer, stay: true }));
}

/** Plays the effects asked for (og.vfx.spawn, or a lasting og.Vfx) and counts the bursts that played out. */
export const PlayFx = defineSystem("PlayFx", { reads: [FxCue, og.VfxEnded], writes: [Fx, og.Vfx, og.Transform] }, (_q, _t, world) => {
  const fx = must(world.resource(Fx));
  for (const cue of world.events(FxCue)) {
    const asset = fx[field(NAMES[cue.effect]!)];
    const position = { x: cue.x, y: cue.y, z: 0 };
    if (cue.stay) {
      const e = must(world.spawn({ name: `ambient-${cue.effect}-${Math.round(cue.x)}`, position }));
      must(world.insert(e, og.Vfx, { asset, startTick: world.tick, layered: true, layer: cue.layer }));
    } else {
      must(og.vfx.spawn(world, { asset, position, quaternion: cue.mirror ? { x: 0, y: 1, z: 0, w: 0 } : { x: 0, y: 0, z: 0, w: 1 }, layered: true, layer: cue.layer }));
    }
  }
  for (const _ of world.events(og.VfxEnded)) {
    fx.ended += 1;
    og.assert.reachable("a burst plays out");
  }
});

/** The slash bursts playing now: live og.Vfx entities of the slash effect that have not ended. */
function slashesPlaying(world: World): number {
  const slash = must(world.resource(Fx)).slash;
  let playing = 0;
  for (const a of must(world.query({ with: [og.Vfx] })).archetypes()) for (let i = 0; i < a.count; i++) {
    const vfx = must(world.get(a.entity(i), og.Vfx));
    if (vfx.asset === slash && !vfx.ended) playing++;
  }
  return playing;
}

export function fxFacts(world: World) {
  return { fxEnded: must(world.resource(Fx)).ended, slashesPlaying: slashesPlaying(world) };
}
