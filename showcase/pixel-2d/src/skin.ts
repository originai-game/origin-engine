// The cavern's skin: square caps, hard edges, ember gold and the four inks of
// its pixel pictures. ui.tsx and hud.tsx say what shows.
import type { Skin, SkinPart } from "@origingame/engine/ui";

/** The dash's charge, one cell at a time. */
const charge = (ink: string): SkinPart => ({ class: "bg-[#514763]", pieces: { fill: ink, notch: "w-px bg-[#140e22]" } });

/** An order, with a shard before the one the player is at. */
const order = (label: string): SkinPart => ({
  class: "ps-7 pe-2 transition duration-100",
  pieces: { label: `font-medium tracking-wide text-shadow-soft ${label}`, mark: { class: "start-0 size-6 pixelated", image: "base/ui/icon-shard" } },
});

export const SKIN: Skin = {
  parts: {
    /** The title's one order, and the pause menu's. */
    "title-entry": order("text-lg uppercase text-[#ffd26a]"),
    "menu-entry": order("text-base text-fg group-data-minor/part:text-fg-muted group-data-lit/part:text-accent-ink group-data-danger/part:text-danger-soft"),
    "touch-button": { class: "rounded-full bg-layer-1/55 border border-tint/20 surface-rim shadow-sunk", pieces: { whole: "disabled:opacity-35", label: "text-sm font-bold text-fg-strong text-shadow-md" } },
    "hint-cap": { class: "bg-shade/55 border border-tint/15", pieces: { label: "text-fg" } },
    cap: { class: "bg-[#23193b] border border-[#8b7ab3]", pieces: { label: "text-[#fff2d6]" } },
    "key-hints": { pieces: { label: "text-xs uppercase text-[#fff5df]" } },
    "icon-meter": { pieces: { icon: "pixelated data-empty:opacity-25" } },
    dash: charge("bg-[#83caff]"),
    "dash-ready": charge("bg-[#86efac]"),
    guardian: { class: "border-2 border-[#140e22] bg-[#241e33]", pieces: { fill: "bg-[#ff624a]", trail: "bg-[#ffd26a]", notch: "w-px bg-[#140e22]" } },
    "boss-bar": { pieces: { name: "text-sm font-bold uppercase text-[#fff2d6] text-shadow-md", phase: "text-xs uppercase text-[#ffd26a] text-shadow-md" } },
    /** The lever's button, once it is in reach. */
    lever: { class: "rounded-full border border-[#ffe29a] bg-[#140e22]/90", pieces: { whole: "disabled:opacity-35", label: "text-xs font-bold text-fg-strong text-shadow-md" } },
  },
};
