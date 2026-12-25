// The keep's skin: everything the duel's HUD and the pause menu look like. The
// painted parts and where content goes in them, their type, their liquids and
// their motion. hud.tsx and ui.tsx say what a piece shows and where it stands.
import type { Skin, SkinPart, UiFrame } from "@origingame/engine/ui";

const art = (name: string) => `base/ui/skin/${name}`;

/** The channel's rim falls on what is in it. */
const RIM = "inset-shadow-[0_2px_5px_#000000b0]";
/** The strip just lost waits, then drains; the liquid itself drops at once. */
const LOST = "bg-gradient-to-b from-[#f3e3b4] to-[#a98d55] transition-layout duration-500 delay-300 ease-out";
const DROP = "transition-layout duration-100 ease-out";
const FIGURE = "font-title font-bold tabular-nums text-[#fff3dc] text-stroke-2 text-stroke-black/80 text-shadow-md";
const HIT = "font-title font-bold tabular-nums text-stroke-2 text-stroke-black/90 text-shadow-lg starting:translate-y-2 transition duration-200 ease-out";
/** A dark band that fades out at both ends, so a word reads over any sky. */
const BAND = "bg-gradient-to-r from-transparent via-[#080405]/85 to-transparent";
const FALL = "starting:opacity-0 starting:-translate-y-8 transition duration-500 ease-out";
const RISE = "starting:opacity-0 starting:translate-y-8 transition duration-500 ease-out";

/** An order's plate, cold and lit: the ends keep their shape, the middle stretches with the label. */
const plate = (name: string): UiFrame => ({ src: art(name), slice: [30, 180, 30, 180], width: [10, 60, 10, 60], contentInset: [0, 36, 0, 36], fill: true, layer: "under" });

/** An ability in its ring or rack. */
const socket = (name: string, face: readonly [number, number, number, number, number?], icon: string, size: readonly [number, number] = [256, 256]): SkinPart => ({
  art: { src: art(name), size, face: { icon: face } },
  pieces: {
    icon: `${icon} transition-opacity duration-200 group-data-dim/part:opacity-35 group-data-cooling/part:opacity-35`,
    shade: "bg-[#050304]/80",
    wait: "font-title text-2xl font-bold tabular-nums text-[#fff3dc] text-shadow-lg",
    count: "bottom-[16%] right-[18%] leading-none font-title text-base font-bold tabular-nums text-[#fff3dc] text-stroke-2 text-stroke-black/90",
    stacks: "bottom-[16%] right-[18%] leading-none font-title text-base font-bold tabular-nums text-[#fff3dc] text-stroke-2 text-stroke-black/90",
    rim: RIM,
    foot: "-mt-3",
  },
});

export const SKIN: Skin = {
  parts: {
    /** The warden's lintel: his broken crown over the name, the long channel, the thin one under it. */
    boss: { class: FALL, art: { src: art("boss"), size: [1536, 389], face: { name: [475, 114, 1055, 172], health: [150, 193, 1380, 243], posture: [250, 267, 1290, 291], phase: [400, 306, 1136, 366] } } },
    "boss-name": { class: "font-title font-semibold tracking-[0.14em] uppercase text-[#ece2cf] text-shadow-lg" },
    phase: { class: `${BAND} px-8 py-1.5 whitespace-nowrap font-title text-sm font-bold tracking-[0.2em] uppercase text-[#ffcf7a] text-stroke-2 text-stroke-black/80 text-shadow-lg transition-opacity duration-200` },
    /** The knight's medallion and the two channels that grow out of it. */
    vitals: { class: RISE, art: { src: art("vitals"), size: [1280, 476], face: { portrait: [82, 92, 377, 388, 148], health: [403, 174, 1150, 247], stamina: [416, 281, 1093, 321] } } },
    portrait: { art: { src: art("portrait"), size: [320, 320] } },
    figure: { class: FIGURE },
    blood: { class: "h-full", pieces: { fill: { class: DROP, image: art("blood") }, edge: "w-0.5 bg-gradient-to-b from-[#ffd9b0] via-[#ff7a52] to-[#a01a10]", trail: LOST, notch: "w-px bg-[#120706]/80", rim: RIM } },
    breath: { class: "h-full", pieces: { fill: { class: DROP, image: art("stamina") }, edge: "w-0.5 bg-gradient-to-b from-[#eaf3cf] via-[#a9c47a] to-[#4c6130]", rim: RIM } },
    posture: { class: "h-full", pieces: { fill: `${DROP} bg-gradient-to-b from-[#ffe1a0] via-[#e79a2c] to-[#8a4a0c]`, trail: LOST, rim: RIM } },

    sign: socket("socket-round", [46, 45, 209, 209, 82], "size-full object-cover"),
    /** The ultimate's horned ring, wider than the signs beside it. */
    ultimate: socket("socket-ultimate", [61, 69, 263, 272, 101], "size-full object-cover", [328, 380]),
    item: socket("socket-round", [46, 45, 209, 209, 82], "h-[84%] w-[84%] object-contain"),
    move: socket("socket-square", [42, 41, 215, 212], "size-full object-cover"),
    status: { ...socket("socket-square", [42, 41, 215, 212], "size-full object-cover"), class: RISE },
    /** A key's plate: the studs in the middle keep their shape. */
    key: {
      class: "h-6 min-w-8 px-2.5",
      frame: { src: art("keycap"), slice: [0, 40, 0, 40], centerWidth: 28, mode: "three-center", layer: "under" },
      pieces: { label: "font-title text-xs font-bold text-[#e9dcc3]" },
    },
    damage: { pieces: { hit: `${HIT} text-xl text-[#f4eee2]`, strong: `${HIT} text-3xl text-[#ffc552]` } },
    subtitles: { pieces: { speaker: "font-title text-xs tracking-widest uppercase text-[#fde68a] text-shadow-md", text: "font-serif text-lg text-[#fafaf9] text-shadow-lg" } },

    combo: { art: { src: art("combo"), size: [384, 384], face: { count: [45, 105, 339, 210], word: [45, 219, 339, 270] } } },
    "combo-count": { class: "font-title text-4xl leading-none font-bold tabular-nums bg-gradient-to-b from-[#fff0bd] via-[#f0b545] to-[#a9601a] bg-clip-text text-transparent text-shadow-lg" },
    "combo-word": { class: "font-title text-[11px] font-semibold tracking-[0.2em] uppercase text-[#f5dfae] text-shadow-lg" },

    /** The leaf of the keep's gate with the war banner on it; its arch runs off the top of a short screen. */
    pause: { class: "starting:opacity-0 starting:-translate-y-16 transition duration-500 ease-spring", art: { src: art("gate"), size: [750, 1400], short: [0, 292, 750, 1167], face: { place: [160, 336, 590, 368], title: [130, 420, 620, 486], orders: [75, 552, 675, 1000] } } },
    "pause-place": { class: "font-title text-sm tracking-[0.24em] uppercase text-[#f0c274] font-semibold text-shadow-lg" },
    "pause-title": { class: "font-title text-5xl leading-none font-semibold tracking-[0.1em] uppercase bg-gradient-to-b from-[#fbf4e6] via-[#cfc3ae] to-[#7d7365] bg-clip-text text-transparent text-shadow-lg" },
    /** An order on its iron plate: cold until the player is on it, then lit from within. */
    order: {
      class: "h-14 data-lit:scale-105 active:scale-[0.98] transition duration-150 ease-out",
      frame: plate("order"),
      states: { lit: plate("order-lit") },
      pieces: { label: "text-center whitespace-nowrap font-title text-base tracking-[0.16em] uppercase text-[#a59c8d] group-data-lit/part:text-[#fff0d2] text-shadow-lg transition duration-150" },
    },

    /** The diamond over a warden in sight, and the word that the gate stands open. */
    "foe-mark": { class: "rotate-45 border border-amber-100 bg-red-600 shadow-plate" },
    cue: { class: `${BAND} px-20 py-2.5 ${FALL}` },
    "cue-text": { class: "font-title text-base font-semibold tracking-[0.22em] uppercase text-[#ffcf7a] text-shadow-lg" },
    /** How the duel ended: its word, its line, what was left and the record. */
    veil: { class: "bg-black/55 backdrop-blur-sm starting:opacity-0 transition duration-200" },
    outcome: { class: "corner-cut backdrop-blur-md bg-[#120d0a]/94 border border-amber-300/35 border-y-2 border-y-amber-400/65 surface-brushed surface-filigree surface-rim px-8 py-6 shadow-float starting:scale-95 transition duration-200 ease-out" },
    "outcome-title": { class: "font-title tracking-[0.22em] uppercase text-amber-200 text-shadow-md" },
    "outcome-line": { class: "font-serif text-sm italic text-stone-300/90" },
    "outcome-row": { class: "pt-2 border-t border-amber-200/18" },
    "outcome-label": { class: "font-sans text-xs uppercase tracking-wider text-stone-400" },
    "outcome-value": { class: "font-mono text-sm font-semibold text-stone-100 tabular-nums" },
    "outcome-best": { class: "font-mono text-xs text-amber-200/90 tabular-nums" },
    hint: { class: "font-sans text-xs uppercase tracking-wider text-amber-200" },

    /** What a thumb holds: the stick in a sign's ring, an order's plate for a word, the pause in the same ring. */
    stick: { pieces: { whole: "disabled:opacity-35", ring: { image: art("socket-round") }, knob: { image: art("knob") } } },
    "touch-button": { frame: plate("order-lit"), pieces: { whole: "disabled:opacity-35", label: "font-title text-base tracking-[0.16em] uppercase whitespace-nowrap text-[#fff0d2] text-shadow-lg" } },
    "touch-pause": { pieces: { ring: { image: art("socket-round") }, bar: "w-1.5 h-4 rounded-xs bg-gradient-to-b from-[#fff0bd] to-[#c98a35] shadow-raise" } },

    /** Grounds and light over the scene. */
    "scene-top": { class: "bg-gradient-to-b from-[#060405]/75 to-transparent" },
    "scene-bottom": { class: "bg-gradient-to-t from-[#060405]/80 to-transparent" },
    dying: { class: "inset-shadow-[0_0_140px_30px_#8c0d08d0] animate-pulse" },
    held: { class: "bg-[#070910]/50" },
    "held-side": { class: "bg-gradient-to-r from-[#050304]/90 via-[#050304]/40 to-transparent" },
  },
};

/** Pictures the HUD names itself: what a socket holds. */
export const ICON = { flask: art("flask"), knives: art("knives"), kindle: art("icon-kindle"), lock: art("icon-lock"), ultimate: art("icon-ultimate"), portrait: art("portrait"), embers: art("embers") } as const;
