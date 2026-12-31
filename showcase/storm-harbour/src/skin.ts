// What every piece of the game's interface looks like. Each is something off
// this lifeboat: painted plates held by screws, reflective tape, the dial and
// the compass in the wheelhouse, a locker door. The screens say what a piece
// shows and where it stands.
import type { Skin, SkinPart, UiFrame } from "@origingame/engine/ui";

const art = (name: string) => `base/ui/${name}`;

/** The lettering on the boat, a stencil and a Chinese face as square as it; sentences keep the plain face. */
const LETTERS = "font-[Big_Shoulders_Stencil,ZCOOL_QingKe_HuangYou] uppercase";
/** In cream paint, and black on enamel and tape. */
const STENCIL = `${LETTERS} text-[#f3ead6]`;
const BLACK = `${LETTERS} text-[#1b1916] text-shadow-none`;
const PLAIN = "font-sans text-[#f3ead6] text-shadow-lg";

/** A plate with its screws: the ends keep their shape, the middle stretches with the words. `k` is its size. */
const plate = (name: string, k = 1): UiFrame => ({
  src: art(name), slice: [40, 100, 40, 100], width: [11 * k, 28 * k, 11 * k, 28 * k], contentInset: [0, 30 * k, 0, 30 * k], fill: true, layer: "under",
});
const enamel: UiFrame = { src: art("enamel"), slice: [60, 70, 60, 70], width: [18, 21, 18, 21], contentInset: [0, 26, 0, 26], fill: true, layer: "under" };
const tape: UiFrame = { src: art("tape"), slice: [20, 30, 20, 30], width: [5, 8, 5, 8], contentInset: [0, 10, 0, 10], fill: true, layer: "under" };

/** An order: bare steel until the player is on it, then the boat's orange with a life ring. */
const order: SkinPart = {
  class: "h-14 active:translate-y-px transition duration-100",
  frame: plate("steel"),
  states: { lit: plate("plate") },
  pieces: {
    label: `${STENCIL} ps-13 text-3xl whitespace-nowrap`,
    mark: { image: art("ring"), class: "start-8 inset-y-0 my-auto size-10 z-10" },
  },
};

const picture = (name: string, size: readonly [number, number]): SkinPart => ({ art: { src: art(name), size } });

export const SKIN: Skin = {
  theme: {},
  parts: {
    // At sea.
    job: { class: "flex-row items-center", frame: plate("plate", 0.8) },
    "job-words": { class: `${STENCIL} whitespace-nowrap` },
    tape: { class: "h-6 flex-row items-center justify-center", frame: tape },
    "tape-words": { class: `${BLACK} text-lg tabular-nums whitespace-nowrap` },
    buoy: picture("ring", [192, 189]),
    "buoy-empty": picture("ring-empty", [192, 189]),
    clock: { class: `${STENCIL} text-3xl tabular-nums text-shadow-lg` },
    "clock-short": { class: `${STENCIL} text-3xl tabular-nums text-[#ff7a3c] text-shadow-lg` },
    alarm: { class: `${PLAIN} text-lg text-[#ff9a68]` },
    compass: {
      class: "relative h-12 justify-center",
      frame: { src: art("compass"), slice: [30, 90, 30, 90], width: [10, 30, 10, 30], contentInset: [4, 36, 5, 36], fill: true, layer: "under" },
      pieces: {
        // On the brass under the card, clear of a mark that lies dead ahead.
        caret: "absolute z-10 inset-x-0 mx-auto bottom-0 w-2 h-1.5 bg-[#ff5410]",
        // A letter fades out before the frame would cut it.
        strip: "mask-[linear-gradient(90deg,transparent_5%,black_22%,black_78%,transparent_95%)]",
        letter: `${STENCIL} text-base leading-none`,
        "letter-minor": `${STENCIL} text-sm leading-none text-[#f3ead6]/80`,
        tick: "w-px h-1.5 bg-[#f3ead6]/70",
        "tick-major": "w-px h-3 bg-[#f3ead6]",
        mark: "size-8 bg-[#151515]",
        "mark-wreck": { image: art("mark-wreck") },
        "mark-man": { image: art("mark-man") },
        "mark-light": { image: art("mark-light") },
        "mark-home": { image: art("mark-home") },
        behind: "opacity-60",
      },
    },
    dial: { art: { src: art("dial"), size: [640, 645], face: { speed: [0, 2, 640, 642], hull: [195, 438, 445, 688], "hull-words": [230, 492, 410, 560] } } },
    speed: { pieces: { track: "border-transparent", fill: "border-transparent", needle: { image: art("needle") } } },
    hull: { pieces: { track: "border-[#1b1916]/30", fill: "border-[#e8500f]" } },
    "hull-words": { class: `${BLACK} leading-none` },
    radio: { class: "starting:opacity-0 starting:translate-y-3 transition duration-200 ease-out", art: { src: art("radio"), size: [1500, 159], face: { words: [310, 14, 1400, 145] } } },
    "radio-upright": { class: "py-2 starting:opacity-0 starting:translate-y-3 transition duration-200 ease-out", frame: plate("plate", 0.8) },
    "radio-words": { class: "font-sans leading-tight text-center text-shadow-none text-[#fbf3e2]" },
    haul: { class: "h-16 flex-col justify-center gap-2", frame: plate("steel") },
    "haul-words": { class: `${STENCIL} text-lg text-center whitespace-nowrap` },
    "haul-bar": { class: "bg-black/60", pieces: { fill: "bg-[#ff5410] transition-layout duration-100", notch: "w-px bg-black/60" } },
    man: picture("mark-man", [100, 100]),
    key: { class: "min-w-7 h-7 px-2", frame: { src: art("keycap"), slice: 16, width: 5, contentInset: 0, fill: true, layer: "under" }, pieces: { label: "font-sans text-sm text-[#1b1916] text-shadow-none" } },
    "key-hints": { pieces: { label: `${PLAIN} text-base` } },

    "touch-pause": { class: "rounded-none bg-transparent border-0 shadow-none", frame: { ...enamel, contentInset: 0 }, pieces: { bar: "w-2 h-6 bg-[#1b1916]" } },

    // The title.
    "title-ground": { class: "bg-linear-to-r from-[#0a0d11]/75 via-[#0a0d11]/25 to-transparent" },
    logo: picture("logo", [1000, 431]),
    "logo-zh": picture("logozh", [1000, 312]),
    band: picture("band", [1500, 151]),
    order,
    "menu-entry": { class: "ps-4 transition duration-100", pieces: { label: `${STENCIL} text-lg group-data-lit/part:text-[#ff7a3c]` } },

    // Paused: the locker door, its orders stencilled on the paint and the chosen one on enamel.
    "pause-ground": { class: "bg-[#07090c]/60" },
    door: {
      class: "starting:-translate-x-full transition duration-200 ease-out",
      art: { src: art("door"), size: [1000, 1939], short: [0, 60, 1000, 1240], face: { title: [180, 130, 940, 400], orders: [150, 640, 950, 1500] } },
    },
    "door-title": { class: `${STENCIL} leading-none` },
    "door-order": {
      class: "h-18 active:translate-y-px transition duration-100",
      states: { lit: enamel },
      pieces: {
        label: `${STENCIL} ps-4 text-4xl whitespace-nowrap group-data-lit/part:ps-18 group-data-lit/part:text-[#1b1916] group-data-lit/part:text-shadow-none`,
        mark: { image: art("ring"), class: "start-5 inset-y-0 my-auto size-10 z-10" },
      },
    },

    // The end of the night.
    "end-ground": { class: "bg-linear-to-r from-[#0a0d11]/85 via-[#0a0d11]/40 to-transparent" },
    won: { class: "flex-col gap-2 py-5", frame: plate("plate", 2.4) },
    lost: { class: "flex-col gap-2 py-5", frame: plate("steel", 2.4) },
    "end-title": { class: `${STENCIL} leading-none whitespace-nowrap` },
    "end-line": { class: `${PLAIN} text-xl leading-snug` },
    tally: { class: "h-18 flex-row items-center gap-6", frame: enamel },
    "tally-words": { class: `${BLACK} text-3xl whitespace-nowrap tabular-nums` },
    "tally-rule": { class: "w-0.5 h-10 bg-[#1b1916]/80" },

    // The settings, on dark steel.
    scrim: { class: "bg-[#07090c]/60" },
    page: {
      class: "bg-[#101417]/92",
      pieces: {
        kicker: "font-sans text-sm tracking-widest uppercase text-[#ff7a3c]",
        title: STENCIL,
        "note-title": `${STENCIL} text-lg`,
        note: "font-sans text-base leading-relaxed text-[#cfc7b6]",
        back: "active:translate-y-px",
        "back-label": "font-sans text-base text-[#f3ead6]",
      },
    },
    row: {
      class: "border-b border-[#f3ead6]/12",
      pieces: {
        light: "bg-[#ff5410]/15 opacity-0 group-hover/part:opacity-60 group-focus-within/part:opacity-100 transition duration-100",
        mark: "w-1 h-6 bg-[#ff5410] opacity-0 group-focus-within/part:opacity-100",
        label: "font-sans text-lg text-[#cfc7b6] group-focus-within/part:text-[#f3ead6]",
        line: "font-sans text-sm leading-snug text-[#cfc7b6]",
      },
    },
    slider: {
      class: "bg-[#f3ead6]/25",
      pieces: { grip: "disabled:opacity-40", fill: "bg-[#ff5410]", thumb: "bg-[#f3ead6] group-focus-visible/part:scale-110 transition duration-100", bubble: "hidden", value: "font-sans text-base tabular-nums text-[#f3ead6]" },
    },
    switch: {
      class: "py-1.5 px-3 transition duration-100",
      pieces: { word: "font-sans text-base text-[#cfc7b6] group-data-selected/part:text-[#ff7a3c]", mark: "w-5 h-5 border-2 border-[#cfc7b6]", core: "size-2.5 bg-[#ff5410] opacity-0 group-data-selected/part:opacity-100" },
    },
    select: { class: "px-2.5 transition duration-100", pieces: { arrow: "text-[#f3ead6]", value: "font-sans text-base text-[#f3ead6]" } },
    menu: { class: "p-1 bg-[#1b2125] border border-[#f3ead6]/25" },
    "menu-item": { class: "px-3 py-2 font-sans text-base text-[#cfc7b6] hover:bg-[#ff5410]/25 focus-visible:bg-[#ff5410]/25 selected:text-[#f3ead6]", pieces: { check: "size-3.5 text-[#ff7a3c]" } },
  },
};
