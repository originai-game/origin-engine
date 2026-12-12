/** What every playtest of the study shares: its invariants and its UI and draw readers. */

/** Solen's trust stays on its gauge, and clues never exceed the case's four. */
export const ALWAYS = ["state:rapport>=0", "state:rapport<=100", "state:clueCount<=4"];

/** The study begins: past the title, straight into the first beat. */
export const OPEN = ["0.02:show:playing"];

/** A key pressed and released. */
export function press(at: number, key: string): string[] {
  return [`${at.toFixed(2)}:key_down:${key}`, `${(at + 0.04).toFixed(2)}:key_up:${key}`];
}

export interface UiElement {
  readonly id?: string;
  readonly role?: string;
  readonly name?: string;
  readonly text?: string;
  readonly states: readonly string[];
  /** Its ancestors' ids and its own, joined by `/`. */
  readonly path: string;
  readonly class: string;
  /** `view`, `text`, `image` … */
  readonly kind: string;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface UiDump {
  readonly elements: readonly UiElement[];
}

/** Every text and accessible name the UI shows. */
export function texts(ui: UiDump): string[] {
  return ui.elements.flatMap((e) => [e.text ?? "", e.name ?? ""]).filter((s) => s !== "");
}

/** What dump_drawn writes: each entity the main camera's cull saw and why it is or is not drawn. */
export interface DrawnDump {
  readonly entities: readonly { readonly name: string; readonly reason: string; readonly drawn: number }[];
}

/** The entities the frame drew. */
export function drawn(d: DrawnDump): string[] {
  return d.entities.filter((e) => e.reason === "drawn" && e.drawn > 0).map((e) => e.name);
}

/** How many of the study's room and furniture entities a shot of the case draws at least (each shot frames a part of it). */
export const STUDY_SEEN = 3;

/** The first element showing exactly this text. */
export function elementWithText(ui: UiDump, text: string): UiElement | undefined {
  return ui.elements.find((e) => e.text === text);
}
