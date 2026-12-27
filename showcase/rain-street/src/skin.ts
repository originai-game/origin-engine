// What every piece of the game's interface looks like, by the name a control or
// a `part="…"` asks for. It is all the inspector's own paper: his record sheet,
// his notebook, a luggage tag, a torn strip; ink is what he wrote, red pencil is
// what he marks, chalk is what is written straight on the night.
import type { Skin, UiFrame } from "@origingame/engine/ui";

/** Four numbers clockwise from the top: cuts in the picture's pixels, borders in CSS px. */
type Sides = readonly [number, number, number, number];
const paper = (src: string, slice: Sides, width: Sides, short: Sides, inset?: Sides): UiFrame => ({ src, slice, width, short, contentInset: inset, fill: true, layer: "under" });
const mark = (src: string): UiFrame => ({ src, slice: 1, mode: "stretch", contentInset: 0, layer: "under", fill: true });

/** The line he underlines with, on what the player is at. */
const UNDERLINE = "border-b-2 border-transparent data-lit:border-accent/80 transition duration-100";
const RULE = "border-b border-[#7f8fa8]/45";
/** Ink has no shadow, which text over the scene is given. */
const COMING = "text-shadow-none transition duration-200 ease-out starting:opacity-0 starting:translate-y-3 exit:opacity-0";

export const SKIN: Skin = {
  theme: {
    colors: {
      fg: "#1f2530", "fg-strong": "#1b2c63", "fg-soft": "#333845", "fg-muted": "#6b614d", "fg-subtle": "#7d725c",
      accent: "#b3231d", "accent-ink": "#a81f1a", "accent-fg": "#f3e6c8", focus: "#b3231d", tint: "#3a2f1c",
      danger: "#b3231d", "danger-soft": "#a81f1a",
    },
  },
  parts: {
    scrim: { class: "bg-black/45" },

    // Papers. Their pictures keep their edges, holes and pins at any size.
    sheet: { class: COMING, frame: paper("base/ui/sheet", [215, 50, 60, 120], [119, 28, 33, 66], [52, 16, 18, 38]) },
    form: { class: COMING, frame: paper("base/ui/form", [90, 90, 60, 120], [56, 56, 37, 74], [28, 28, 18, 38], [34, 44, 26, 84]) },
    spread: { class: COMING, frame: paper("base/ui/spread", [60, 70, 60, 70], [42, 49, 42, 49], [20, 24, 20, 24], [40, 48, 36, 52]) },
    slip: { class: COMING, frame: paper("base/ui/slip", [80, 50, 60, 80], [30, 19, 23, 30], [22, 14, 16, 22], [40, 20, 28, 42]) },
    strip: { class: `${COMING} drop-shadow-md`, frame: paper("base/ui/strip", [40, 40, 40, 40], [13, 13, 13, 13], [9, 9, 9, 9], [8, 20, 8, 20]) },

    // Writing.
    name: { class: "text-shadow-none font-display text-fg-strong" },
    heading: { class: "font-display text-fg-strong" },
    subheading: { class: "font-display text-fg-strong border-b-2 border-accent/70" },
    words: { class: "text-shadow-none text-fg" },
    asked: { class: "text-shadow-none text-fg-muted" },
    number: { class: "text-shadow-none text-accent-ink" },
    "note-kicker": { class: "text-shadow-none text-accent-ink" },
    goal: { class: "text-shadow-none text-fg" },
    neon: { class: "font-display text-[#ffd9d6] text-shadow-[0_0_14px_#ff2b2b]" },
    photo: { class: "shadow-md" },

    choice: {
      class: `relative min-h-11 ps-2 pe-3 py-1 data-compact:min-h-9 data-compact:py-0.5 ${RULE} disabled:opacity-45`,
      states: { lit: mark("base/ui/ring") },
      pieces: { text: "text-shadow-none leading-snug text-fg group-data-visited/part:text-fg-muted", reason: "text-sm text-fg-subtle", kind: "text-shadow-none text-xl text-accent-ink" },
    },
    "key-badge": { pieces: { label: "text-shadow-none text-xl text-accent-ink" } },
    key: { class: "min-w-8 min-h-8", frame: mark("base/ui/dot"), pieces: { label: "text-shadow-none text-accent-ink" } },
    "key-chalk": { class: "min-w-8 min-h-8", frame: mark("base/ui/chalk"), pieces: { label: "text-[#eef0ea] text-shadow-md" } },
    "key-hints": { class: "rounded-full bg-black/40 px-4 py-1", pieces: { label: "text-lg text-[#eef0ea] text-shadow-md" } },
    prompt: { class: "min-h-11 drop-shadow-md", frame: paper("base/ui/tag", [40, 30, 40, 190], [11, 8, 11, 50], [11, 8, 11, 50], [4, 18, 4, 54]), pieces: { label: "text-shadow-none text-lg text-fg whitespace-nowrap" } },

    field: {
      class: "bg-transparent rounded-none border-0 border-b-2 border-fg/55 focus-visible:border-accent focus-visible:outline-0 ps-2 pe-2 py-1 text-xl short:text-base text-fg caret-accent disabled:opacity-40",
      pieces: { label: "hidden", count: "hidden", hint: "text-sm text-fg-subtle", error: "text-sm text-danger" },
    },
    button: { class: `text-fg disabled:opacity-40 ${UNDERLINE}`, pieces: { label: "text-xl short:text-base text-fg group-data-lit/part:text-accent-ink" } },
    stamp: { class: "-rotate-6 disabled:opacity-35 transition duration-100 data-lit:scale-105 active:scale-95", frame: mark("base/ui/stamp"), pieces: { label: "font-display text-accent-ink text-4xl short:text-2xl" } },
    sealed: { class: "rotate-6", frame: mark("base/ui/stamp") },
    "sealed-word": { class: "font-display text-accent-ink" },

    "menu-entry": {
      class: "ps-12",
      pieces: {
        label: "text-2xl short:text-lg text-fg group-data-minor/part:text-xl group-data-minor/part:text-fg-muted group-data-lit/part:text-accent-ink",
        mark: { class: "start-0 w-10 h-4", image: "base/ui/arrow" },
        rule: "start-12 bottom-1 w-28 h-0.5 bg-accent/70 rounded-full",
      },
    },

    suspects: {},
    suspect: { class: "disabled:opacity-40" },
    "suspect-name": { class: "text-fg group-data-lit/part:text-accent-ink" },

    row: {
      class: RULE,
      pieces: {
        label: "text-lg text-fg group-focus-within/part:text-accent-ink",
        line: "text-sm text-fg-subtle",
        value: "text-lg text-fg-muted",
      },
    },
    slider: {
      class: "bg-fg/35",
      pieces: { grip: "", fill: "bg-accent", thumb: "bg-fg-strong rounded-full group-hover/part:bg-accent group-focus-visible/part:bg-accent", value: "text-lg text-fg" },
    },
    switch: {
      class: "px-3 text-fg",
      pieces: { word: "text-lg text-fg group-data-lit/part:text-accent-ink", mark: "size-5 border-2 border-fg/60 rounded-xs", core: "size-3 bg-accent opacity-0 group-data-selected/part:opacity-100" },
    },
    select: {
      class: "border-b-2 border-fg/45 hover:border-accent focus-visible:border-accent focus-visible:outline-0",
      pieces: { arrow: "text-accent-ink disabled:opacity-30", value: "text-lg short:text-base text-fg data-empty:text-fg-subtle", error: "text-sm text-danger" },
    },
    menu: { class: "bg-[#e6d7b5] border border-[#8d7a55] shadow-lg p-1 transition duration-150 starting:opacity-0 exit:opacity-0" },
    "menu-item": { class: "px-3 py-1.5 text-lg short:text-base text-fg hover:bg-accent/12 focus-visible:bg-accent/12 selected:text-accent-ink", pieces: { check: "size-4 text-accent-ink" } },

    loading: { class: "h-1 rounded-full bg-white/15", pieces: { fill: "bg-[#ff4a43] rounded-full" } },
    "loading-night": { class: "bg-[#07090d]" },
    "loading-line": { class: "text-shadow-none text-[#cfd3cc]" },

    "touch-pause": { class: "rounded-full bg-black/45", pieces: { bar: "w-1.5 h-5 rounded-sm bg-[#eef0ea]" } },
  },
};
