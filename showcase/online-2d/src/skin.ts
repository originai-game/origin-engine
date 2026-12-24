// The farm's skin: warm cedar-wood panels, lamp-gold accent, parchment cream
// text, and the parts drawn its own way. ui.tsx and hud.tsx say what shows.
import type { Skin } from "@origingame/engine/ui";

export const SKIN: Skin = {
  theme: {
    radius: { panel: 3, control: 3 },
    colors: {
      shade: "#1b110b", "layer-1": "#291a11", "layer-2": "#3b2618",
      fg: "#fff1d2", "fg-strong": "#fff8e8", "fg-soft": "#f2dfb8", "fg-muted": "#e5cfa8", "fg-subtle": "#bfa27a",
      accent: "#e8a848", "accent-hover": "#f5be66", "accent-active": "#cf8d2e", "accent-fg": "#1e1106", "accent-ink": "#ffd479",
    },
  },
  parts: {
    /** A row of the sign: the pumpkin stands before the one the player is at. */
    "menu-entry": {
      class: "ps-11 pe-2 transition duration-100",
      pieces: {
        label: "text-lg font-bold tracking-wide text-shadow-soft text-fg group-data-minor/part:text-fg-muted group-data-lit/part:text-accent-ink",
        mark: { class: "start-0 size-8 pixelated glide-menu transition-layout duration-150 ease-out", image: "base/ui/pumpkin" },
        rule: "start-11 bottom-0 end-0 h-px bg-gradient-to-r from-accent to-transparent glide-menu-bar transition-layout duration-150 ease-out",
      },
    },
    "touch-button": { class: "rounded-full bg-layer-1/55 border border-tint/20 surface-rim shadow-sunk", pieces: { whole: "disabled:opacity-35", label: "text-sm font-bold text-fg-strong text-shadow-md" } },
    /** A ware: its crop in a lamp-lit crate; the one the side column shows keeps the light. */
    ware: {
      class: "ps-4 pe-2 py-1 data-selected:bg-accent/15 disabled:opacity-40",
      pieces: {
        light: "bg-gradient-to-r from-accent/20 to-transparent opacity-0 group-hover/part:opacity-50 group-focus/part:opacity-100 transition duration-100",
        mark: "size-2 rotate-45 bg-accent opacity-0 group-focus/part:opacity-100",
        socket: "border border-accent/40 bg-accent/10 rounded-control pixelated group-data-unaffordable/part:opacity-50",
        count: "px-1 rounded bg-shade/85 text-[11px] font-mono font-semibold tabular-nums text-fg-strong",
        name: "text-base font-medium tracking-wide text-fg-soft group-focus/part:text-fg-strong",
        line: "text-xs text-fg-subtle",
        verb: "text-xs font-semibold tracking-[0.18em] uppercase text-fg-subtle group-focus/part:text-accent-ink",
        coin: "text-accent-ink group-data-unaffordable/part:text-danger-soft",
        price: "text-base font-mono font-semibold tabular-nums text-fg-strong group-data-unaffordable/part:text-danger-soft",
      },
    },
  },
};
