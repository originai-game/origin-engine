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
    count: { class: "font-display text-8xl font-bold text-fg-strong" },
    note: { class: "bg-shade/55 rounded-md" },
    "note-call": { class: "font-display text-3xl font-bold text-fg-strong" },
    "note-metres": { class: "text-lg text-fg-muted tabular-nums" },
    split: { class: "font-display text-2xl font-bold text-accent" },
    stage: { class: "bg-shade/55 rounded-full" },
    "stage-fill": { class: "bg-accent rounded-full" },
    result: { class: "bg-shade/60 rounded-lg" },
    "result-label": { class: "text-lg text-fg-muted" },
    "result-value": { class: "font-display text-xl font-bold text-fg-strong tabular-nums" },
    "medal-gold": { class: "font-display text-2xl font-bold text-[#f0c04c]" },
    "medal-silver": { class: "font-display text-2xl font-bold text-[#cfd6dc]" },
    "medal-bronze": { class: "font-display text-2xl font-bold text-[#cd8b53]" },
    "medal-none": { class: "text-xl text-fg-muted" },
    "pause-title": { class: "font-display text-4xl font-bold tracking-wider text-fg-strong" },
  },
};
