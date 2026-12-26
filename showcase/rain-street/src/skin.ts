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
    goal: { class: "text-lg text-fg" },
    note: { class: "rounded-sm bg-shade/60 px-5 py-4" },
    "note-kicker": { class: "text-sm tracking-widest text-accent-ink" },
    "note-text": { class: "text-lg leading-relaxed text-fg" },
    asked: { class: "text-lg text-fg-muted" },
    "ending-ground": { class: "bg-shade/80" },
    ending: { class: "text-xl leading-loose text-fg" },
    "pause-title": { class: "font-display text-4xl font-bold tracking-wider text-fg-strong" },
  },
};
