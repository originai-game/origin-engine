// The reach's skin: sea-glass cyan for what the player acts on, the deep water
// for scrims and panels, old gold for names. ui.tsx and hud.tsx say what shows.
import type { Skin, SkinPart } from "@origingame/engine/ui";

/** An order of the journal's menus; the wind's needle stands before the one the player is at. */
const order = (size: string): SkinPart => ({
  class: "ps-7 pe-2 transition duration-100",
  pieces: {
    label: `${size} font-medium tracking-wide text-shadow-soft text-fg group-data-minor/part:text-fg-muted group-data-lit/part:text-accent-ink group-data-danger/part:text-danger-soft`,
    mark: "start-0 size-3 rotate-45 bg-amber-100 border border-cyan-200",
  },
});

export const SKIN: Skin = {
  theme: { colors: { accent: "#67e8f9", "accent-hover": "#a5f3fc", "accent-active": "#22d3ee", "accent-fg": "#04202a", "accent-ink": "#a5f3fc", shade: "#061018", "layer-1": "#0a1924" } },
  parts: {
    "menu-entry": order("text-lg"),
    "pause-entry": order("text-base"),
    quest: {
      pieces: {
        heading: "text-xs font-semibold uppercase tracking-[0.2em] text-accent-ink",
        title: "font-title text-base text-amber-100",
        mark: "size-dot-lg rotate-45 bg-accent-ink group-data-optional/part:bg-transparent group-data-optional/part:border group-data-optional/part:border-accent-ink",
        check: "size-icon-sm text-success",
        text: "text-sm text-fg group-data-optional/part:text-fg-muted group-data-done/part:text-fg-muted group-data-done/part:line-through",
        count: "font-mono text-sm font-semibold tabular-nums text-accent-ink group-data-done/part:text-fg-muted",
      },
    },
    prompt: { pieces: { label: "text-sm font-semibold uppercase tracking-wider text-fg" } },
    /** The breath left for a climb or a glide. */
    stamina: { class: "rounded-full bg-black/50 border border-white/25 shadow-plate", pieces: { fill: "rounded-full transition-layout duration-150 ease-out bg-gradient-to-r from-cyan-400 to-emerald-300" } },
    /** A shrine unfound, found and kindled, on both maps. */
    compass: {
      pieces: {
        caret: "size-dot-lg rotate-45 bg-accent border border-shade/60 -mb-1",
        strip: "mask-[linear-gradient(90deg,transparent,black_16%,black_84%,transparent)]",
        rail: "h-3 border-b border-tint/70 bg-gradient-to-b from-transparent to-shade/30 surface-ticks",
        letter: "text-sm font-bold tracking-wider text-fg-strong",
        "letter-minor": "text-xs text-fg-soft",
        behind: "opacity-70",
        mark: "size-dot-lg rotate-45 border border-shade/70 bg-accent",
        "mark-unfound": "bg-warn",
        "mark-found": "bg-success",
        "mark-kindled": "bg-fg-muted",
      },
    },
    minimap: {
      class: "bg-layer-1 border border-tint/45 shadow-overlay",
      pieces: {
        outside: "opacity-80",
        mark: "size-dot-lg rotate-45 border border-shade/75 bg-accent",
        "mark-unfound": "bg-warn",
        "mark-found": "bg-success",
        "mark-kindled": "bg-fg-muted",
        self: "size-3.5 fill-accent stroke-fg-strong stroke-[1.2]",
      },
    },
  },
};
