// What every piece of the game's interface looks like: its painted parts, inks,
// type, states and motion, by the name a control or a `part="…"` asks for. The
// screens say what a piece shows and where it stands. A part left out is drawn
// in the engine's plain look, in the theme's colours.
//
// The look is the truck's own livery: flat vinyl decals in its three colours,
// solid and hard-edged, leaning as race lettering does (the screens lean whole
// groups, `-skew-x-12`), and the round plate of its door number.
import type { Skin } from "@origingame/engine/ui";

const CREAM = "#ede3d0", ORANGE = "#e4501b", INK = "#17150f";
const GROUND = { cream: "bg-[#ede3d0]", orange: "bg-[#e4501b]", ink: "bg-[#17150f]" };
const TYPE = { cream: "text-[#ede3d0]", orange: "text-[#e4501b]", ink: "text-[#17150f]" };
const FIGURES = "font-display text-trim text-shadow-none tabular-nums", LETTERS = `${FIGURES} uppercase`;
const STRIP = `${LETTERS} text-3xl phone:text-sm`;
const ENTRY = `${LETTERS} text-4xl phone:text-xl`;

export const SKIN: Skin = {
  theme: {
    colors: {
      accent: ORANGE, "accent-hover": "#f0652f", "accent-active": "#c44113", "accent-ink": "#f0703c", "accent-fg": INK,
      fg: CREAM, "fg-strong": CREAM, "fg-soft": "#d9cfbc", "fg-muted": "#b4aa97", "fg-subtle": "#8f8674",
      shade: INK, "layer-1": INK, "layer-2": "#24211a", focus: CREAM,
    },
  },
  parts: {
    // Strips: what it is on cream, how much on orange or black.
    "strip-label": { class: GROUND.cream },
    "strip-label-text": { class: `${STRIP} ${TYPE.ink}` },
    "strip-value": { class: GROUND.orange },
    "strip-value-text": { class: `${STRIP} ${TYPE.cream}` },
    "strip-dark": { class: GROUND.ink },
    "strip-dark-text": { class: `${STRIP} ${TYPE.cream}` },
    "strip-pressing": { class: GROUND.ink },
    "strip-pressing-text": { class: `${STRIP} ${TYPE.orange} animate-pulse` },

    // The door plate and the co-driver's symbols on it.
    plate: { class: `${GROUND.cream} rounded-full border-4 phone:border-2 border-[#17150f]` },
    "plate-grade": { class: `${LETTERS} text-4xl phone:text-2xl ${TYPE.ink}` },
    symbol: { class: "fill-[#17150f]" },
    "symbol-light": { class: "fill-[#ede3d0]" },
    "note-metres": { class: `${FIGURES} text-4xl phone:text-lg ${TYPE.cream}` },
    "note-later": { class: `${FIGURES} text-3xl ${TYPE.cream}` },
    count: { class: `${LETTERS} text-8xl phone:text-6xl ${TYPE.ink}` },

    // Speed and stage.
    speed: { class: GROUND.ink },
    "speed-value": { class: `${LETTERS} text-8xl phone:text-4xl ${TYPE.cream}` },
    "speed-unit": { class: `${FIGURES} text-2xl phone:text-sm ${TYPE.cream}` },
    tick: { class: "bg-[#3a362c]" },
    "tick-lit": { class: GROUND.orange },
    stage: { class: GROUND.cream },
    "stage-fill": { class: GROUND.orange },
    "stage-split": { class: `${GROUND.ink} border border-[#ede3d0]` },

    // Title, pause and results.
    "logo-light": { class: `${LETTERS} text-8xl phone:text-5xl ${TYPE.cream}` },
    "logo-dark": { class: `${LETTERS} text-8xl phone:text-5xl ${TYPE.ink}` },
    "stripe-cream": { class: GROUND.cream },
    "stripe-orange": { class: GROUND.orange },
    "stripe-dark": { class: GROUND.ink },
    "panel-dark": { class: GROUND.ink },
    "pause-title": { class: `${LETTERS} text-9xl phone:text-5xl ${TYPE.cream}` },
    "result-time": { class: `${LETTERS} text-7xl phone:text-4xl ${TYPE.cream}` },
    "medal-gold": { class: "fill-[#d39a1e]" },
    "medal-silver": { class: "fill-[#87919a]" },
    "medal-bronze": { class: "fill-[#a65f2c]" },
    scrim: { class: "bg-[#17150f]/50" },

    // Menus: a black decal a row, the one the player is at longer, in orange, with a cream end.
    "menu-entry": {
      class: `self-start w-72 phone:w-44 px-6 phone:px-4 phone:min-h-9 phone:py-1 ${GROUND.ink} data-lit:w-[22rem] phone:data-lit:w-56 data-lit:bg-[#e4501b] active:bg-[#c44113] transition-all duration-150 ease-out`,
      pieces: {
        label: `${ENTRY} ${TYPE.cream} group-data-lit/part:text-[#17150f]`,
        rule: `end-0 inset-y-0 w-2.5 ${GROUND.cream}`,
      },
    },
    "panel-entry": {
      class: "self-start w-80 phone:w-52 px-6 phone:px-4 phone:min-h-9 phone:py-1 border-b-2 border-[#ede3d0]/25 data-lit:w-[22rem] phone:data-lit:w-56 data-lit:bg-[#e4501b] data-lit:border-[#e4501b] active:bg-[#c44113] transition-all duration-150 ease-out",
      pieces: {
        label: `${ENTRY} ${TYPE.cream} group-data-lit/part:text-[#17150f]`,
        rule: `end-0 inset-y-0 w-2.5 ${GROUND.cream}`,
      },
    },

    // The settings: a black sheet, the row in hand on cream.
    page: {
      class: `${GROUND.ink} ${TYPE.cream}`,
      pieces: {
        veil: "bg-[#17150f]/80",
        kicker: `${LETTERS} text-lg ${TYPE.orange}`,
        title: `${LETTERS} ${TYPE.cream}`,
        "note-title": `${LETTERS} text-xl ${TYPE.orange}`,
        note: "text-base leading-relaxed text-[#d9cfbc]",
        back: "hover:bg-[#ede3d0]/15 active:bg-[#ede3d0]/25",
        "back-label": `${LETTERS} text-base ${TYPE.cream}`,
      },
    },
    row: {
      class: "border-b border-[#ede3d0]/15",
      pieces: {
        light: `${GROUND.cream} -skew-x-12 opacity-0 group-focus-within/part:opacity-100`,
        label: `${LETTERS} text-xl phone:text-base ${TYPE.cream} group-focus-within/part:text-[#17150f]`,
        line: "text-xs text-[#b4aa97]",
        value: `${LETTERS} text-lg ${TYPE.cream}`,
      },
    },
    slider: {
      class: "bg-[#8f8674]/60",
      pieces: {
        grip: "disabled:opacity-40",
        fill: GROUND.orange,
        thumb: `${GROUND.orange} border-2 border-[#17150f] -skew-x-12`,
        value: `${LETTERS} text-lg ${TYPE.cream} group-focus-within/part:text-[#17150f]`,
      },
    },
    switch: {
      class: `px-3 ${TYPE.cream}`,
      pieces: {
        word: `${LETTERS} text-lg ${TYPE.cream} group-focus-within/part:text-[#17150f]`,
        mark: "w-7 h-4 -skew-x-12 border-2 border-[#8f8674] group-data-selected/part:border-[#e4501b]",
        core: `size-full ${GROUND.orange} opacity-0 group-data-selected/part:opacity-100`,
      },
    },
    select: {
      class: "px-2",
      pieces: {
        value: `${LETTERS} text-lg ${TYPE.cream} group-focus-within/part:text-[#17150f]`,
        arrow: TYPE.orange,
      },
    },
    menu: { class: `${GROUND.ink} border-2 border-[#e4501b]` },
    "menu-item": { class: `px-3 py-2 font-display text-lg ${TYPE.cream} selected:text-[#e4501b] focus-visible:bg-[#ede3d0]/15 hover:bg-[#ede3d0]/15`, pieces: { check: `size-3.5 ${TYPE.orange}` } },
    "touch-pause": { class: `${GROUND.ink} -skew-x-12`, pieces: { bar: `w-1.5 h-5 ${GROUND.cream}`, whole: "disabled:opacity-35" } },
  },
};
