// The words every feature of the farm shares: the map's place in the
// world, a texel's size, the draw layers and the input bits.
import type { CommandHandler } from "@origingame/engine";
import { MAP } from "./art.ts";

/** A tile is a world unit and 16 texels; a texel three screen pixels at 960x540. */
export const TEX = 1 / 16;

/** The farm map's top-left corner is at (0, MAP.h): row r's centre is at y MAP.h - r - 0.5. */
export const rowY = (r: number) => MAP.h - r - 0.5;
/** The map row of a world y. */
export const rowOf = (y: number) => Math.floor(MAP.h - y);

/** Sprite layers, back to front; everything standing on the farm sorts by its feet in `ground`. */
export const LAYER = { map: -10, soil: -5, ground: 0, birds: 20 } as const;

/** og.PlayerInput.buttons bits (src/input.ts packs them). */
export const BUTTON = { run: 1 } as const;

/** The seats of a farm: two farmers. */
export const SEATS = 2;

/** A result's value; a refusal is a bug in the game, thrown with its reason. */
export function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The goods table: seeds and crops (content/goods/goods.ts, src/goods.ts). */
export const GOODS = "base/goods/goods";

/** A command a feature registers for the command channel (tests, the probe, a host): its help and its handler. */
export type Command = { readonly usage: string; readonly doc: string; readonly run: CommandHandler };
