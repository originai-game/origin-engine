// The styles generated effect packs come in: one row a style, one pack a row.
// A style says how its effects are drawn (the words every prompt of the pack
// starts with), what they are drawn on and how that is keyed out, and how the
// frames are cut into a sheet. It knows no effect: scripts/vfx-gen/effects.ts
// lists those, and every style gets every effect.

/** How a take's background becomes alpha. */
export type Key =
  /** On black: alpha from brightness. For light-emitting drawings; dark smoke and dark outlines are lost. */
  | "black"
  /** On flat magenta: alpha from the distance to the colour the frame's rim really has (the model
   *  draws it flat but never exactly #FF00FF, and it drifts over a clip). Keeps dark outlines, smoke and ink. */
  | "magenta";

export interface Style {
  /** The pack's name: packages/vfx-packs/<pack>, `base/vfx/<pack>/<effect>`. */
  pack: string;
  /** extension.json's description. */
  description: string;
  /** The catalogue's style tag (vfx-pack.ts manifest). */
  tag: "stylised" | "pixel" | "realistic";
  keywords: string[];
  /** How it is drawn: the prompt's opening sentences. */
  look: string;
  key: Key;
  /** A frame's side in the sheet, in pixels. */
  cell: number;
  /** Frames a one-shot effect keeps (a square number: the sheet is its root on a side). */
  frames: number;
  /** Texture filter: nearest keeps pixel art's texels. */
  filter: "linear" | "nearest";
  /** Colour levels per channel after scaling (pixel art's few tones); 0 keeps every level. */
  levels: number;
  /** Alpha is cut to on or off (pixel art, hard-edged cartoons). */
  hardAlpha: boolean;
  /** How the sprite is laid over the scene. */
  blend: "alpha" | "additive";
}

export const STYLES: readonly Style[] = [
  {
    pack: "anime",
    description: "Hand-drawn anime effects: cel-shaded shapes with hard graphic edges and a hot core, animated like key animation.",
    tag: "stylised",
    keywords: ["anime", "cel", "sakuga"],
    look: "Hand-drawn 2D anime sakuga visual effect, cel-shaded in three or four flat tones with hard graphic edges and a bright core, animated on twos like Japanese key animation.",
    key: "black", cell: 256, frames: 64, filter: "linear", levels: 0, hardAlpha: false, blend: "alpha",
  },
  {
    pack: "painterly",
    description: "Painted effects: thick brush strokes with soft blended edges and warm light, as in a painted fantasy game.",
    tag: "stylised",
    keywords: ["painted", "brush", "fantasy"],
    look: "Hand-painted 2D game visual effect in thick gouache brush strokes, visible bristle texture, soft blended edges, rich warm light, like a painted fantasy illustration in motion.",
    key: "black", cell: 256, frames: 64, filter: "linear", levels: 0, hardAlpha: false, blend: "alpha",
  },
  {
    pack: "toon",
    description: "Flat cartoon effects: simple rounded shapes in two flat tones inside a thick dark outline.",
    tag: "stylised",
    keywords: ["cartoon", "outline", "flat"],
    look: "Flat 2D cartoon visual effect, simple rounded shapes in two flat tones each inside a thick dark outline, no gradients, no glow, bouncy squash-and-stretch animation like a western cartoon.",
    key: "magenta", cell: 256, frames: 36, filter: "linear", levels: 0, hardAlpha: false, blend: "alpha",
  },
  {
    pack: "pixel",
    description: "Pixel-art effects: chunky 16-bit sprites in a few tones, no smooth gradients.",
    tag: "pixel",
    keywords: ["pixel", "16-bit", "retro"],
    look: "16-bit pixel art visual effect sprite animation, big chunky square pixels, a limited palette of five colours, crisp stepped edges, no smooth gradients, no blur, like a classic SNES role-playing game.",
    key: "magenta", cell: 96, frames: 16, filter: "nearest", levels: 6, hardAlpha: true, blend: "alpha",
  },
  {
    pack: "ink",
    description: "Ink-wash effects: black and coloured ink in wet brush strokes that bleed and dry on the page.",
    tag: "stylised",
    keywords: ["ink", "brush", "sumi-e"],
    look: "East Asian ink-wash visual effect, bold calligraphic brush strokes in black ink with one accent colour, wet edges that bleed and dry-brush streaks, splatters of ink, like sumi-e painting in motion.",
    key: "magenta", cell: 256, frames: 36, filter: "linear", levels: 0, hardAlpha: false, blend: "alpha",
  },
  {
    pack: "neon",
    description: "Neon effects: thin glowing line work and light trails, like a synthwave arcade.",
    tag: "stylised",
    keywords: ["neon", "glow", "sci-fi"],
    look: "Neon sci-fi visual effect made of thin glowing line work, geometric shards and light trails with a soft bloom, saturated electric colours, like a synthwave arcade game.",
    key: "black", cell: 256, frames: 64, filter: "linear", levels: 0, hardAlpha: false, blend: "additive",
  },
  {
    pack: "filmic",
    description: "Filmed-looking effects: simulated fire, smoke, sparks and fluid with natural light and detail.",
    tag: "realistic",
    keywords: ["realistic", "cinematic", "simulation"],
    look: "Photorealistic cinematic visual effect element, physically simulated with fine natural detail and real light, filmed at high speed as a compositing stock element.",
    key: "black", cell: 256, frames: 64, filter: "linear", levels: 0, hardAlpha: false, blend: "alpha",
  },
];

/** What a prompt calls a key's background. */
export const BACKGROUND: Record<Key, string> = {
  black: "a pure black background",
  magenta: "a perfectly flat, uniform, solid magenta (#FF00FF) background with no shading",
};
