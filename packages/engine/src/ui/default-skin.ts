// What a part is drawn with until the game's skin (`setSkin`) has one of its
// name: words on a flat ground, a line round the focus and the fill of a bar,
// so that every control works and reads over any scene. It is no design.
//
// One rule for every control: under the pointer its ground is lighter, the
// focus is a line inside its edge, pressed is grey, chosen is dark on light and
// disabled is faint. Words that stand on the scene bring a ground with them.
// Paddings and sizes are what a thumb needs.
import type { SkinPart } from "./skin.ts";

const GROUND = "bg-layer-1";
/** Words over the scene, dark or bright. */
const WORDS = `px-1 ${GROUND}/75 text-fg`;
const FOCUS = "focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus";
/** A control that is pressed. */
const PRESS = `${GROUND} text-fg hover:bg-layer-3 active:bg-fg-subtle active:text-fg-inverse disabled:opacity-50 ${FOCUS}`;
/** The one chosen of a set: the focus is a dark line on it. */
const CHOSEN = "selected:bg-fg selected:text-fg-inverse selected:focus-visible:-outline-offset-4 selected:focus-visible:outline-layer-1";
const CHECKED = "checked:bg-fg checked:text-fg-inverse checked:focus-visible:-outline-offset-4 checked:focus-visible:outline-layer-1";
/** The empty part of a bar, seen on black and on snow. */
const TRACK = "bg-layer-4 border-2 border-layer-1";

const button = (words: string): SkinPart => ({
  class: `${PRESS} ${CHOSEN} data-pressed:bg-fg data-pressed:text-fg-inverse ${words}`,
  pieces: {
    hold: "bg-fg-subtle/50",
    edge: "h-0.5 bg-fg",
    spinner: "border-2 border-current border-t-transparent",
    cost: "ps-2 ms-1 text-sm tabular-nums",
    badge: "px-1.5 py-0.5 text-xs bg-fg text-fg-inverse",
  },
});

const progress = (fill: string): SkinPart => ({
  class: TRACK,
  pieces: {
    fill: `${fill} group-data-critical/part:bg-danger-strong`,
    trail: "bg-fg-subtle",
    notch: "w-px bg-layer-1",
    label: `text-xs ${WORDS}`,
    value: `text-xs tabular-nums ${WORDS}`,
  },
});

const readout: SkinPart = {
  class: `p-1.5 ${GROUND}/75`,
  pieces: {
    label: "text-xs text-fg",
    value: "tabular-nums text-fg",
    of: "text-sm tabular-nums text-fg",
    note: "text-sm tabular-nums text-fg",
    "note-good": "text-success",
    "note-bad": "text-danger-soft",
  },
};

const tab: SkinPart = {
  class: `px-3.5 py-2 text-sm ${PRESS} ${CHOSEN}`,
  pieces: {
    badge: "text-xs tabular-nums",
    dot: "size-1.5 bg-current",
  },
};

const cap: SkinPart = {
  class: `${GROUND} border border-fg data-pressed:bg-fg`,
  pieces: { label: "text-fg group-data-pressed/part:text-fg-inverse text-shadow-none" },
};

// Round, as the arcs of a `Hud`'s `actions` are laid out for.
const touch = `rounded-full ${GROUND}/70`;

export const DEFAULT_PARTS: Readonly<Record<string, SkinPart>> = {
  progress: progress("bg-fg"),
  "progress-danger": progress("bg-danger-strong"),
  "progress-warn": progress("bg-warn"),
  "progress-success": progress("bg-success"),
  "progress-info": progress("bg-info"),
  slot: {
    class: GROUND,
    pieces: {
      icon: "size-full object-cover group-data-dim/part:opacity-40",
      shade: "bg-layer-1/75",
      wait: "text-sm tabular-nums text-fg",
      count: "bottom-0 end-0 px-1.5 py-px bg-layer-1 text-xs leading-tight tabular-nums text-fg",
      name: `text-xs ${WORDS}`,
      focus: FOCUS,
    },
  },
  "pan-zoom": { class: FOCUS },
  scrim: { class: "bg-layer-1/70" },
  status: {
    class: `${GROUND} border-2 border-layer-1 group-data-harmful/part:border-danger group-data-helpful/part:border-success`,
    pieces: {
      icon: "size-full object-cover",
      stacks: "bottom-0 end-0 px-0.5 bg-layer-1 text-xs tabular-nums text-fg",
      time: `text-xs tabular-nums ${WORDS}`,
    },
  },
  key: cap,
  "key-badge": cap,
  "key-hints": { pieces: { label: `text-xs ${WORDS}` } },
  "page-hints": { pieces: { label: "text-xs text-fg" } },
  prompt: { class: `px-2 py-1 ${GROUND}`, pieces: { label: "text-sm text-fg" } },
  "icon-meter": { pieces: { icon: "data-empty:opacity-25" } },
  "boss-bar": {
    class: `p-1.5 ${GROUND}/75`,
    pieces: {
      portrait: "size-11 flex-none",
      name: "text-sm text-fg",
      phase: "text-xs text-fg",
    },
  },
  "menu-entry": {
    class: `ps-7 pe-2 ${GROUND} data-lit:bg-fg active:bg-fg-subtle`,
    pieces: {
      label: "text-lg text-fg group-data-minor/part:text-base group-data-danger/part:text-danger-soft group-data-lit/part:text-fg-inverse group-data-lit/part:text-shadow-none",
      line: "text-xs text-fg group-data-lit/part:text-fg-inverse group-data-lit/part:text-shadow-none",
    },
  },
  button: button(""),
  "button-primary": button("font-bold"),
  "button-danger": button("text-danger-soft"),
  "button-quiet": button(""),
  panel: { class: `p-6 ${GROUND}`, pieces: { title: "text-2xl text-fg" } },
  pressable: { class: FOCUS },
  damage: { pieces: { hit: "tabular-nums text-xl text-fg", strong: "tabular-nums text-3xl text-fg" } },
  subtitles: { class: `px-2 py-1 ${GROUND}/80`, pieces: { speaker: "text-xs text-fg", text: "text-base text-fg" } },
  toast: {
    class: `px-3.5 py-2 ${GROUND} text-fg`,
    pieces: {
      info: "border-s-4 border-s-info",
      success: "border-s-4 border-s-success",
      warning: "border-s-4 border-s-warn",
      error: "border-s-4 border-s-danger",
      title: "text-sm text-fg",
      text: "text-xs text-fg leading-snug",
    },
  },
  checkbox: {
    class: `py-1.5 px-3 text-base ${PRESS}`,
    pieces: {
      box: "size-5 border-2 border-current aria-invalid:border-danger",
      dash: "w-2.5 h-0.5 bg-current",
      check: "size-3.5 text-current",
    },
  },
  switch: {
    class: `py-1.5 px-3 text-base ${PRESS}`,
    pieces: {
      word: "text-sm",
      mark: "size-5 border-2 border-current",
      core: "size-2.5 bg-current opacity-0 group-data-selected/part:opacity-100",
    },
  },
  "radio-group": {},
  radio: {
    class: `gap-2.5 min-h-9 px-2.5 py-1.5 text-sm ${PRESS}`,
    pieces: { dot: "size-4 border-2 border-current", core: "size-2 bg-current" },
  },
  "radio-segment": { class: `gap-1.5 px-2.5 py-1 text-xs ${PRESS} ${CHECKED}` },
  "radio-segments": { class: `p-0.5 ${GROUND}` },
  slider: {
    class: "bg-fg-subtle outline-2 outline-layer-1",
    pieces: {
      grip: `disabled:opacity-50 ${FOCUS}`,
      fill: "bg-fg",
      notch: "bg-layer-1",
      centre: "bg-fg",
      thumb: "bg-fg outline-2 outline-layer-1",
      bubble: `px-2 py-0.5 ${GROUND} text-xs tabular-nums text-fg`,
      label: `text-sm ${WORDS}`,
      value: `text-sm tabular-nums ${WORDS}`,
    },
  },
  select: {
    class: `px-2.5 ${GROUND} text-fg hover:bg-layer-3 disabled:opacity-50 ${FOCUS}`,
    pieces: {
      arrow: "text-fg disabled:opacity-30",
      value: "text-sm text-fg data-empty:text-fg-subtle",
      error: "text-xs text-danger",
    },
  },
  menu: { class: `p-1 bg-layer-2` },
  "menu-item": {
    class: `px-3 py-2 text-sm bg-layer-2 text-fg hover:bg-layer-4 active:bg-fg-subtle disabled:opacity-35 data-danger:text-danger-soft ${FOCUS} ${CHOSEN}`,
    pieces: { check: "size-3.5 text-current", icon: "size-3.5", key: "text-xs" },
  },
  field: {
    class: `${GROUND} rounded-none border-2 border-fg-subtle px-3 py-2 text-fg focus-within:border-focus focus-visible:border-focus aria-invalid:border-danger disabled:opacity-50`,
    pieces: {
      label: `text-sm leading-snug ${WORDS}`,
      required: "text-danger",
      icon: "text-fg",
      affix: "text-sm text-fg",
      hint: `text-xs ${WORDS}`,
      error: `text-xs px-1 ${GROUND}/75 text-danger-soft`,
      count: "text-xs tabular-nums text-fg data-over:text-danger",
    },
  },
  tabs: {},
  tab,
  tooltip: { class: `px-3 py-2 ${GROUND} text-xs text-fg` },
  popover: { class: `p-3 ${GROUND} text-fg` },
  "menu-rule": { class: "bg-fg-subtle" },
  "menu-label": { class: "px-2.5 py-1 text-xs text-fg-subtle" },
  confirm: {
    class: `w-full px-8 py-9 ${GROUND}`,
    pieces: { veil: "bg-layer-1/70", question: "text-2xl text-fg", detail: "text-sm leading-relaxed text-fg" },
  },
  answer: {
    class: `px-4 text-base ${PRESS} border-2 border-layer-4`,
    pieces: { hold: "bg-fg-subtle/50", "hold-danger": "bg-danger/50", danger: "text-danger-soft" },
  },
  binding: {
    class: `px-2.5 py-1 text-sm ${PRESS} data-listening:bg-fg data-listening:text-fg-inverse`,
    pieces: { listening: "text-xs", empty: "text-xs" },
  },
  page: {
    class: `${GROUND} text-fg`,
    pieces: {
      kicker: "text-xs text-fg",
      title: "text-fg",
      "note-title": "text-sm text-fg",
      note: "text-sm leading-relaxed text-fg",
      back: PRESS,
      "back-label": "text-xs",
    },
  },
  "menu-group": { pieces: { label: "text-xs text-fg" } },
  row: {
    class: "py-0.5 outline-2 -outline-offset-2 outline-transparent hover:outline-layer-4 focus-within:outline-focus data-disabled:opacity-60",
    pieces: {
      label: "text-base text-fg",
      line: "text-xs leading-snug text-fg",
      value: "text-base text-fg",
      "clash-dot": "size-1.5 bg-warn",
      clash: "text-xs text-warn-soft",
    },
  },
  "page-tabs": {},
  "page-tab": { ...tab, class: `text-base ${PRESS} ${CHOSEN}` },
  choice: {
    class: `min-h-12 ps-5 pe-12 py-2.5 data-compact:min-h-10 data-compact:px-3 data-compact:py-1 ${PRESS}`,
    pieces: {
      timer: "bg-layer-4",
      time: "bg-fg",
      "time-short": "bg-danger",
      kind: "text-xs",
      text: "leading-snug group-data-visited/part:text-fg-subtle",
      reason: "text-sm",
    },
  },
  backlog: {
    pieces: {
      mark: "fill-fg",
      reply: "text-base leading-snug @2xl:text-lg text-fg",
      text: "text-base leading-snug @2xl:text-lg text-fg",
      empty: "text-base text-fg",
      seen: "opacity-65",
      speaker: "text-xs @2xl:text-sm text-fg",
    },
  },
  "dialogue-plate": {
    pieces: {
      ground: GROUND,
      ribbon: "px-7 py-2 bg-fg",
      speaker: "text-base text-fg-inverse text-shadow-none",
      text: "leading-snug text-fg",
    },
  },
  dialogue: { class: `${GROUND}/85`, pieces: { text: "leading-snug text-fg", speaker: "text-lg text-fg" } },
  compass: {
    pieces: {
      caret: "w-1 h-2 bg-fg",
      rail: `h-full ${GROUND}/70`,
      letter: "text-sm text-fg",
      "letter-minor": "text-xs text-fg",
      behind: "opacity-70",
      mark: "size-dot-lg bg-fg",
      icon: "size-icon-sm text-fg",
    },
  },
  minimap: {
    class: `${GROUND} border-2 border-fg`,
    pieces: {
      outside: "opacity-80",
      mark: "size-dot-lg bg-fg",
      icon: "size-icon-sm text-fg",
      self: "size-3.5 fill-fg stroke-layer-1 stroke-[1.2]",
    },
  },
  gauge: {
    pieces: {
      face: `rounded-full ${GROUND}/80`,
      track: "border-layer-4",
      redline: "border-danger",
      over: "border-danger",
      fill: "border-fg",
      value: "text-4xl tabular-nums text-fg",
      unit: "text-[11px] text-fg",
      detail: "text-xl tabular-nums text-fg",
      "detail-label": "text-[10px] text-fg",
    },
  },
  ring: {
    class: `rounded-full ${GROUND}/75`,
    pieces: {
      label: "text-xs tabular-nums text-fg",
      track: "border-layer-4",
      fill: "border-fg",
    },
  },
  wheel: {
    class: FOCUS,
    pieces: {
      ring: "border-layer-1/90",
      hub: `${GROUND}/70`,
      seam: "border-fg-subtle",
      lit: "border-fg",
      item: "text-fg data-highlighted:text-fg-inverse data-highlighted:text-shadow-none disabled:opacity-35",
      title: "text-sm text-fg",
      label: "text-[11px] leading-tight",
    },
  },
  readout,
  standings: {
    class: `${GROUND}/80`,
    pieces: {
      mark: "w-1 bg-fg",
      place: "text-lg tabular-nums text-fg",
      name: "text-base text-fg",
      detail: "text-sm tabular-nums text-fg",
      value: "text-base tabular-nums text-fg",
    },
  },
  currency: { class: `p-1.5 ${GROUND}/75`, pieces: { icon: "text-fg", amount: "tabular-nums text-fg" } },
  item: {
    class: `ps-4 pe-2 py-1 ${PRESS}`,
    pieces: {
      socket: "group-data-unaffordable/part:opacity-50",
      icon: "size-5",
      count: "px-1 bg-layer-1 text-[11px] tabular-nums text-fg",
      name: "text-base",
      line: "text-xs",
      verb: "text-xs",
      coin: "group-data-unaffordable/part:text-danger-soft",
      price: "text-base tabular-nums group-data-unaffordable/part:text-danger-soft",
    },
  },
  cell: {
    class: `${GROUND} border-2 border-layer-4 data-selected:border-fg data-selected:bg-layer-4 ${FOCUS}`,
    pieces: {
      icon: "size-6 text-fg",
      picture: "group-data-empty/part:opacity-50",
      count: "px-1 bg-layer-1 text-xs tabular-nums text-fg",
    },
  },
  detail: { class: `p-2 ${GROUND}`, pieces: { icon: "size-8 text-fg", name: "text-base text-fg", text: "text-sm text-fg" } },
  quest: {
    class: `p-2 ${GROUND}/75`,
    pieces: {
      heading: "text-xs text-fg",
      title: "text-base text-fg",
      mark: "size-dot-lg bg-fg group-data-optional/part:bg-transparent group-data-optional/part:border group-data-optional/part:border-fg group-data-failed/part:bg-danger",
      check: "size-icon-sm text-fg",
      text: "text-sm text-fg group-data-done/part:line-through group-data-failed/part:text-danger",
      count: "text-sm tabular-nums text-fg",
    },
  },
  // The colours a text's own markup asks for by name.
  "rich-text": {
    pieces: {
      muted: "text-fg-subtle",
      accent: "underline",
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
      keyword: `px-0.5 border-b border-current ${FOCUS}`,
      "gloss-title": "text-fg",
      gloss: "text-fg",
    },
  },
  viewport: {
    class: `${GROUND} ${FOCUS}`,
    pieces: {
      icon: "text-fg",
      empty: "text-sm text-fg",
      spot: "bg-fg",
      "spot-active": "bg-fg-inverse",
      hint: `px-2.5 py-1 ${GROUND}`,
      "hint-icon": "text-fg",
      "hint-text": "text-xs text-fg",
      angle: "text-xs tabular-nums text-fg",
    },
  },
  stick: {
    class: touch,
    pieces: { whole: "disabled:opacity-35", knob: "bg-fg" },
  },
  "touch-button": {
    class: `${touch} group-active/part:bg-fg-subtle`,
    pieces: { whole: "disabled:opacity-35", label: "text-xs text-fg" },
  },
  "touch-pause": {
    class: `${touch} group-active/part:bg-fg-subtle`,
    pieces: { bar: "w-1.5 h-5 bg-fg", whole: "disabled:opacity-35" },
  },
};
