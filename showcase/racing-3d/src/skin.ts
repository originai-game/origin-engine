// The paddock's skin: ivory inks on warm charcoal, for the HUD and every
// built-in control alike, with the rally stripes before the chosen order.
import type { Skin } from "@origingame/engine/ui";

export const SKIN: Skin = {
  theme: {
    colors: { "fg-strong": "#fbf8f0", fg: "#f4efe3", "fg-soft": "#e2dccd", "fg-muted": "#c4bdae", "fg-subtle": "#a8a294", "layer-1": "#17171c", shade: "#0b0d12", accent: "#f4efe3", "accent-hover": "#fbf8f0", "accent-active": "#e2dccd" },
    radius: { panel: 10 },
  },
  parts: {
    /** An order on the pit board. */
    order: {
      class: "ps-7 pe-2 data-lit:bg-gradient-to-r data-lit:from-shade/85 data-lit:to-transparent transition duration-100",
      pieces: {
        label: "text-lg font-bold uppercase tracking-wide text-fg-strong text-shadow-soft",
        mark: "start-0 h-5 w-3.5 rotate-12 border-s-6 border-e-4 border-accent-ink glide-menu transition-layout duration-150 ease-out",
      },
    },
    /** The dials: an ivory arc. */
    gauge: {
      pieces: {
        face: "rounded-full bg-shade/55 backdrop-blur-sm",
        track: "border-tint/20",
        redline: "border-danger/55",
        over: "border-danger",
        fill: "border-accent-ink",
        value: "text-4xl font-mono font-bold tabular-nums text-fg-strong text-shadow-sm",
        unit: "text-[11px] font-semibold tracking-[0.12em] text-fg-muted",
      },
    },
    /** A figure of the race; its note is a best lap, or the split won or lost against it. */
    readout: {
      pieces: {
        label: "text-xs font-semibold tracking-[0.2em] uppercase text-fg-muted text-shadow-sm",
        value: "font-mono font-bold tabular-nums text-shadow text-fg-strong",
        note: "font-mono text-sm tabular-nums text-shadow-sm text-fg-muted",
        "note-record": "text-accent-ink",
        "note-good": "text-boon-ink",
        "note-bad": "text-danger-soft",
      },
    },
  },
};
