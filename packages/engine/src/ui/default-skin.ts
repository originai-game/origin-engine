// The engine's plain look: every part a control asks for, in the theme's
// colours, for a game that has drawn none of its own yet. A game's skin
// (`setSkin`) replaces any of them whole.
import type { SkinPart } from "./skin.ts";

const FOCUS = "focus-visible:outline-2 focus-visible:outline-focus/75";
/** The ground of what floats over a screen. */
const FLOAT = "rounded-control backdrop-blur-md backdrop-saturate-150 bg-layer-1/92 border border-tint/15 surface-rim";

const button = (look: string): SkinPart => ({
  class: `font-medium tracking-wide transition duration-100 disabled:opacity-40 ${FOCUS} ${look}`,
  pieces: {
    hold: "bg-tint/20",
    edge: "h-0.5 bg-tint/80",
    spinner: "rounded-full border-2 border-current border-t-transparent",
    cost: "ps-2 ms-1 border-s border-tint/15 text-sm font-mono opacity-90",
    badge: "px-1.5 py-0.5 rounded text-xs font-semibold uppercase tracking-wider bg-tint/15 text-fg",
  },
});

const progress = (fill: string): SkinPart => ({
  class: "rounded-full bg-shade/60 border border-tint/10 shadow-sunk",
  pieces: {
    fill: `rounded-full surface-rim transition-layout duration-150 ease-out ${fill} group-data-critical/part:bg-danger-strong group-data-critical/part:animate-pulse`,
    trail: "bg-tint/35 transition-layout duration-150",
    notch: "w-px bg-shade/60",
    label: "text-xs font-medium text-fg-soft",
    value: "text-xs font-mono tabular-nums text-fg-muted",
  },
});

export const DEFAULT_PARTS: Readonly<Record<string, SkinPart>> = {
  progress: progress("bg-accent"),
  "progress-danger": progress("bg-danger-strong"),
  "progress-warn": progress("bg-warn"),
  "progress-success": progress("bg-success"),
  "progress-info": progress("bg-info"),
  slot: {
    class: "rounded-control bg-layer-2/90 border border-tint/20 shadow-plate",
    pieces: {
      icon: "size-full object-cover transition duration-150 group-data-dim/part:opacity-40",
      shade: "bg-shade/75",
      wait: "text-sm font-mono font-bold tabular-nums text-fg",
      count: "bottom-0 -end-1 px-1.5 py-px rounded-xs bg-shade/85 text-xs leading-tight font-mono font-bold tabular-nums text-fg",
      name: "text-xs font-semibold text-fg-soft",
      focus: FOCUS,
    },
  },
  "pan-zoom": { class: FOCUS },
  scrim: { class: "bg-shade/65 backdrop-blur-sm" },
  status: {
    class: "rounded-control bg-layer-2/90 border border-tint/20 group-data-harmful/part:border-danger/70 group-data-helpful/part:border-success/70 shadow-plate",
    pieces: {
      icon: "size-full object-cover",
      stacks: "bottom-0 end-0.5 text-xs font-mono font-bold tabular-nums text-fg",
      time: "text-xs font-mono tabular-nums text-fg-soft",
    },
  },
  key: {
    class: "rounded bg-layer-2/90 border border-tint/20 surface-rim shadow-plate data-pressed:bg-accent/90 data-pad:rounded-full",
    pieces: { label: "font-mono font-semibold text-fg group-data-pressed/part:text-accent-fg" },
  },
  "key-badge": {
    class: "rounded bg-shade/55 border border-tint/15 data-pressed:bg-accent/90 data-pad:rounded-full",
    pieces: { label: "font-mono font-semibold text-fg group-data-pressed/part:text-accent-fg" },
  },
  "key-hints": { pieces: { label: "text-xs font-semibold text-fg-soft" } },
  "page-hints": { pieces: { label: "text-xs font-medium text-fg-muted" } },
  prompt: { pieces: { label: "text-sm font-semibold text-fg" } },
  "icon-meter": { pieces: { icon: "data-empty:opacity-25" } },
  "boss-bar": {
    pieces: {
      portrait: "size-11 flex-none border border-tint/40",
      name: "text-sm font-bold text-fg text-shadow-md",
      phase: "text-xs text-warn text-shadow-md",
    },
  },
  "menu-entry": {
    class: "ps-7 pe-2 transition duration-100",
    pieces: {
      label: "text-lg font-medium tracking-wide text-shadow-soft text-fg group-data-minor/part:text-base group-data-minor/part:text-fg-muted group-data-lit/part:text-accent-ink group-data-danger/part:text-danger-soft",
      line: "text-xs text-fg-subtle",
      mark: "start-0 size-2.5 rotate-45 bg-accent group-data-danger/part:bg-danger glide-menu transition-layout duration-150 ease-out",
      rule: "start-7 bottom-0 end-0 h-px bg-gradient-to-r rtl:bg-gradient-to-l from-accent group-data-danger/part:from-danger to-transparent glide-menu-bar transition-layout duration-150 ease-out",
    },
  },
  button: button("text-fg text-shadow-soft border-b border-transparent hover:text-accent-ink hover:border-accent focus-visible:text-accent-ink selected:border-accent data-pressed:text-accent-ink active:translate-y-px"),
  "button-primary": button("corner-cut bg-accent text-accent-fg font-semibold hover:bg-accent-hover active:translate-y-px data-pressed:bg-accent-active selected:bg-accent-hover"),
  "button-danger": button("corner-cut bg-danger-fill text-danger-fill-fg hover:bg-danger-strong active:translate-y-px data-pressed:bg-danger-fill-active"),
  "button-quiet": button("rounded-control bg-transparent text-fg-muted hover:bg-tint/10 hover:text-fg active:translate-y-px data-pressed:bg-tint/15 data-pressed:text-fg-strong selected:bg-tint/15"),
  panel: {
    class: "p-6 rounded-panel backdrop-blur-md bg-layer-1/90 border border-tint/15 surface-rim shadow-overlay",
    pieces: {
      title: "text-2xl font-semibold text-fg-strong",
    },
  },
  pressable: { class: `${FOCUS}` },
  damage: {
    pieces: {
      hit: "font-bold tabular-nums text-stroke-2 text-stroke-black/90 text-shadow-lg starting:translate-y-2 transition duration-200 ease-out text-xl text-fg-strong",
      strong: "font-bold tabular-nums text-stroke-2 text-stroke-black/90 text-shadow-lg starting:translate-y-2 transition duration-200 ease-out text-3xl text-accent-ink",
    },
  },
  subtitles: {
    pieces: {
      speaker: "text-xs font-semibold uppercase tracking-wider text-fg-muted",
      text: "text-base text-fg",
    },
  },
  toast: {
    class: "px-3.5 py-2 bg-gradient-to-r rtl:bg-gradient-to-l from-shade/75 to-transparent text-shadow-soft text-fg transition duration-150 ease-out starting:opacity-0 starting:translate-y-2 exit:opacity-0 exit:translate-y-2",
    pieces: {
      info: "border-s-2 border-s-info/80",
      success: "border-s-2 border-s-success/80",
      warning: "border-s-2 border-s-warn/80",
      error: "border-s-2 border-s-danger/80",
      title: "text-sm font-semibold text-fg-strong",
      text: "text-xs text-fg-muted leading-snug",
    },
  },
  checkbox: {
    class: `py-1.5 px-3 rounded-control text-base font-medium text-fg hover:bg-tint/5 disabled:opacity-40 ${FOCUS} transition duration-100`,
    pieces: {
      box: "size-5 border border-fg-muted checked:bg-accent checked:border-accent indeterminate:bg-accent indeterminate:border-accent aria-invalid:border-danger transition duration-100",
      dash: "w-2.5 h-0.5 rounded-full bg-accent-fg transition duration-150 starting:scale-50",
      check: "size-3.5 text-accent-fg",
    },
  },
  switch: {
    class: `py-1.5 px-3 rounded-control text-base font-medium text-fg hover:bg-tint/5 disabled:opacity-40 ${FOCUS} transition duration-100`,
    pieces: {
      word: "text-sm uppercase tracking-wider text-fg-muted group-data-selected/part:text-accent-ink",
      mark: "size-3 rotate-45 border border-fg-muted group-data-selected/part:border-accent",
      core: "size-1.5 bg-accent opacity-0 group-data-selected/part:opacity-100",
    },
  },
  "radio-group": {},
  radio: {
    class: `gap-2.5 min-h-9 px-2.5 py-1.5 rounded-control text-sm font-medium text-fg-soft hover:bg-tint/5 checked:text-fg-strong disabled:opacity-35 ${FOCUS} transition duration-100`,
    pieces: {
      dot: "size-4 rounded-full bg-shade/60 border border-tint/30 checked:border-tint/85 transition duration-100",
      core: "size-2 rounded-full bg-accent transition duration-100 starting:scale-50",
    },
  },
  "radio-segment": { class: `gap-1.5 px-2.5 py-1 rounded text-xs font-medium text-fg-muted hover:text-fg hover:bg-tint/10 checked:bg-accent checked:text-accent-fg checked:font-semibold disabled:opacity-35 ${FOCUS} transition duration-100` },
  "radio-segments": { class: "p-0.5 rounded-control bg-shade/45 border border-tint/15" },
  slider: {
    class: "bg-tint/25",
    pieces: {
      grip: `rounded-control ${FOCUS} disabled:opacity-40`,
      fill: "bg-accent",
      notch: "bg-shade/50",
      centre: "bg-tint/50",
      thumb: "bg-fg-strong group-hover/part:scale-110 group-focus-visible/part:scale-110 transition duration-100",
      bubble: "px-2 py-0.5 rounded bg-layer-1/92 border border-tint/15 surface-rim text-xs font-mono text-fg shadow-plate",
      label: "text-sm font-medium text-fg-soft",
      value: "text-sm font-mono tabular-nums text-fg-soft",
    },
  },
  select: {
    class: `px-2.5 border-b border-transparent hover:border-accent text-fg disabled:opacity-40 aria-invalid:border-danger ${FOCUS} transition duration-100`,
    pieces: {
      arrow: "text-fg-subtle hover:text-fg disabled:opacity-30",
      value: "text-sm font-medium text-fg data-empty:text-fg-subtle",
      error: "text-xs text-danger",
    },
  },
  menu: { class: `${FLOAT} shadow-overlay p-1 transition duration-150 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95` },
  "menu-item": {
    class: "px-3 py-2 rounded text-sm text-fg-soft hover:bg-tint/10 selected:bg-tint/12 selected:text-fg-strong disabled:opacity-35 focus-visible:bg-tint/10 transition duration-100 data-danger:text-danger-soft data-danger:hover:bg-danger-strong/20",
    pieces: {
      check: "size-3.5 text-fg",
      icon: "size-3.5 opacity-85",
      key: "text-xs font-mono text-fg-subtle",
    },
  },
  field: {
    class: "bg-transparent border-b border-tint/35 px-3 py-2 text-fg focus-within:border-accent focus-visible:border-accent aria-invalid:border-danger disabled:opacity-40 transition duration-100",
    pieces: {
      label: "text-sm font-medium text-fg-soft leading-snug",
      required: "text-danger font-bold",
      icon: "text-fg-subtle",
      affix: "text-sm text-fg-subtle",
      hint: "text-xs text-fg-subtle",
      error: "text-xs text-danger",
      count: "text-xs font-mono tabular-nums text-fg-subtle data-over:text-danger",
    },
  },
  tabs: {
    class: "border-b border-tint/10",
    pieces: {
      bumper: "opacity-75 hover:opacity-100",
    },
  },
  tab: {
    class: "px-3.5 py-2 text-sm font-medium tracking-wide transition duration-100 disabled:opacity-35 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus/75 text-fg-subtle hover:text-fg selected:text-fg-strong",
    pieces: {
      mark: "h-0.5 rounded-full bg-accent/90",
      "mark-side": "w-0.5 rounded-full bg-accent/90",
      badge: "text-xs font-mono text-fg-subtle",
      dot: "size-1.5 rounded-full bg-accent/85",
    },
  },
  tooltip: {
    class: `${FLOAT} px-3 py-2 text-xs text-fg shadow-plate transition duration-100 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0`,
    pieces: {
      arrow: "size-2 rotate-45 bg-layer-1/92 border border-tint/15 group-data-side-top/part:border-t-transparent group-data-side-top/part:border-l-transparent group-data-side-bottom/part:border-b-transparent group-data-side-bottom/part:border-r-transparent group-data-side-left/part:border-l-transparent group-data-side-left/part:border-b-transparent group-data-side-right/part:border-r-transparent group-data-side-right/part:border-t-transparent",
    },
  },
  popover: { class: `${FLOAT} shadow-overlay p-3 text-fg transition duration-150 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95` },
  "menu-rule": { class: "bg-tint/10" },
  "menu-label": { class: "px-2.5 py-1 text-xs font-semibold uppercase tracking-wider text-fg-subtle" },
  confirm: {
    class: "w-full px-8 py-9 bg-gradient-to-r from-shade/0 via-shade/92 to-shade/0 transition duration-200 ease-out starting:opacity-0 starting:scale-y-90 exit:opacity-0",
    pieces: {
      veil: "bg-shade/55 transition-opacity duration-150 ease-out starting:opacity-0 exit:opacity-0",
      rule: "h-px bg-gradient-to-r from-tint/0 via-tint/35 to-tint/0",
      question: "text-2xl font-semibold tracking-wide text-fg-strong text-shadow-sm",
      detail: "text-sm leading-relaxed text-fg-muted",
    },
  },
  answer: {
    class: "px-4 rounded-control hover:bg-tint/10 active:bg-tint/15 transition duration-100",
    pieces: {
      hold: "bg-accent/25",
      "hold-danger": "bg-danger/25",
      yes: "text-base font-semibold tracking-wide text-fg-strong",
      danger: "text-base font-semibold tracking-wide text-danger-soft",
      no: "text-base font-medium tracking-wide text-fg-soft group-hover/part:text-fg-strong",
    },
  },
  binding: {
    class: `px-2.5 py-1 rounded-control border border-transparent text-sm text-fg hover:bg-tint/10 data-listening:border-accent/60 data-listening:bg-accent/10 disabled:opacity-40 ${FOCUS} transition duration-100`,
    pieces: {
      listening: "text-xs font-medium tracking-wide text-fg animate-pulse",
      empty: "text-xs text-fg-subtle",
    },
  },
  page: {
    class: "text-fg",
    pieces: {
      veil: "bg-shade/80 backdrop-blur-md transition-opacity duration-150 ease-out starting:opacity-0 exit:opacity-0",
      kicker: "text-xs font-semibold tracking-[0.28em] uppercase text-accent-ink",
      title: "font-title font-semibold tracking-wide text-fg-strong",
      "note-title": "text-sm font-semibold tracking-widest uppercase text-accent-ink",
      note: "text-sm leading-relaxed text-fg-muted",
      back: "rounded-control hover:bg-tint/10 active:bg-tint/15 transition duration-100",
      "back-label": "text-xs font-medium text-fg-muted group-hover/part:text-fg-strong",
    },
  },
  "menu-group": {
    pieces: {
      label: "text-xs font-semibold tracking-[0.22em] uppercase text-fg-subtle",
      rule: "h-px bg-gradient-to-r rtl:bg-gradient-to-l from-tint/20 to-tint/0",
    },
  },
  row: {
    class: "data-disabled:opacity-60",
    pieces: {
      light: "bg-gradient-to-r rtl:bg-gradient-to-l from-accent/20 to-transparent opacity-0 group-hover/part:opacity-50 group-focus-within/part:opacity-100 transition duration-100",
      mark: "size-2 rotate-45 bg-accent opacity-0 group-focus-within/part:opacity-100",
      label: "text-base font-medium tracking-wide text-fg-soft group-focus-within/part:text-fg-strong",
      line: "text-xs leading-snug text-fg-subtle",
      value: "text-base font-mono text-fg-muted",
      "clash-dot": "size-1.5 rounded-full bg-warn",
      clash: "text-xs font-medium text-warn-soft",
    },
  },
  "page-tabs": {
    pieces: {
      bumper: "opacity-75 hover:opacity-100",
    },
  },
  "page-tab": {
    class: "text-base font-medium uppercase tracking-wider transition duration-100 disabled:opacity-35 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus/75 text-fg-subtle hover:text-fg selected:text-accent-ink",
    pieces: {
      mark: "h-0.5 rounded-full bg-accent/90",
      "mark-side": "w-0.5 rounded-full bg-accent/90",
      badge: "text-xs font-mono text-fg-subtle",
      dot: "size-1.5 rounded-full bg-accent/85",
    },
  },
  choice: {
    class: "min-h-12 ps-5 pe-12 py-2.5 data-compact:min-h-10 data-compact:px-3 data-compact:py-1 rounded-s-full bg-gradient-to-r rtl:bg-gradient-to-l from-shade/85 via-shade/55 to-transparent hover:from-tint/30 hover:via-tint/12 focus-visible:from-tint/30 focus-visible:via-tint/12 disabled:opacity-45 transition duration-100",
    pieces: {
      timer: "bg-gradient-to-r from-tint/25 to-transparent",
      time: "bg-accent",
      "time-short": "bg-danger",
      kind: "text-xs font-semibold uppercase tracking-widest text-fg-muted",
      text: "leading-snug text-fg group-data-visited/part:text-fg-muted",
      reason: "text-sm text-fg-subtle",
    },
  },
  backlog: {
    class: "mask-[linear-gradient(180deg,transparent,black_8%,black_97%,transparent)]",
    pieces: {
      mark: "fill-accent-ink",
      reply: "text-base leading-snug @2xl:text-lg italic text-accent-ink",
      text: "text-base leading-snug @2xl:text-lg text-fg",
      empty: "text-base text-fg-subtle",
      seen: "opacity-65",
      speaker: "text-xs @2xl:text-sm font-semibold uppercase tracking-wider text-accent-ink",
    },
  },
  "dialogue-plate": {
    pieces: {
      ground: "bg-shade/80 backdrop-blur-md border-t-2 border-accent-ink/80 mask-[linear-gradient(90deg,transparent,black_12%,black_88%,transparent)]",
      portrait: "corner-cut rounded-3xl border-2 border-accent-ink/80 shadow-overlay",
      ribbon: "px-7 py-2 clip-slant bg-accent shadow-plate",
      speaker: "text-shadow-none text-base font-bold uppercase tracking-widest text-accent-fg",
      text: "leading-snug text-fg",
    },
  },
  dialogue: {
    class: "bg-gradient-to-t from-shade/85 via-shade/45 to-transparent",
    pieces: {
      text: "leading-snug text-fg",
      "rule-start": "h-px bg-gradient-to-l from-accent-ink/80 to-transparent",
      "rule-end": "h-px bg-gradient-to-r from-accent-ink/80 to-transparent",
      portrait: "rounded-full border border-accent-ink/70",
      speaker: "text-lg font-semibold tracking-wider text-accent-ink",
    },
  },
  compass: {
    pieces: {
      caret: "size-dot-lg rotate-45 bg-accent border border-shade/60 -mb-1",
      strip: "mask-[linear-gradient(90deg,transparent,black_16%,black_84%,transparent)]",
      rail: "h-3 border-b border-tint/70 bg-gradient-to-b from-transparent to-shade/30 surface-ticks",
      letter: "text-sm font-bold tracking-wider text-fg-strong",
      "letter-minor": "text-xs text-fg-soft",
      behind: "opacity-70",
      mark: "size-dot-lg rotate-45 border border-shade/70 bg-accent",
      icon: "size-icon-sm text-accent-ink",
    },
  },
  minimap: {
    class: "bg-layer-1 border border-tint/45 shadow-overlay",
    pieces: {
      outside: "opacity-80",
      mark: "size-dot-lg rotate-45 border border-shade/75 bg-accent",
      icon: "size-icon-sm text-accent-ink",
      self: "size-3.5 fill-accent stroke-fg-strong stroke-[1.2]",
    },
  },
  gauge: {
    pieces: {
      face: "rounded-full bg-shade/55 backdrop-blur-sm",
      track: "border-tint/20",
      redline: "border-danger/55",
      over: "border-danger",
      fill: "border-accent",
      value: "text-4xl font-mono font-bold tabular-nums text-fg-strong text-shadow-sm",
      unit: "text-[11px] font-semibold tracking-[0.12em] text-fg-muted",
      detail: "font-mono text-xl font-bold tabular-nums text-accent-ink text-shadow-sm",
      "detail-label": "text-[10px] font-semibold tracking-[0.22em] uppercase text-fg-subtle",
    },
  },
  ring: {
    pieces: {
      label: "text-xs font-mono font-semibold tabular-nums text-fg",
      track: "border-tint/15",
      fill: "border-accent",
    },
  },
  wheel: {
    class: `${FOCUS} transition duration-150 ease-out starting:opacity-0 starting:scale-90 exit:opacity-0 exit:scale-90`,
    pieces: {
      ground: "backdrop-blur-md",
      ring: "border-layer-1/85 shadow-overlay",
      rim: "border border-tint/30",
      hub: "border border-tint/25 bg-shade/30",
      seam: "border-tint/25",
      lit: "border-accent",
      item: "text-fg-soft hover:text-fg-strong data-highlighted:text-accent-fg data-highlighted:text-shadow-none disabled:opacity-35 transition duration-100",
      title: "text-sm font-semibold tracking-wide text-fg-strong text-shadow-sm",
      label: "text-[11px] leading-tight font-semibold",
    },
  },
  readout: {
    pieces: {
      label: "text-xs font-semibold tracking-[0.2em] uppercase text-fg-muted text-shadow-sm",
      value: "font-mono font-bold tabular-nums text-shadow text-fg-strong",
      of: "font-mono text-sm font-semibold tabular-nums text-fg-muted text-shadow-sm",
      note: "font-mono text-sm tabular-nums text-shadow-sm text-fg-muted",
      "note-good": "text-boon-ink",
      "note-bad": "text-danger-soft",
    },
  },
  "readout-accent": {
    pieces: {
      label: "text-xs font-semibold tracking-[0.2em] uppercase text-fg-muted text-shadow-sm",
      value: "font-mono font-bold tabular-nums text-shadow text-accent-ink",
      of: "font-mono text-sm font-semibold tabular-nums text-fg-muted text-shadow-sm",
      note: "font-mono text-sm tabular-nums text-shadow-sm text-fg-muted",
      "note-good": "text-boon-ink",
      "note-bad": "text-danger-soft",
    },
  },
  standings: {
    pieces: {
      row: "border-b border-tint/10 data-self:bg-accent/12",
      mark: "w-0.5 rounded-full bg-accent",
      place: "font-mono text-lg font-bold tabular-nums text-fg-muted",
      first: "text-accent-ink",
      name: "text-base font-medium tracking-wide text-fg-soft group-data-self/part:text-fg-strong",
      detail: "font-mono text-sm tabular-nums text-fg-subtle",
      value: "font-mono text-base font-semibold tabular-nums text-fg-strong",
    },
  },
  currency: {
    pieces: {
      icon: "text-accent-ink",
      amount: "font-mono font-semibold tabular-nums text-fg-strong text-shadow-sm",
    },
  },
  item: {
    class: "ps-4 pe-2 py-1 disabled:opacity-40",
    pieces: {
      light: "bg-gradient-to-r rtl:bg-gradient-to-l from-accent/20 to-transparent opacity-0 group-hover/part:opacity-50 group-focus/part:opacity-100 transition duration-100",
      mark: "size-2 rotate-45 bg-accent opacity-0 group-focus/part:opacity-100",
      socket: "group-data-unaffordable/part:opacity-50",
      icon: "size-5 text-fg-soft",
      count: "px-1 rounded bg-shade/85 text-[11px] font-mono font-semibold tabular-nums text-fg-strong",
      name: "text-base font-medium tracking-wide text-fg-soft group-focus/part:text-fg-strong",
      line: "text-xs text-fg-subtle",
      verb: "text-xs font-semibold tracking-[0.18em] uppercase text-fg-subtle group-focus/part:text-accent-ink",
      coin: "text-accent-ink group-data-unaffordable/part:text-danger-soft",
      price: "text-base font-mono font-semibold tabular-nums text-fg-strong group-data-unaffordable/part:text-danger-soft",
    },
  },
  cell: {
    class: "border-2 rounded-control bg-shade/60 border-tint/20 data-selected:bg-accent/25 data-selected:border-accent focus-visible:outline-2 focus-visible:outline-focus",
    pieces: {
      icon: "size-6 text-fg-soft",
      picture: "group-data-empty/part:opacity-50",
      count: "px-1 bg-shade/90 text-xs font-mono text-fg-strong",
    },
  },
  detail: {
    pieces: {
      socket: "rounded-control border-2 border-accent/50 bg-accent/15",
      icon: "size-8 text-accent-ink",
      name: "text-base font-semibold text-accent-ink",
      text: "text-sm text-fg-soft",
    },
  },
  quest: {
    pieces: {
      heading: "text-xs font-semibold uppercase tracking-[0.2em] text-accent-ink",
      title: "text-base font-semibold text-fg-strong",
      mark: "size-dot-lg rotate-45 bg-accent-ink group-data-optional/part:bg-transparent group-data-optional/part:border group-data-optional/part:border-accent-ink group-data-failed/part:bg-danger",
      check: "size-icon-sm text-success",
      text: "text-sm text-fg group-data-optional/part:text-fg-muted group-data-done/part:text-fg-muted group-data-done/part:line-through group-data-failed/part:text-danger",
      count: "font-mono text-sm font-semibold tabular-nums text-accent-ink group-data-done/part:text-fg-muted",
    },
  },
  "rich-text": {
    pieces: {
      muted: "text-fg-subtle",
      accent: "text-accent-ink",
      success: "text-success",
      warn: "text-warn",
      danger: "text-danger",
      info: "text-info",
      gold: "text-gold",
      common: "text-common",
      uncommon: "text-uncommon",
      rare: "text-rare",
      epic: "text-epic",
      legendary: "text-legendary",
      mythic: "text-mythic",
      keyword: "px-0.5 border-b border-current/45 hover:border-current focus-visible:outline-2 focus-visible:outline-focus/70",
      "gloss-title": "font-bold text-fg",
      gloss: "text-fg-muted",
    },
  },
  viewport: {
    class: `rounded-panel bg-layer-1/90 border border-tint/15 surface-rim shadow-panel ${FOCUS}`,
    pieces: {
      socket: "rounded-full bg-layer-2/80 border border-tint/10",
      icon: "text-fg-subtle",
      empty: "text-sm font-medium text-fg-subtle",
      top: "bg-linear-to-b from-shade/60 to-transparent",
      bottom: "bg-linear-to-t from-shade/75 to-transparent",
      spot: "rounded-full bg-accent/85 animate-pulse",
      "spot-active": "rounded-full bg-accent-fg",
      hint: "px-2.5 py-1 rounded-full bg-shade/70 border border-tint/15 surface-rim",
      "hint-icon": "text-fg-subtle",
      "hint-text": "text-xs font-medium text-fg-soft",
      angle: "text-xs font-mono tabular-nums text-fg-subtle",
    },
  },
  stick: {
    class: "rounded-full bg-layer-1/55 border border-tint/20 surface-rim shadow-sunk",
    pieces: {
      whole: "disabled:opacity-35",
      knob: "bg-accent/85 border border-tint/70 surface-rim shadow-raise",
    },
  },
  "touch-button": {
    class: "rounded-full bg-layer-1/55 border border-tint/20 surface-rim shadow-sunk",
    pieces: {
      whole: "disabled:opacity-35",
      label: "text-xs font-bold text-fg-strong text-shadow-md",
    },
  },
  "touch-pause": {
    class: "rounded-full bg-layer-1/55 border border-tint/20 surface-rim shadow-sunk",
    pieces: {
      bar: "w-1.5 h-5 rounded-sm bg-fg-strong",
      whole: "disabled:opacity-35",
    },
  },
};
