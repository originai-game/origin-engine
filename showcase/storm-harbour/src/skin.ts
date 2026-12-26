// What every piece of the game's interface looks like: its painted parts, inks,
// type, states and motion, by the name a control or a `part="…"` asks for. The
// screens say what a piece shows and where it stands. A part left out is drawn
// in the engine's plain look, in the theme's colours.
import type { Skin } from "@origingame/engine/ui";

export const SKIN: Skin = {
  theme: {},
  parts: {
    "title-ground": { class: "bg-linear-to-r from-shade/75 via-shade/40 to-transparent" },
    title: { class: "font-display text-5xl font-bold tracking-wider text-fg-strong" },
    "won-title": { class: "font-display text-5xl font-bold tracking-wider text-[#ffe3b0]" },
    "lost-title": { class: "font-display text-5xl font-bold tracking-wider text-[#e9eef5]" },
    ending: { class: "text-xl leading-relaxed text-fg-strong" },
    "hud-work": { class: "text-lg font-semibold text-fg-strong text-shadow-lg" },
    "hud-line": { class: "text-base text-fg-strong/85 text-shadow-lg" },
    "hud-alarm": { class: "text-base font-bold text-[#ff8a66] text-shadow-lg" },
    "hud-speed": { class: "font-display text-3xl font-bold text-fg-strong text-shadow-lg" },
    radio: { class: "rounded-md bg-shade/65 px-5 py-3" },
    "radio-line": { class: "text-base text-center text-fg-strong" },
    man: { class: "rounded-sm bg-shade/55 px-2 py-0.5 text-sm font-semibold text-[#ffd98a]" },
    "pause-title": { class: "font-display text-4xl font-bold tracking-wider text-fg-strong" },
  },
};
