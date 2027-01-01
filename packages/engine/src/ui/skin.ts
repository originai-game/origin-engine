// A game's skin: what every piece of its interface looks like, by name. The
// controls own behaviour, focus and states; they read their looks here, and a
// game's own components read theirs from the same place (`part="…"`).
import type { UiFeedback, UiThemeDesc } from "@origingame/engine";
import { DEFAULT_PARTS } from "./default-skin.ts";
import type { HostProps, UiFrame } from "./types.ts";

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

/** What an event feels and sounds like. */
export interface SkinFeedback {
  /** Its haptic pattern on a gamepad or a phone; `none` keeps it still. Left out, the engine's for the event. */
  haptic?: HostProps["haptic"];
  /** The sound it plays: an asset id, or several to play one of. Left out, the engine's for the event. */
  sound?: string | readonly string[] | undefined;
}

/**
 * Feedback by the event it answers. A control tells `hover`, `focus`,
 * `press`, `confirm` (a press by key or pad), `select`, `toggle`, `tab`,
 * `back`, `step`, `open`, `close` and `error`, and an on-screen control
 * `touch` as a thumb comes down on it. A node's `cue` tells its own name (a
 * bar's `shake`, a socket's `pop` when it is ready again), and its `sound` and
 * `playUiFeedback` any other. An event left out takes what it falls back
 * to here first (`confirm` and `back` to `press`, `toggle` and `tab` to
 * `select`, `focus` to `hover`).
 */
export type SkinFeedbacks = Readonly<Record<string, SkinFeedback>>;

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
  /** What its events feel and sound like, and those of what is in it. An event left out is the skin's (`Skin.feedback`). */
  feedback?: SkinFeedbacks | undefined;
  /** Its inner pieces by the names the control's documentation gives (`label`, `fill`, `trail`). */
  pieces?: Readonly<Record<string, SkinPiece>> | undefined;
}

/** When one beat of a timeline comes, and how. */
export interface SkinBeat {
  /** Seconds after the timeline starts. */
  at: number;
  /** Seconds between one and the next of a row of them (`<Beat index>`). */
  every?: number | undefined;
  /** Seconds its content takes to go from nothing to the whole, for one that counts up or fills. */
  lasts?: number | undefined;
  /** Its classes. `data-waiting:` is what it comes from, on its `transition`: `transition duration-300 ease-spring data-waiting:opacity-0 data-waiting:scale-150`. It keeps its place while it waits, and nobody can see or press it. */
  class?: string | undefined;
  /** The motion cue it lands with (`stamp`, `shake`, `pop`). */
  cue?: HostProps["cue"];
  /** What it feels and sounds like as it comes. */
  feedback?: SkinFeedback | undefined;
  /** An effect that plays at its middle as it comes, over it: the asset id of an emitter or a composed effect, in CSS px. */
  effect?: string | undefined;
}

/** A moment of the interface, beat by beat (`Timeline`). */
export type SkinTimeline = Readonly<Record<string, SkinBeat>>;

/**
 * The look of a game's interface, designed for that game: every piece of its HUD and menus by name, and the one place their looks are written. `og check` refuses a colour, a border, a radius, a shadow or a finish in the `class` of any other module (OG9111). A part the skin leaves out has the engine's plain look, a stand-in while the game is built and no design; `og inspect ui` names those still on the screen.
 *
 * Also known as: hud art direction, game ui look, ui art direction, ui design, hud design, menu design, ui style, ui theme, visual style of the interface, minimal hud, modern ui, painted ui, reskin
 *
 * Design it before the first HUD or menu is written, from the whole screen down:
 *
 * **1. A frame**, once the game runs; the design need not wait for it. Capture a real moment of play: `og run . --headless --size 1920x1080 --commands "wait:3;screenshot:play.png;quit"`.
 *
 * **2. An idea.** Say in a line what the interface is in this game's world: a co-driver's pace notes, a harbour's painted boards, a thief's cut paper, light on a visor, bare numerals in one fine face. Its lettering, shapes, colours and motion follow from that line; a game of another kind has another.
 *
 * **3. The whole screen.** `og brief uiScreen "<each element and its words>" --reference og-out/play.png` writes the request for an image model, which takes the frame with it; without `--reference` it asks for a scene of this game behind. Draw two or three that differ in idea, look at them, keep one in the project and name it in `designs` (`playing: "design/hud.png"`): `og preview ui --screen playing` then lays it over the game. The pause menu, the title, the settings and the result are drawn the same way, with the kept one as a further `--reference`, and named there too. A game played on phones has the same moment drawn again for a phone held sideways, with `--aspect 13:6`, the kept one as `--reference` and its controls among the elements: the stick, a button for each action, the pause, in the same set (`"playing/phoneLandscape": "design/hud-phone.png"`). The engine draws none of them by itself. Each is drawn before any of its pieces: it decides their places and sizes and what has a plate at all, and as their `--reference` it makes them one set. With no image model, lay the screen out over the frame as shapes and lettering (an SVG) and look at that.
 *
 * **4. Its pieces.** Take the design apart. Each piece is made in the way that suits it, and one skin mixes them. Painted, for ornament, wear and illustration: `og brief uiPart "<piece>" --reference design/hud.png`, its other states with `og brief uiState`, then `og process cut` trims them alike. Built, for plates, rails, sockets, dials and keys: `file:ui-part` makes them at cook from solids of metal, wood, stone, paper, leather, cloth, glass or enamel, with no image model. Drawn by classes, for flat shapes, gradients, lines and lettering, with `Path` and `file:uiMaterial` for what classes cannot say.
 *
 * **5. The places in them.** `og inspect openings piece.png --at x,y --out marked.png` measures where content goes in a picture; look at the marked picture before the numbers go into `art`.
 *
 * **6. The parts.** A picture is an asset (`file.import({ kind: "texture", source: "assets/ui/plate.png" })`), named by a part's `art` (drawn whole, for a `Plate`), its `frame` and `states` (stretched round its content) or a piece's `image`. `og preview ui --skin` draws them all at the sizes they stretch to.
 *
 * Write the pause menu's and the settings' parts with the HUD's: `scrim`, `menu-entry`, `page`, `row`, `slider`, `switch`, `select` (its open list is `menu` and `menu-item`) and `key`. What a thumb holds on a phone is a part like any other: `VirtualJoystick`, `TouchButton` and `TouchPause` join a part of yours to an action, in the `touch` of `Hud`, where you place them (`og api show Hud`). Without them those screens are the engine's plain look: words on flat black, with no shape, colour or lettering of the game's. Each control says at its `part` prop what there is to draw (`og api show MenuEntry`): its pieces, and the states it tells. Text of the HUD wears a dark halo that keeps it readable over the scene; on a plate of its own `text-shadow-none` takes it off. Shapes that lean, turn or are cut are classes: `class:transform`, `class:corner`.
 *
 * A face of the game's own is an asset, given its role when the game starts: `font-display`, `font-title`, and `font` for the rest.
 *
 * ```ts
 * // content/fonts/game.ts, which makes `base/fonts/game`
 * export default file.import({ kind: "font", source: "assets/fonts/game.ttf" });
 * // in the game's start
 * og.ui.configure(world, { displayFont: must(og.load.font(world, "base/fonts/game")) });
 * ```
 *
 * **7. The comparison.** `og preview ui --screen playing` writes `compare-playing.png`, the design over the screen as it is now (`--screen 'playing=<commands>'` plays to the moment drawn). Look at it and change what differs until they agree: places, sizes, what has a plate and what has none. Then `--breakpoints phoneLandscape`, which lays the phone's own design over the phone (`compare-playing-phoneLandscape.png`), and `phonePortrait` if it is played upright. Do it for every screen, and once more when the game is finished.
 *
 * A modern or minimal interface is designed by the same steps, and needs them more: with few pieces, each one shows. What carries it is lettering (a face chosen for the game, and few sizes far apart: a large figure, a small label), one shape repeated everywhere (a slant, a notch, a ring, a hairline), one colour kept for what matters now, one grid for every edge, and exact motion. Text on a see-through strip is what is left when none of that was chosen.
 *
 * A slanted piece leans in one of two ways. A flat one is turned by its class, `-skew-x-12` or `-rotate-3` on the part, and its lettering stands up again with the opposite, `skew-x-12`, on the piece; a press follows the shape as drawn. A painted one is drawn already leaning (say so in its brief), its `art` places are the upright rectangles inside it, and what lies in them takes the same turn, `<Opening name="label" class="-rotate-3">`.
 */
export interface Skin {
  /** The theme's values: colours, corner radii and shadows. */
  theme?: Partial<UiThemeDesc> | undefined;
  /** The moments a `Timeline` plays, by its `name`: a result, a level gained, a chest opened. */
  timelines?: Readonly<Record<string, SkinTimeline>> | undefined;
  /** What the events of every part feel and sound like. */
  feedback?: SkinFeedbacks | undefined;
  /**
   * Its parts by name. A control draws with the part of its own name
   * (`button`, `progress`) unless it is given another (`part="order"`). A part
   * is taken whole: what it leaves out is not drawn, and nothing of the
   * engine's plain look shows through it.
   */
  parts: Readonly<Record<string, SkinPart>>;
  /**
   * The picture each screen is made from, by the screen's name: `playing:
   * "design/hud.png"`, a PNG of the project, from its root. The game does not
   * ship it. One drawn for a breakpoint has it after the name:
   * `"playing/phoneLandscape": "design/hud-phone.png"`. `og preview ui` lays
   * each over the screen as it is now (`compare-playing.png`,
   * `compare-playing-phoneLandscape.png`).
   */
  designs?: Readonly<Record<string, string>> | undefined;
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

/** The cue a beat comes with; one with no motion of its own is only an event. */
export function beatCue(beat: SkinBeat): string {
  return beat.cue ?? "come";
}

/** A skin's feedback as the engine takes it (`UiDesc.feedback`). */
export function skinFeedback(skin: Skin): UiFeedback[] {
  const of = (part: string, events: SkinFeedbacks | undefined) => Object.entries(events ?? {}).map(([event, f]) => ({
    part, event, haptic: f.haptic ?? "", sounds: typeof f.sound === "string" ? [f.sound] : [...(f.sound ?? [])],
  }));
  return [
    ...of("", skin.feedback),
    ...Object.entries(skin.parts).flatMap(([name, part]) => of(name, part.feedback)),
    // A beat is a scope of its own, and its cue the event.
    ...Object.entries(skin.timelines ?? {}).flatMap(([name, beats]) =>
      Object.entries(beats).flatMap(([beat, b]) => of(`${name}/${beat}`, b.feedback && { [beatCue(b)]: b.feedback }))),
  ];
}
