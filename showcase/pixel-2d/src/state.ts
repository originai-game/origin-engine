// The words every feature of the cavern shares: where the level stands,
// its draw order, its collision layers and its teams.
import { defineComponent } from "@origingame/engine";

/** The level map's top-left corner is at (0, LEVEL_TOP): row r's top edge is at y LEVEL_TOP - r (content/tiles/level.ts). */
export const LEVEL_TOP = 22;
/** The ground's height on the level's common surface row (17). */
export const GROUND = LEVEL_TOP - 17;
/** The level's width in cells; the arena's wall stands at its right end. */
export const LEVEL_WIDTH = 150;

/** Places along x the level and the game agree on (content/tiles/level.ts). */
export const PLACE = { start: 6, pitStart: 34, pitEnd: 46, lavaStart: 87, lavaEnd: 97, shrine: 100, rubble: 106, arena: 112, wall: 141 };

/** Sprite layers, back to front. Backdrops sit below Lighting2D's minLayer and stay as painted. */
export const LAYER = {
  sky: 0,
  mountains: 2,
  ruins: 4,
  forest: 6,
  lit: 10,
  ambient: 11,
  level: 12,
  props: 18,
  hangings: 19,
  rubble: 20,
  guardian: 21,
  lava: 22,
  creatures: 24,
  hero: 26,
  vfx: 30,
} as const;

/** Collision layers (og.Collider.layers bits). */
export const BIT = {
  /** The level's solid tiles, the vault's, the platforms and the rubble's blocker. */
  solid: 1,
  /** The bridge's planks: one-way for the runners' controllers. */
  oneWay: 2,
  /** The runners. */
  runner: 4,
  /** Loose bodies: crates, the see-saw, rubble pieces. */
  body: 8,
  /** The rubble heap's ground. */
  rubble: 16,
  /** Trigger zones: the shrine, the arena, the slimes' touch. */
  sensor: 32,
} as const;

/** og.PlayerInput.buttons bits (src/input.ts packs them, the runners read them). */
export const BUTTON = { jump: 1, jumpHeld: 2, dash: 4, slash: 8, down: 16, use: 32 } as const;

/** og.HitVolume / og.HurtVolume teams. */
export const TEAM = { runners: 1, cavern: 2 } as const;

/** A result's value; a refusal is a bug in the game, thrown with its reason. */
export function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** What a checkpoint keeps (src/checkpoint.ts): the runners and what is theirs, the embers lying about, the slimes. */
export const Kept = defineComponent("CavernKept", {});
