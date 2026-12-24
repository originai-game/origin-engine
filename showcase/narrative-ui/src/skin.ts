// The study's skin: the scrims take the room's dark, the panels its walnut,
// and what is written is set in the book's face with gilt for names.
import type { Skin, SkinPart } from "@origingame/engine/ui";

/** An order on the half-title or the bookmark. */
const order = (inset: string): SkinPart => ({
  class: `${inset} pe-2 transition duration-100`,
  pieces: {
    label: "font-serif text-base font-medium tracking-wide text-start text-shadow-soft text-fg group-data-minor/part:text-fg-muted group-data-lit/part:text-accent-ink group-data-danger/part:text-danger-soft",
    line: "font-serif text-xs text-start text-fg-subtle",
    mark: "start-0 size-2.5 rotate-45 bg-accent group-data-danger/part:bg-danger glide-menu transition-layout duration-150 ease-out",
    rule: "start-7 bottom-0 end-0 h-px bg-gradient-to-r rtl:bg-gradient-to-l from-accent group-data-danger/part:from-danger to-transparent glide-menu-bar transition-layout duration-150 ease-out",
  },
});

export const SKIN: Skin = {
  theme: { radius: { panel: 2, control: 2 }, colors: { shade: "#090604", "layer-1": "#120c08", fg: "#fffbeb", "fg-strong": "#fffbeb", "fg-soft": "#fef3c7", "fg-muted": "#fde68a", "accent-ink": "#fcd34d" } },
  parts: {
    "menu-entry": order("ps-7"),
    "tab-order": order("ps-5"),
    /** What is said: the speaker in spaced capitals over the line, no box. */
    dialogue: {
      class: "bg-gradient-to-t from-shade/85 via-shade/45 to-transparent",
      pieces: {
        speaker: "font-title text-base tracking-[0.2em] uppercase text-accent-ink",
        text: "font-serif leading-snug text-fg",
        portrait: "rounded-full border border-accent-ink/70",
        "rule-start": "h-px bg-gradient-to-l from-accent-ink/80 to-transparent",
        "rule-end": "h-px bg-gradient-to-r from-accent-ink/80 to-transparent",
      },
    },
    /** A reply; what it stakes is told before it. */
    choice: {
      class: "min-h-10 ps-4 pe-5 py-1.5 rounded-s-full bg-gradient-to-r rtl:bg-gradient-to-l from-shade/85 via-shade/55 to-transparent hover:from-tint/30 hover:via-tint/12 focus-visible:from-tint/30 focus-visible:via-tint/12 disabled:opacity-45 transition duration-100",
      pieces: {
        kind: "text-xs font-semibold uppercase tracking-widest text-accent-ink",
        "kind-trust": "text-success",
        "kind-secret": "text-warn",
        text: "font-serif leading-snug text-fg group-data-visited/part:text-fg-muted",
        reason: "text-sm text-fg-subtle",
      },
    },
    /** The folio's tabs and its transcript. */
    "folio-tab": {
      class: "px-2 py-2 text-sm font-medium tracking-wide transition duration-100 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus/75 text-fg-subtle hover:text-fg selected:text-fg-strong",
      pieces: { mark: "h-0.5 rounded-full bg-amber-400" },
    },
    backlog: {
      class: "mask-[linear-gradient(180deg,transparent,black_8%,black_97%,transparent)]",
      pieces: {
        speaker: "text-xs font-semibold uppercase tracking-wider text-accent-ink",
        text: "font-serif text-sm leading-snug text-fg",
        reply: "font-serif text-sm leading-snug italic text-accent-ink",
        mark: "fill-accent-ink",
        seen: "opacity-65",
        empty: "text-base text-fg-subtle",
      },
    },
  },
};
