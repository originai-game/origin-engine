import type { At } from "@origingame/engine/playtest";

export interface UiElement {
  readonly id?: string;
  readonly role?: string;
  readonly name?: string;
  readonly text?: string;
  readonly states: readonly string[];
  readonly path: string;
  readonly value: string;
  readonly kind: string;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}
export interface UiDump { readonly elements: readonly UiElement[] }

/** A key pressed and released. */
export const press = (at: number, key: string): At[] => [[at, `key_down:${key}`], [at + 0.04, `key_up:${key}`]];

/** Every text and accessible name on the screen. */
export const texts = (ui: UiDump) => ui.elements.flatMap((e) => [e.text ?? "", e.name ?? ""]).filter((s) => s !== "");

/** The texts laid out past the edge of a screen `width` by `height`. */
export const outside = (ui: UiDump, width: number, height: number) =>
  ui.elements.filter((e) => e.text && e.width > 0 && (e.x < -0.5 || e.y < -0.5 || e.x + e.width > width + 0.5 || e.y + e.height > height + 0.5)).map((e) => e.text);
