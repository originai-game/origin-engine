// A game's skin: what every piece of its interface looks like, by name. The
// controls own behaviour, focus and states; they read their looks here, and a
// game's own components read theirs from the same place (`part="…"`).
import type { UiThemeDesc } from "@origingame/engine";
import { DEFAULT_PARTS } from "./default-skin.ts";
import type { UiFrame } from "./types.ts";

/** A rectangle in a picture's own pixels: left, top, right, bottom, and the radius of its corners when they are round. */
export type SkinRect = readonly [x0: number, y0: number, x1: number, y1: number, radius?: number];

/**
 * A picture drawn whole, its proportions kept, and the places in it that
 * content goes. `og inspect openings <image> --at x,y --out marked.png` suggests
 * them; look at the marked picture before they go in.
 */
export interface SkinArt {
  /** The picture: an asset id. */
  src: string;
  /** Its width and height in pixels, which `open` and `face` are measured in. */
  size: readonly [number, number];
  /** Holes cut through it, by name. What is put in one lies under the picture, so the picture's own edge trims it: a channel's liquid, a portrait. */
  open?: Readonly<Record<string, SkinRect>> | undefined;
  /** Flat painted places on it, by name. What is put on one lies over the picture: a name on a ribbon, orders on a board. */
  face?: Readonly<Record<string, SkinRect>> | undefined;
  /** What of it to show on a screen under 500 tall, where the whole of a tall picture would be too small to read: this part takes the size the `Plate` is given, and the rest runs off around it. */
  short?: SkinRect | undefined;
}

/**
 * The states a control tells its skin: `lit` (the pointer or the focus is on
 * it), `pressed` (held down, or a toggle that is on), `selected` (the chosen
 * one of a set) and `disabled`.
 */
export type SkinState = "lit" | "pressed" | "selected" | "disabled";

/** One inner piece of a control: its classes, or its classes and the picture it is filled with. */
export type SkinPiece = string | {
  /** Its classes. */
  class?: string | undefined;
  /** The picture it is filled with: an asset id. */
  image?: string | undefined;
};

/** What one kind of piece looks like. */
export interface SkinPart {
  /** Classes: its ground, inks, type, padding and motion. A state is a variant here (`data-lit:scale-105`), and in a piece (`group-data-lit/part:text-fg`). */
  class?: string | undefined;
  /** A stretched picture behind it, for a piece whose size follows its content: a button, a key. */
  frame?: UiFrame | undefined;
  /** A picture drawn whole, for a piece with a shape of its own: a boss's bar, a socket, a sign. */
  art?: SkinArt | undefined;
  /** The frame a state fades in over the resting one. */
  states?: Readonly<Partial<Record<SkinState, UiFrame>>> | undefined;
  /** Its inner pieces by the names the control's documentation gives (`label`, `fill`, `trail`). */
  pieces?: Readonly<Record<string, SkinPiece>> | undefined;
}

/** A game's skin. */
export interface Skin {
  /** The theme's values: colours, corner radii and shadows. */
  theme?: Partial<UiThemeDesc> | undefined;
  /**
   * Its parts by name. A control draws with the part of its own name
   * (`button`, `progress`) unless it is given another (`part="order"`). A part
   * is taken whole: what it leaves out is not drawn, and nothing of the
   * engine's plain look shows through it.
   */
  parts: Readonly<Record<string, SkinPart>>;
}

/** The part `name` is drawn with: the skin's, else the engine's plain one. */
export function skinPart(skin: Skin | null, name: string): SkinPart | undefined {
  return skin?.parts[name] ?? DEFAULT_PARTS[name];
}

/** The classes of a part's inner piece, "" without it. */
export function pieceClass(part: SkinPart, name: string): string {
  const piece = part.pieces?.[name];
  return typeof piece === "string" ? piece : (piece?.class ?? "");
}

/** The picture a part's inner piece is filled with. */
export function pieceImage(part: SkinPart, name: string): string | undefined {
  const piece = part.pieces?.[name];
  return typeof piece === "object" ? piece.image : undefined;
}
