// Everything the duel's HUD and the pause menu look like: the painted parts,
// where their openings are, their type and their motion. hud.tsx and ui.tsx
// say what a piece shows and where it stands, never how it looks.
import type { UiFrame } from "@origingame/engine/ui";

const art = (name: string) => `base/ui/skin/${name}`;

/** A picture drawn whole, and the rectangles left open in it (x0, y0, x1, y1), all in its own pixels. */
interface Plate {
  readonly src: string;
  readonly size: readonly [number, number];
  readonly open: Readonly<Record<string, readonly [number, number, number, number]>>;
}

/** The warden's lintel: his broken crown over the name, the long channel, the thin one under it. */
export const BOSS = {
  src: art("boss"),
  size: [1536, 389],
  open: { name: [475, 114, 1055, 172], health: [150, 193, 1380, 243], posture: [250, 267, 1290, 291], phase: [400, 306, 1136, 366] },
} as const satisfies Plate;

/** The knight's medallion and the two channels that grow out of it. */
export const VITALS = {
  src: art("vitals"),
  size: [1280, 476],
  open: { portrait: [82, 92, 377, 388], health: [403, 174, 1150, 247], stamina: [416, 281, 1093, 321] },
} as const satisfies Plate;

/** The leaf of the keep's gate with the war banner on it. */
export const GATE = { src: art("gate"), size: [750, 1400], open: { banner: [160, 346, 590, 1090] } } as const satisfies Plate;

/** Sockets: the ring or the rack an ability sits in. */
export const SOCKETS = {
  round: { src: art("socket-round"), size: [256, 256], open: { face: [46, 45, 209, 209] } },
  square: { src: art("socket-square"), size: [256, 256], open: { face: [42, 41, 215, 212] } },
} as const satisfies Record<string, Plate>;

/** An order's plate, cold and lit: the ends keep their shape, the middle stretches with the label. */
const plate = (name: string): UiFrame => ({ src: art(name), slice: [30, 180, 30, 180], width: [10, 60, 10, 60], contentInset: [0, 36, 0, 36], fill: true, layer: "under" });
export const ORDER = plate("order");
export const ORDER_LIT = plate("order-lit");

/** A key's plate: the studs in the middle keep their shape. */
export const KEYCAP: UiFrame = { src: art("keycap"), slice: [0, 40, 0, 40], centerWidth: 28, mode: "three-center", layer: "under" };

export const ART = {
  portrait: art("portrait"),
  blood: art("blood"),
  stamina: art("stamina"),
  cloth: art("combo"),
  divider: art("divider"),
  embers: art("embers"),
  flask: art("flask"),
  knives: art("knives"),
  kindle: art("icon-kindle"),
  lock: art("icon-lock"),
} as const;

/** Type, by what it says. */
export const TYPE = {
  boss: "font-title font-semibold tracking-[0.14em] uppercase text-[#ece2cf] text-shadow-lg",
  phase: "font-title text-sm font-bold tracking-[0.2em] uppercase text-[#ffcf7a] text-stroke-2 text-stroke-black/80 text-shadow-lg",
  figure: "font-title font-bold tabular-nums text-[#fff3dc] text-stroke-2 text-stroke-black/80 text-shadow-md",
  count: "font-title text-base font-bold tabular-nums text-[#fff3dc] text-stroke-2 text-stroke-black/90",
  wait: "font-title text-2xl font-bold tabular-nums text-[#fff3dc] text-shadow-lg",
  key: "font-title text-xs font-bold leading-none text-[#e9dcc3] text-trim",
  combo: "font-title text-4xl leading-none font-bold tabular-nums bg-gradient-to-b from-[#fff0bd] via-[#f0b545] to-[#a9601a] bg-clip-text text-transparent text-shadow-lg",
  comboLabel: "font-title text-[11px] font-semibold tracking-[0.2em] uppercase text-[#f5dfae] text-shadow-lg",
  place: "font-title tracking-[0.24em] uppercase text-[#f0c274] font-semibold text-shadow-lg",
  title: "font-title font-semibold tracking-[0.1em] uppercase bg-gradient-to-b from-[#fbf4e6] via-[#cfc3ae] to-[#7d7365] bg-clip-text text-transparent text-shadow-lg",
  order: "font-title tracking-[0.16em] uppercase text-[#a59c8d] group-data-lit/order:text-[#fff0d2] text-shadow-lg transition duration-150",
  damage: "font-title font-bold",
  damageStrong: "text-[#ffc552]",
} as const;

/** What a channel holds: the liquid, the strip just lost behind it and the bright edge it ends in. */
export const LIQUID = {
  lost: "bg-gradient-to-b from-[#f3e3b4] to-[#a98d55]",
  edge: "bg-gradient-to-b from-[#ffd9b0] via-[#ff7a52] to-[#a01a10]",
  staminaEdge: "bg-gradient-to-b from-[#eaf3cf] via-[#a9c47a] to-[#4c6130]",
  posture: "bg-gradient-to-b from-[#ffe1a0] via-[#e79a2c] to-[#8a4a0c]",
  /** The channel's rim falls on what is in it. */
  rim: "inset-shadow-[0_2px_5px_#000000b0]",
  notch: "bg-[#120706]/80",
} as const;

/** Grounds and light over the scene. */
export const LIGHT = {
  top: "bg-gradient-to-b from-[#060405]/75 to-transparent",
  bottom: "bg-gradient-to-t from-[#060405]/80 to-transparent",
  dying: "inset-shadow-[0_0_140px_30px_#8c0d08d0] animate-pulse",
  paused: "bg-[#070910]/50",
  pausedSide: "bg-gradient-to-r from-[#050304]/90 via-[#050304]/40 to-transparent",
  shade: "bg-[#050304]/80",
} as const;

/** How pieces arrive and answer. */
export const MOTION = {
  fall: "starting:opacity-0 starting:-translate-y-8 transition duration-500 ease-out",
  rise: "starting:opacity-0 starting:translate-y-8 transition duration-500 ease-out",
  gate: "starting:opacity-0 starting:-translate-y-16 transition duration-500 ease-spring",
  order: "scale-100 data-lit:scale-105 active:scale-[0.98] transition duration-150 ease-out",
  lit: "opacity-0 group-data-lit/order:opacity-100 transition duration-150",
  /** The strip just lost waits, then drains; the liquid itself drops at once. */
  drain: "transition-layout duration-500 delay-300 ease-out",
  drop: "transition-layout duration-100 ease-out",
} as const;
