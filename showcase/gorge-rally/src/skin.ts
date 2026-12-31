// What every piece of the game's interface looks like: its painted parts, inks,
// type, states and motion, by the name a control or a `part="…"` asks for. The
// screens say what a piece shows and where it stands. A part left out is drawn
// in the engine's plain look, in the theme's colours.
//
// The look is the car's own livery: flat vinyl decals in its three colours,
// solid and hard-edged, leaning as race lettering does (the screens lean whole
// groups, `-skew-x-12`), and the round plate of its door number.
import type { Skin } from "@origingame/engine/ui";

const WHITE = "#f1f2ec", ACID = "#cdf000", INK = "#0e0f10";
const GROUND = { white: "bg-[#f1f2ec]", acid: "bg-[#cdf000]", ink: "bg-[#0e0f10]" };
const TYPE = { white: "text-[#f1f2ec]", acid: "text-[#cdf000]", ink: "text-[#0e0f10]" };
const FIGURES = "font-display text-trim text-shadow-none tabular-nums", LETTERS = `${FIGURES} uppercase`;
const STRIP = `${LETTERS} text-3xl phone:text-sm`;
const ENTRY = `${LETTERS} text-4xl phone:text-xl`;

export const SKIN: Skin = {
  theme: {
    colors: {
      accent: ACID, "accent-hover": "#dcff1f", "accent-active": "#a5c200", "accent-ink": "#cdf000", "accent-fg": INK,
      fg: WHITE, "fg-strong": WHITE, "fg-soft": "#c9cbc4", "fg-muted": "#a2a49d", "fg-subtle": "#7b7d77",
      shade: INK, "layer-1": INK, "layer-2": "#1b1d1e", focus: WHITE,
    },
  },
  parts: {
    // Strips: what it is on white, how much on acid yellow or black.
    "strip-label": { class: GROUND.white },
    "strip-label-text": { class: `${STRIP} ${TYPE.ink}` },
    "strip-value": { class: GROUND.acid },
    "strip-value-text": { class: `${STRIP} ${TYPE.ink}` },
    "strip-dark": { class: GROUND.ink },
    "strip-dark-text": { class: `${STRIP} ${TYPE.white}` },
    "strip-pressing": { class: GROUND.ink },
    "strip-pressing-text": { class: `${STRIP} ${TYPE.acid} animate-pulse` },

    // The door plate and the co-driver's symbols on it.
    plate: { class: `${GROUND.white} rounded-full border-4 phone:border-2 border-[#0e0f10]` },
    "plate-grade": { class: `${LETTERS} text-4xl phone:text-2xl ${TYPE.ink}` },
    symbol: { class: "fill-[#0e0f10]" },
    "symbol-light": { class: "fill-[#f1f2ec]" },
    "note-metres": { class: `${FIGURES} text-4xl phone:text-lg ${TYPE.ink}` },
    "note-later": { class: `${FIGURES} text-3xl ${TYPE.white}` },
    count: { class: `${LETTERS} text-8xl phone:text-6xl ${TYPE.ink}` },

    // Speed and stage.
    speed: { class: GROUND.ink },
    "speed-value": { class: `${LETTERS} text-8xl phone:text-4xl ${TYPE.white}` },
    "speed-unit": { class: `${FIGURES} text-2xl phone:text-sm ${TYPE.white}` },
    tick: { class: "bg-[#33363a]" },
    "tick-lit": { class: GROUND.acid },
    stage: { class: GROUND.white },
    "stage-fill": { class: GROUND.acid },
    "stage-split": { class: `${GROUND.ink} border border-[#f1f2ec]` },

    // Title, pause and results.
    "logo-light": { class: `${LETTERS} text-8xl phone:text-5xl ${TYPE.white}` },
    "logo-dark": { class: `${LETTERS} text-8xl phone:text-5xl ${TYPE.ink}` },
    "stripe-white": { class: GROUND.white },
    "stripe-acid": { class: GROUND.acid },
    "stripe-dark": { class: GROUND.ink },
    "panel-dark": { class: GROUND.ink },
    "pause-title": { class: `${LETTERS} text-9xl phone:text-5xl ${TYPE.white}` },
    "result-time": { class: `${LETTERS} text-7xl phone:text-4xl ${TYPE.white}` },
    "medal-gold": { class: "fill-[#d39a1e]" },
    "medal-silver": { class: "fill-[#87919a]" },
    "medal-bronze": { class: "fill-[#a65f2c]" },
    scrim: { class: "bg-[#0e0f10]/50" },

    // Menus: a black decal a row, the one the player is at longer, in acid yellow, with a white end.
    "menu-entry": {
      class: `self-start w-72 phone:w-44 px-6 phone:px-4 phone:min-h-9 phone:py-1 ${GROUND.ink} data-lit:w-[22rem] phone:data-lit:w-56 data-lit:bg-[#cdf000] active:bg-[#a5c200] transition-all duration-150 ease-out`,
      pieces: {
        label: `${ENTRY} ${TYPE.white} group-data-lit/part:text-[#0e0f10]`,
        rule: `end-0 inset-y-0 w-2.5 ${GROUND.white}`,
      },
    },
    "panel-entry": {
      class: "self-start w-80 phone:w-52 px-6 phone:px-4 phone:min-h-9 phone:py-1 border-b-2 border-[#f1f2ec]/25 data-lit:w-[22rem] phone:data-lit:w-56 data-lit:bg-[#cdf000] data-lit:border-[#cdf000] active:bg-[#a5c200] transition-all duration-150 ease-out",
      pieces: {
        label: `${ENTRY} ${TYPE.white} group-data-lit/part:text-[#0e0f10]`,
        rule: `end-0 inset-y-0 w-2.5 ${GROUND.white}`,
      },
    },

    // The settings: a black sheet, the row in hand on white.
    key: {
      class: `${GROUND.white} data-pressed:bg-[#cdf000]`,
      pieces: { label: `font-display ${TYPE.ink} text-shadow-none` },
    },
    page: {
      class: `${GROUND.ink} ${TYPE.white}`,
      pieces: {
        veil: "bg-[#0e0f10]/80",
        kicker: `${LETTERS} text-lg ${TYPE.acid}`,
        title: `${LETTERS} ${TYPE.white}`,
        "note-title": `${LETTERS} text-xl ${TYPE.acid}`,
        note: "text-base leading-relaxed text-[#c9cbc4]",
        back: "hover:bg-[#f1f2ec]/15 active:bg-[#f1f2ec]/25",
        "back-label": `${LETTERS} text-base ${TYPE.white}`,
      },
    },
    row: {
      class: "border-b border-[#f1f2ec]/15",
      pieces: {
        light: `${GROUND.white} -skew-x-12 opacity-0 group-focus-within/part:opacity-100`,
        label: `${LETTERS} text-xl phone:text-base ${TYPE.white} group-focus-within/part:text-[#0e0f10]`,
        line: "text-xs text-[#a2a49d]",
        value: `${LETTERS} text-lg ${TYPE.white}`,
      },
    },
    slider: {
      class: "bg-[#7b7d77]/60",
      pieces: {
        grip: "disabled:opacity-40",
        fill: GROUND.acid,
        thumb: `${GROUND.acid} border-2 border-[#0e0f10] -skew-x-12`,
        value: `${LETTERS} text-lg ${TYPE.white} group-focus-within/part:text-[#0e0f10]`,
      },
    },
    switch: {
      class: `px-3 ${TYPE.white}`,
      pieces: {
        word: `${LETTERS} text-lg ${TYPE.white} group-focus-within/part:text-[#0e0f10]`,
        mark: "w-7 h-4 -skew-x-12 border-2 border-[#7b7d77] group-data-selected/part:border-[#cdf000]",
        core: `size-full ${GROUND.acid} opacity-0 group-data-selected/part:opacity-100`,
      },
    },
    select: {
      class: "px-2",
      pieces: {
        value: `${LETTERS} text-lg ${TYPE.white} group-focus-within/part:text-[#0e0f10]`,
        arrow: TYPE.acid,
      },
    },
    menu: { class: `${GROUND.ink} border-2 border-[#cdf000]` },
    "menu-item": { class: `px-3 py-2 font-display text-lg ${TYPE.white} selected:text-[#cdf000] focus-visible:bg-[#f1f2ec]/15 hover:bg-[#f1f2ec]/15`, pieces: { check: `size-3.5 ${TYPE.acid}` } },
    "touch-pause": { class: `${GROUND.ink} -skew-x-12`, pieces: { bar: `w-1.5 h-5 ${GROUND.white}`, whole: "disabled:opacity-35" } },
  },
};
