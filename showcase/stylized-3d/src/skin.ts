// The shrine's skin: indigo ink, petal pink, and every art in a round seal.
import type { Skin } from "@origingame/engine/ui";

export const SKIN: Skin = {
  theme: {
    radius: { panel: 12 },
    colors: {
      accent: "#f9a8d4",
      "accent-hover": "#fbcfe8",
      "accent-active": "#f472b6",
      "accent-fg": "#2a0a1c",
      "accent-ink": "#fbcfe8",
      focus: "#f9a8d4",
      shade: "#161026",
      "layer-1": "#1c132a",
      "fg-strong": "#faf4e8",
    },
  },
  parts: {
    seal: {
      class: "rounded-full border-2 border-accent",
      pieces: {
        icon: "size-full object-cover transition duration-150 group-data-dim/part:opacity-40",
        shade: "bg-shade/75",
        wait: "text-sm font-mono font-bold tabular-nums text-fg",
        name: "text-xs font-semibold text-fg-soft",
      },
    },
  },
};
