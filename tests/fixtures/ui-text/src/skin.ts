import type { Skin } from "@origingame/engine/ui";

/** The case's own pieces; the controls keep the engine's plain look. */
export const SKIN: Skin = {
  parts: {
    title: { class: "text-4xl text-fg" },
    page: { class: "bg-layer-1" },
    "page-title": { class: "text-lg text-fg" },
    note: { class: "text-sm text-fg-muted" },
    entry: { class: "text-sm text-fg" },
    "entry-line": { class: "text-xs text-fg-muted" },
  },
};
