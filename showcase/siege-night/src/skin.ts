// The siege's skin: marks inked in bone and ember straight on the scene, as on
// a siege plan, with nothing behind them but a soft shade. The gate, the host,
// the trebuchets and the Bellbreaker are four different things in four
// different places. The menus are written in the same ink over the darkened field.
// hud.tsx and ui.tsx say what a piece shows and where it stands.
import type { Skin, SkinPart, UiFrame } from "@origingame/engine/ui";

const art = (name: string) => `base/ui/skin/${name}`;

/** The strip just lost waits, then drains; the ink itself drops at once. */
const LOST = "bg-[#e8dcc4]/80 transition-layout duration-500 delay-300 ease-out";
const DROP = "transition-layout duration-100 ease-out";
/** Bone letters that read over fire as over night. */
const INK = "font-title font-semibold text-[#efe4cd] text-stroke-2 text-stroke-black/70 text-shadow-lg";
const FIGURE = "font-title font-bold tabular-nums leading-none text-[#fbf1dc] text-stroke-2 text-stroke-black/75 text-shadow-lg";
/** A dark band that fades out at both ends, so a word reads over any sky. */
const BAND = "bg-gradient-to-r from-transparent via-[#080405]/85 to-transparent";
const FALL = "starting:opacity-0 starting:-translate-y-8 transition duration-500 ease-out";
const RISE = "starting:opacity-0 starting:translate-y-8 transition duration-500 ease-out";

/** How a beat comes: stamped on the screen, written from its start, or risen into place. */
const STAMP = "transition duration-150 ease-in data-waiting:opacity-0 data-waiting:scale-[1.7]";
const WRITTEN = "origin-left transition duration-300 ease-out data-waiting:opacity-0 data-waiting:scale-x-[0.1]";
const APPEAR = "transition duration-250 ease-out data-waiting:opacity-0 data-waiting:translate-y-3";

/** One stroke of the brush under a word, as wide as the word needs. */
const under = (name: string): UiFrame => ({ src: art(`stroke-${name}`), slice: 0, mode: "stretch", fill: true, layer: "under" });

/** A mark drawn whole. */
const mark = (name: string, size: readonly [number, number], more: Partial<SkinPart> = {}): SkinPart => ({ art: { src: art(name), size }, ...more });
/** A bar: one brush stroke, and the dark one it was drawn over. */
const stroke = (name: string): SkinPart => ({
  class: "h-full",
  frame: under("channel"),
  pieces: { fill: { class: DROP, image: art(`stroke-${name}`) }, trail: LOST, notch: "w-0.5 bg-[#0a0604]/85" },
});
/** A move: its mark, pale while it waits, with the seconds left on it. */
const move = (ground: string, icon: string, waits = "group-data-cooling/part:opacity-40", [wait, count] = ["text-4xl", "text-xl"]): SkinPart => ({
  class: ground,
  pieces: {
    icon: `${icon} object-contain transition-opacity duration-200 group-data-dim/part:opacity-35 ${waits}`,
    wait: `${FIGURE} ${wait}`,
    count: `${FIGURE} bottom-0 end-0 ${count}`,
    foot: "flex-col gap-y-1.5",
    name: `${INK} text-sm leading-none tracking-[0.06em] whitespace-nowrap`,
  },
});

export const SKIN: Skin = {
  feedback: { press: { haptic: "tap" }, confirm: { haptic: "tap" }, back: { haptic: "tick" } },
  timelines: {
    /** The killing blow is seen first; then the bell that still hangs is stamped over it. */
    victory: {
      emblem: { at: 1, class: STAMP, feedback: { haptic: "thud" } },
      title: { at: 1.2, class: WRITTEN },
      line: { at: 1.5, class: APPEAR },
      count: { at: 1.7, lasts: 0.6, class: APPEAR },
      orders: { at: 2.4, class: APPEAR },
    },
    defeat: {
      emblem: { at: 0.2, class: STAMP, feedback: { haptic: "thud" } },
      title: { at: 0.4, class: WRITTEN },
      line: { at: 0.6, class: APPEAR },
      count: { at: 0.8, lasts: 0.4, class: APPEAR },
      orders: { at: 1.1, class: APPEAR },
    },
  },
  parts: {
    /** What stands between the host and the city, as it stands: the gate, then the bell. */
    "gate-whole": mark("gate-whole", [316, 304], { class: FALL }),
    "gate-split": mark("gate-split", [316, 304]),
    "gate-broken": mark("gate-broken", [316, 304]),
    "bell-whole": mark("bell-whole", [284, 296]),
    "bell-cracked": mark("bell-cracked", [284, 296]),
    host: mark("host", [300, 328], { class: FALL }),
    "phase-past": mark("phase-past", [64, 64]),
    "phase-now": mark("phase-now", [64, 64]),
    "phase-next": mark("phase-next", [64, 64]),
    captain: mark("captain", [286, 312], { class: RISE }),
    name: { class: `${INK} text-[11px] leading-none tracking-[0.16em] uppercase` },
    figure: { class: `${FIGURE} text-xl` },
    "figure-small": { class: `${FIGURE} text-xs` },
    "boss-name": { class: `${INK} ${FALL} text-sm leading-none tracking-[0.2em] uppercase` },

    blood: stroke("red"),
    shield: stroke("olive"),
    ember: stroke("ember"),

    move: move("", "size-full"),
    /** The keep's trebuchets: spent, the mark itself says so. */
    engine: move("", "size-full", "group-data-cooling/part:opacity-80"),
    /** The same under a thumb, on a dark ground that says where to press. */
    thumb: move("rounded-full bg-[#0a0705]/50 inset-shadow-[0_0_8px_#efe4cd40]", "size-3/4", undefined, ["text-2xl", "text-xs"]),
    key: { class: "h-6 min-w-6 px-1", pieces: { label: `${INK} text-lg` } },

    /** A menu: its words in ink on the darkened field, the one the player is on over a stroke of red. */
    place: { class: `${INK} text-sm leading-none tracking-[0.24em] uppercase` },
    heading: { class: `${INK} text-6xl leading-none tracking-[0.06em]` },
    order: {
      class: "h-12 opacity-75 data-lit:opacity-100 active:scale-[0.98] transition duration-150 ease-out",
      states: { lit: under("red") },
      pieces: { label: `${INK} text-start whitespace-nowrap text-xl tracking-[0.12em]` },
    },

    /** A word across the field. */
    cue: { class: `${BAND} px-20 py-2.5 ${FALL}` },
    "cue-text": { class: "font-title text-base font-semibold tracking-[0.22em] uppercase text-[#ffcf7a] text-shadow-lg" },
    /** How the night ended: what became of the bell or the captain, and the fallen counted. */
    veil: { class: "bg-[#070405]/70 starting:opacity-0 transition duration-300" },
    triumph: { class: "transition duration-300 ease-in exit:opacity-0 exit:-translate-y-6" },
    "outcome-title": { class: `${INK} text-7xl leading-none tracking-[0.08em]` },
    "outcome-stroke": { frame: under("red") },
    "outcome-line": { class: `${BAND} px-16 py-2 text-center font-serif text-lg italic text-[#e6d6bd] text-shadow-lg` },
    "outcome-value": { class: `${FIGURE} text-4xl` },

    /** The title: the name over the besieged wall, and its order under it. */
    "mark-title": { class: `${INK} text-8xl leading-[0.95] tracking-[0.04em]` },
    "banner-line": { class: `${INK} text-base tracking-[0.2em]` },
    "title-sky": { class: "bg-gradient-to-br from-[#060405]/80 via-[#060405]/15 to-transparent" },

    /** What a thumb holds: a shield on a dark ground, an order's plate for a word, the pause. */
    stick: { pieces: { whole: "disabled:opacity-35", ring: "size-full rounded-full bg-[#0a0705]/40 inset-shadow-[0_0_10px_#efe4cd40]", knob: { image: art("shield") } } },
    "touch-button": { frame: under("red"), pieces: { whole: "disabled:opacity-35", label: "font-title text-base tracking-[0.16em] uppercase whitespace-nowrap text-[#fff0d2] text-shadow-lg" } },
    "touch-pause": { pieces: { bar: "w-1.5 h-4 rounded-xs bg-[#efe4cd] shadow-raise" } },

    /** Over the whole scene. */
    dying: { class: "inset-shadow-[0_0_140px_30px_#8c0d08d0] animate-pulse" },
    held: { class: "bg-[#070910]/50" },
    "held-side": { class: "bg-gradient-to-r from-[#050304]/90 via-[#050304]/40 to-transparent" },
  },
};

/** Pictures the HUD names itself: the moves' marks, and the trebuchet loaded and spent. */
export const ICON = {
  shove: art("shove"), set: art("set"), dash: art("dash"), pitch: art("pitch"),
  volley: art("volley"), standard: art("standard"), tolls: art("tolls"),
  loaded: art("engine-ready"), spent: art("engine-spent"),
} as const;
