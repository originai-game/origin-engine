// The cavern's skin: iron, oak and lantern light, painted on the world's own
// pixel grid. Every length is counted in those pixels, so a piece's pixels are
// the size of the world's; ui.tsx and hud.tsx say what shows.
import type { Skin, SkinPart, UiFrame } from "@origingame/engine/ui";

const art = (name: string) => `base/ui/skin/${name}`;

const BONE = "#fbeec4";
const EMBER = "#ffd26a";

/** Units a pixel of the art is drawn at: the world's 240 rows on a desktop's 720, and a size a thumb can use on a phone. */
export const pixel = (screen: { readonly width: number; readonly height: number }) => (Math.min(screen.width, screen.height) < 500 ? 2 : 3);

/** The skin with a pixel of its art `px` units wide. */
export const skin = (px: number): Skin => {
  const n = (pixels: number) => `${pixels * px}px`;
  /** The HUD's face, a font pixel to an art pixel: its strokes two pixels thick, in a dark pixel line. */
  const bold = (ink: string) => {
    const line = ([[-1, 0], [2, 0], [0, -1], [1, -1], [0, 1], [1, 1], [0, 2], [1, 2]] as const).map(([x, y]) => `${n(x)}_${n(y)}_0_#17101c`);
    return [`${n(1)}_0_0_${ink}`, ...line].join(",");
  };
  const words = (ink: string) => `text-[${n(12)}] leading-[${n(15)}] uppercase text-trim tracking-[${n(1)}] text-[${ink}] text-shadow-[${bold(ink)}]`;
  /** An iron-bound board: its two ends keep their shape, its middle stretches with the words. */
  const board = (name: string, ends: number, inset: number): UiFrame => ({ src: art(name), slice: [0, ends, 0, ends], width: [0, ends * px, 0, ends * px], contentInset: [0, inset * px, 0, inset * px], fill: true, layer: "under" });
  /** An order's board; the studs in the middle of its rails keep their shape too. */
  const order = (name: string): UiFrame => ({ ...board(name, 16, 8), mode: "three-center", centerWidth: 8 });
  const entry: SkinPart = {
    class: `h-[${n(25)}] px-[${n(8)}] py-0 active:translate-y-[${n(1)}]`,
    frame: order("order"),
    states: { lit: order("order-lit") },
    pieces: { label: `text-center ${words("#a8957c")} group-data-lit/part:text-[#fff3c8] group-data-lit/part:text-shadow-[${bold("#fff3c8")}]`, mark: { class: `-start-[${n(2)}] size-[${n(12)}] z-10`, image: "base/ui/icon-shard" } },
  };
  const cap: SkinPart = {
    class: `h-[${n(14)}] min-h-0 min-w-[${n(16)}] px-[${n(4)}] py-0 pb-[${n(2)}]`,
    frame: board("keycap", 5, 3),
    pieces: { label: `text-[${n(12)}] leading-[${n(15)}] uppercase text-trim text-[#fbeec4]` },
  };
  /** Round iron with smoked glass, and a pictogram on it. */
  const round: SkinPart = { pieces: { whole: "active:scale-95 disabled:opacity-35", ring: { image: art("button") }, label: words(BONE) } };

  return {
    parts: {
      /** The hero's lantern, and the board that grows out of it. */
      vitals: { art: { src: art("vitals"), size: [1859, 775], open: { portrait: [98, 309, 520, 640], dash: [669, 511, 1773, 568] }, face: { hearts: [669, 305, 1773, 470] } } },
      "icon-meter": { class: `gap-x-[${n(1)}]`, pieces: { icon: "", empty: { class: "", image: art("heart-empty") } } },
      dash: { class: "h-full rounded-none bg-[#1a1620]", pieces: { fill: "bg-[linear-gradient(180deg,#e6fbff_0%,#e6fbff_24%,#74cdf6_24%,#74cdf6_72%,#3c86c9_72%,#3c86c9_100%)]", notch: `w-[${n(1)}] bg-[#1a1620]` } },
      "dash-spent": { class: "h-full rounded-none bg-[#1a1620]", pieces: { fill: "bg-[linear-gradient(180deg,#6f8296_0%,#6f8296_24%,#4c5e74_24%,#4c5e74_100%)]", notch: `w-[${n(1)}] bg-[#1a1620]` } },

      /** The embers gathered: one lies in the little lantern. */
      embers: { art: { src: art("embers"), size: [1445, 626], open: { shard: [84, 292, 243, 500] }, face: { count: [500, 240, 1335, 541] } } },
      "ember-count": { class: `${words(EMBER)} tabular-nums` },

      /** The guardian's brow over his life, which runs molten in the stone. */
      guardian: { class: "starting:opacity-0 starting:-translate-y-10 transition duration-500 ease-out", art: { src: art("boss"), size: [2073, 635], open: { health: [104, 464, 1969, 568] }, face: { name: [590, 265, 1480, 460], phase: [500, 650, 1573, 830] } }, pieces: { name: `${words(BONE)}`, phase: words(EMBER) } },
      lava: { class: "h-full rounded-none bg-[#1f1216]", pieces: { fill: { class: "", image: art("lava") }, edge: `w-[${n(1)}] bg-[#fff0a8]`, trail: "bg-[#ffe9b0]", notch: `w-[${n(1)}] bg-[#1f1216]` } },

      /** A sign with a key on it. */
      sign: { class: `h-[${n(20)}] px-[${n(6)}] gap-x-[${n(4)}] starting:opacity-0 starting:translate-y-4 transition duration-200 ease-out`, frame: board("sign", 6, 5) },
      "sign-word": { class: `${words(BONE)} whitespace-nowrap` },
      cap,
      "key-hints": { class: `gap-x-[${n(9)}]`, pieces: { label: words(BONE) } },

      /** The pause menu: a great lantern let down out of the trees, its embers lighting the orders. */
      pause: { class: "starting:-translate-y-40 starting:opacity-0 transition duration-500 ease-spring", art: { src: art("pause"), size: [976, 1480], open: { glass: [100, 560, 876, 1220] }, face: { title: [190, 402, 790, 545] } } },
      glass: { class: "bg-[linear-gradient(180deg,#120d18_0%,#1d1219_45%,#4a2013_80%,#a8481a_100%)]" },
      "pause-title": { class: words(BONE) },
      "menu-entry": entry,

      confirm: {
        class: `max-w-[92%] px-[${n(10)}] py-[${n(9)}] transition duration-200 ease-out starting:opacity-0 starting:-translate-y-6 exit:opacity-0`,
        frame: { src: art("sign"), slice: [5, 6, 5, 6], width: [5 * px, 6 * px, 5 * px, 6 * px], fill: true, tile: true, layer: "under" },
        pieces: { veil: "bg-[#0d0916]/70 transition-opacity duration-150 starting:opacity-0 exit:opacity-0", question: words(BONE), detail: `text-[${n(12)}] leading-tight text-[#c9b592]` },
      },
      answer: { class: `h-[${n(25)}] px-[${n(10)}] hover:brightness-125 active:translate-y-[${n(1)}]`, frame: order("order"), pieces: { yes: words(BONE), danger: words("#ff9a7a"), no: words(BONE) } },
      key: cap,

      /** The dark the words lie on: over the key art, and over the held cavern. */
      "title-ground": { class: "bg-gradient-to-r from-[#0c0815]/90 via-[#0c0815]/35 to-transparent" },
      held: { class: "bg-gradient-to-r from-[#0d0916]/80 via-[#0d0916]/55 to-[#0d0916]/30" },
      title: { class: `${words(BONE)} text-[${n(24)}] leading-[${n(26)}]` },
      subtitle: { class: `${words(EMBER)} tracking-[${n(5)}]` },

      /** Under the thumbs: the lantern's lid with an ember for a knob, and iron buttons. */
      stick: { pieces: { ring: { image: art("stick") }, knob: { class: `size-[${n(30)}]`, image: art("knob") } } },
      "touch-button": round,
      lever: { ...round, class: "" },
      "touch-pause": { pieces: { whole: "rounded-none active:scale-95", ring: { image: art("plate") }, bar: `w-[${n(3)}] h-[${n(11)}] bg-[#fbeec4]` } },
    },
  };
};
