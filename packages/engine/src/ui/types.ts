// The public shapes of @origingame/engine/ui: the nodes, children, events
// and props of the host elements.
// og api gen emits types/ui.d.ts from src/ui/index.ts, which re-exports these.

import type { Entity, Texture, UiMaterialBinding, UiRect, UiScrollExtents, World } from "@origingame/engine";
export type { UiMaterialBinding } from "@origingame/engine";

declare global {
  namespace JSX {
    type Element = UiChild;
    // Tags are PascalCase imports: no intrinsic elements.
    interface IntrinsicElements {}
    interface ElementChildrenAttribute { children: {} }
  }
}

/** A node the renderer made: a handle on the UI tree's node `id`. */
export interface UiNode {
  /** The node's id in the UI tree. */
  readonly id: number;
}
/** What a child expression may give: nodes, text, nothing, lists and functions of them. */
export type UiChild = UiNode | string | number | boolean | null | undefined | UiChild[] | (() => UiChild);
/** What an event handler is given. */
export interface UiEvent {
  /** The world the UI belongs to, for writing intents and commands. */
  readonly world: World;
  /** The event's name without `on`, in lower case: `press`, `key`, `change`, `dragend`. */
  readonly type: string;
  /** The pointer on the UI's surface (`onWheel`: the wheel's deltas). */
  readonly x: number;
  /** As `x`, down the surface. */
  readonly y: number;
  /** A key's name (`onKey`) or the input action (`onAction`). */
  readonly key: string;
  /**
   * A control's new value (`onChange`); a hold's progress, 0 to 1, "0" when
   * let go early (`onHold`); `"2"` on a
   * double press's second `onPress`.
   */
  readonly value: string;
  /** Parent-relative layout box, or surface-space pointer/drag box. */
  readonly bounds: UiRect | null;
  /** Viewport and content extents for scroll events. */
  readonly scroll: UiScrollExtents | null;
}

type Handler = ((e: UiEvent) => void) | undefined;

/** Direct nine-slice / three-slice frame applied to a `<View>` without a theme pack slot. */
export interface UiFrame {
  /** Texture handle (or asset id string, resolved on mount). */
  src: number | string;
  /** Slice insets in texture pixels: uniform, `[vertical, horizontal]`, or `[top, right, bottom, left]`. */
  slice: number | readonly [number, number] | readonly [number, number, number, number];
  /** Rendered border widths in CSS px (defaults to `slice`). */
  width?: number | readonly [number, number] | readonly [number, number, number, number] | undefined;
  /** `width` on a screen under 500 tall, a phone on its side, where borders sized for a monitor crowd out what they frame. */
  short?: number | readonly [number, number] | readonly [number, number, number, number] | undefined;
  /** Whether to draw the center slice (default `false` for hollow bezels). */
  fill?: boolean | undefined;
  /** Tile edges and center instead of stretching (default `false`). */
  tile?: boolean | undefined;
  /** Tint the frame with the element's ink color (default `false`). */
  tint?: boolean | undefined;
  /** Mapping mode: `"nine"` (default), `"three-center"`, or `"stretch"`. */
  mode?: "nine" | "three-center" | "stretch" | undefined;
  /** Paint layer relative to children: `"over"` (default for hollow `nine`) or `"under"`. */
  layer?: "under" | "over" | undefined;
  /** Minimum safe content inset enforced on layout padding (CSS px; defaults to `width`, and to `short` where that holds). */
  contentInset?: number | readonly [number, number] | readonly [number, number, number, number] | undefined;
  /** Visual background/clip inset inside carved outer corners (CSS px). */
  fillInset?: number | readonly [number, number] | readonly [number, number, number, number] | undefined;
  /** Center medallion width in texture pixels for `"three-center"` mode. */
  centerWidth?: number | undefined;
}

/** What every host element takes. Every optional prop also takes `undefined`. */
export interface HostProps {
  /** Its Tailwind utility classes (`flex gap-2 text-fg`). `og api list --kind class` lists the theme's names and the engine's own utilities; `og check` reports any class that does not resolve. */
  class?: string | undefined;
  /** Draws it with this part of the game's skin (`setSkin`): the part's classes, under its own, and its frame. How a component of the game's own takes the skin's look. */
  part?: string | undefined;
  /** Direct nine-slice / three-slice frame box model on this element. */
  frame?: UiFrame | null | undefined;
  /** A custom UI material (`og.load.uiMaterial`) drawn as its box's fill, with its parameters. */
  material?: UiMaterialBinding | undefined;
  /** Classes by name, each on while its value is true. */
  classList?: Record<string, boolean | undefined> | undefined;
  /** Inline declarations beside its classes, as text (`"width: 40%"`) or an object (`{ width: "40%" }`, camelCase keys); for a value no class states. */
  style?: string | Record<string, string | number | undefined> | undefined;
  /** Direct X-axis scale transform (retable fast path: zero layout, zero geometry clone). */
  scaleX?: number | undefined;
  /** Direct Y-axis scale transform (retable fast path). */
  scaleY?: number | undefined;
  /** Direct X-axis pixel translation (retable fast path). */
  translateX?: number | undefined;
  /** Direct Y-axis pixel translation (retable fast path). */
  translateY?: number | undefined;
  /** Direct rotation in radians (retable fast path). */
  rotateRad?: number | undefined;
  /** Direct opacity multiplier in 0..1 (retable fast path). */
  directOpacity?: number | undefined;
  /** Given the node once it is made: a function, or a signal whose `set` takes it. */
  ref?: ((node: UiNode) => void) | { set(node: UiNode): void } | undefined;
  /** What it holds: nodes, text, lists and functions of them. */
  children?: UiChild;
  /** It was activated: a click or tap let go on it, or Enter, Space or `confirm` with the focus on it. `value` is `"2"` on a double press's second. Hearing it makes the node a focus stop. */
  onPress?: Handler;
  /** The same activation as `onPress`, for a second listener on one node. */
  onTap?: Handler;
  /** A pointer went down on it, at `x`, `y`. */
  onPointerDown?: Handler;
  /** A pointer moved over it, at `x`, `y`. */
  onPointerMove?: Handler;
  /** A pointer came over it. */
  onPointerEnter?: Handler;
  /** A pointer left it. */
  onPointerLeave?: Handler;
  /** A pointer that went down on it was let go, at `x`, `y`. */
  onPointerUp?: Handler;
  /** The wheel turned over it: `x`, `y` its deltas. */
  onWheel?: Handler;
  /** The focus came to it, or came into it from outside (a row hears the focus reach its control). */
  onFocus?: Handler;
  /** The focus left it, or left it for somewhere outside it. */
  onBlur?: Handler;
  /** A key went down with the focus in it: `key` its name (`ArrowUp`, `Enter`). `keys` limits which. */
  onKey?: Handler;
  /** The key codes `onKey` takes, space separated (`"Home End PageUp"`); without it, every key. Any other key passes on: an arrow it does not list moves the focus as if it did not listen. */
  keys?: string | undefined;
  /** Its value changed (an `Input`'s text): `value` the new one. */
  onChange?: Handler;
  /** A finger held still on it for 0.5 s; its release then presses nothing. `value` is its box. */
  onLongPress?: Handler;
  /** A held press, with `hold` set: its progress each frame in `value`, 0 to 1 when it completes; "0" when it lets go early. */
  onHold?: Handler;
  /** How long a press must be held for `onHold` to complete, in seconds. */
  hold?: number | undefined;
  /** Optional input action name whose hold drives this node's `hold` timer (instead of requiring `"confirm"`). */
  holdAction?: string | undefined;
  /** Takes focus when it appears (a menu's first entry); on a container that takes no focus itself, its first focusable descendant does (a page's list of rows). Pass a string key to re-trigger focus when the key changes. */
  autofocus?: boolean | string | undefined;
  /** Its focusable descendants are one group for the arrows and the d-pad: they move among its members first; at its edge `"stop"` leaves it for the control beyond, `"wrap"` goes round inside it. */
  focusGroup?: "stop" | "wrap" | undefined;
  /** With `focusGroup`: focus coming back into it lands on the member it last had. */
  focusMemory?: boolean | undefined;
  /** It marks the focus itself (a row the list's cursor stands behind): the control that has the focus inside it, or it, draws no focus ring. */
  focusCursor?: boolean | undefined;
  /** With `focusGroup`: the group is one Tab stop (a tab list, a radio group, a toolbar). Tab enters it at its focused member, else its selected, checked or pressed one, else the one it last had, else its first; the arrows move among them all. */
  focusRoving?: boolean | undefined;
  /** Explicit directional focus target (`name` or `agentId`) when navigating Up from this control. */
  focusNextUp?: string | undefined;
  /** Explicit directional focus target (`name` or `agentId`) when navigating Down from this control. */
  focusNextDown?: string | undefined;
  /** Explicit directional focus target (`name` or `agentId`) when navigating Left from this control. */
  focusNextLeft?: string | undefined;
  /** Explicit directional focus target (`name` or `agentId`) when navigating Right from this control. */
  focusNextRight?: string | undefined;
  /** Makes it draggable, carrying this data: a press moved past the slop picks it up, as do Enter, Space or `confirm` on it when focused. */
  draggable?: string | undefined;
  /** Makes it a drop target with this id: a carried node let go over it, or put down while it has the focus, drops here. While a node is carried by the keys, targets are focus stops. */
  dropTarget?: string | undefined;
  /** Space-separated `draggable` data tokens or prefixes this `dropTarget` accepts (e.g. `"weapon armor"`, `"card:"`, `"item:*"`). Empty accepts any draggable. */
  dropAccept?: string | undefined;
  /** It was picked up: `key` its `draggable` data, `value` its box. */
  onDragStart?: Handler;
  /** It moved while carried: `key` its data, `value` the `dropTarget` under it (or focused), "" over none. */
  onDragMove?: Handler;
  /** It was put down: `key` its data, `value` the target's id, "" when cancelled (Escape, `back`, or let go over no target). */
  onDragEnd?: Handler;
  /** A carried node was dropped on this target: `key` that node's data, `value` this target's box. */
  onDrop?: Handler;
  /** Two fingers that went down on it pinch: `key` is "start", "move" or "end", `value` the scale since they began, x and y their midpoint. */
  onPinch?: Handler;
  /** Two fingers that went down on it turn: as `onPinch`, `value` the turn since they began in radians, clockwise on screen. */
  onRotate?: Handler;
  /** A pointer that went down on it was let go moving fast (300 px/s, 10 px): `key` its way, "left", "right", "up" or "down"; `value` its velocity, "vx vy" in px/s. A pinch's fingers swipe nothing. */
  onSwipe?: Handler;
  /**
   * A context menu was asked for on it: the secondary button (a right
   * click) went down over it, at `x`, `y`; or Shift+F10 or the Menu key
   * was pressed with the focus in it, `value` `"key"` and `x`, `y` its
   * box's bottom start.
   */
  onContextMenu?: Handler;
  /**
   * Its scroll moved (a `Scroll`), once a frame: `x`, `y` the offset,
   * `value` `"viewportWidth viewportHeight contentWidth contentHeight"`.
   */
  onScroll?: Handler;
  /** First layout, then changes to its parent-relative border box in bounds. Before transforms; not a pointer event. Hidden nodes report again when shown. */
  onLayout?: Handler;
  /**
   * The node it flies to, by that node's `name`, from where `anchor` puts it (an entity, a world point or another node):
   * centre to centre over `flyTime` seconds (0.6) after resting `flyDelay` seconds, its path `flyArc` px above the straight
   * line at its middle. It stays there after; `onArrive` fires once. Reduced motion skips the path and arrives on time.
   */
  flyTo?: string | undefined;
  /** Seconds a flight to `flyTo` takes. Default 0.6. */
  flyTime?: number | undefined;
  /** Seconds it rests where it is anchored before it flies. Default 0. */
  flyDelay?: number | undefined;
  /** Px its flight rises above the straight line at its middle; negative dips. Default 0. */
  flyArc?: number | undefined;
  /** It reached its `flyTo` node: x and y that node's centre. */
  onArrive?: Handler;
  /** An event of the effect an `<Effect>` plays came (a composed effect's `event` or `impact`): `key` its name, x and y the effect's origin. */
  onCue?: Handler;
  /** The actions an agent may call on it (the probe's `ui_act`), space separated; a definePrimitive root publishes its `agent.actions` here. */
  agentActions?: string | undefined;
  /** The stable id the probe names it by: its element's id in `dump_ui`, `touch` and `touch_move_to`, and the `#id` selector of `ui`; a definePrimitive root carries its instance id. */
  agentId?: string | undefined;
  /** An agent called one of its `agentActions`: `key` the action, `value` its argument as text ("" for none). */
  onAgent?: Handler;
  /** A `Scroll`'s own bar (`Scrollbar.track`, `Scrollbar.thumb`): its thumb follows the scroll and drags it; `false` hides it, `"x"` or `"y"` shows only that axis. Default true. */
  scrollbar?: boolean | "x" | "y" | undefined;
  /** Programmatic vertical scroll offset in CSS px on a `<Scroll>` container. */
  scrollTop?: number | undefined;
  /** Programmatic horizontal scroll offset in CSS px on a `<Scroll>` container. */
  scrollLeft?: number | undefined;
  /** An on-screen stick: its box feeds this input action's x and y (from its centre, y up, over the radius of the ring its `knob` node rides in), with no handler. Like `touchPad` and `touchButton`, it is `active:` while a touch holds it. */
  touchStick?: string | undefined;
  /** Centre a `touchStick` where its finger lands: its knob's ring moves there from where it rests. Its box remains the activation zone. */
  floatingStick?: boolean | undefined;
  /** A look pad: feed this action the drag since the last fixed tick in CSS px (x right, y up), not a stick deflection. Holding still reads zero. */
  touchLook?: string | undefined;
  /** An on-screen d-pad: its box feeds this input action, the nearest of eight directions. Held, it carries the way it reads as `data-dir-up`, `data-dir-right`, `data-dir-down` and `data-dir-left` (two on a diagonal), so a class lights the pressed arm (`group-data-dir-up/pad:`). */
  touchPad?: string | undefined;
  /** An on-screen button: its box presses this input action while a touch that started on it is held. */
  touchButton?: string | undefined;
  /** A `touchButton`'s aim: its drag feeds this two-axis action (from its centre, y up, past `deadZone`) out to the ring its `knob` node rides in. Held, it carries `data-aiming`, and `data-cancel` while the finger is over a `touchCancel`. */
  touchAim?: string | undefined;
  /** What a `touchButton` gives a one-axis action while it is held: 1, or -1 for the other way (steering left). */
  touchValue?: number | undefined;
  /** A cancel target for aimed buttons: an aimed `touchButton` let go over its box releases as cancelled (`ActionState.cancelled`) and aims nothing while over it. It carries `data-aiming` while any aimed button is held and `data-cancel` while one's finger is over it. The value names it; it feeds no action. */
  touchCancel?: string | undefined;
  /** A `touchStick`'s or a `touchAim`'s dead zone, a ratio of its reach (the ring its `knob` node rides in, else its radius) from 0 to 0.95; 0 is the default 0.15. */
  deadZone?: number | undefined;
  /** Inside a `touchStick`: it moves with the stick's knob as og-input reads it. */
  knob?: boolean | undefined;
  /** Input actions handled where focus is (`{ confirm, details }`); the event's `key` names the action. */
  onAction?: Record<string, Handler> | undefined;
  /** It takes no press and no focus, a press on it sounds `error`, and `disabled:` classes apply. */
  disabled?: boolean | undefined;
  /** 0 or more makes it a focus stop, a negative one takes it out; without it a node that hears presses, and an `Input`, is one. */
  tabIndex?: number | undefined;
  /** The binding glyph of this input action (a Text's content): the pack's icon for it on the last-used device, an ink mask one em square, else its name (`E`, `LB`). */
  glyph?: string | undefined;
  /** What a `glyph` Text shows on a device its action has no binding on (a key-only action while a pad is in use); default nothing. */
  glyphFallback?: string | undefined;
  /**
   * The UI sound event this node plays when it first paints, once (from the
   * engine's built-in UI SFX bank; fallback mapping: toggle and tab -> select,
   * purchase -> confirm, levelup and unlock -> reward, countdown -> press,
   * tick, step and swipe -> select, notify -> open).
   */
  sound?: "open" | "close" | "error" | "reward" | "toggle" | "tab" | "levelup" | "purchase" | "countdown" | "tick" | "step" | "swipe" | "notify" | "unlock" | undefined;
  /** The pack sound event played once when this node is removed from the tree (for example `"close"` on a dialog, sheet, popover or menu). */
  exitSound?: "open" | "close" | "error" | "reward" | "toggle" | "tab" | "levelup" | "purchase" | "countdown" | "tick" | "step" | "swipe" | "notify" | "unlock" | undefined;
  /** Haptic preset played when this node fires a non-hover interaction or sound cue (`"none"` silences the pack/default haptic). */
  haptic?: "tick" | "tap" | "thud" | "double" | "buzz" | "success" | "warning" | "error" | "none" | undefined;
  /** The skin's part whose `feedback` this node's events play, and those of what is in it; a `part` sets it. */
  feedback?: string | undefined;
  /** One-shot motion cue played over the node's resting style (`"shake"`, `"flash"`, `"recoil"`, `"beat"`, `"nudge"`, `"stamp"`, `"pop"`, `"trauma"`). Fires when `cueKey` changes (or when `cue` is set without `cueKey`). */
  cue?: "shake" | "flash" | "recoil" | "beat" | "nudge" | "stamp" | "pop" | "trauma" | string | undefined;
  /** Event key / counter that re-triggers `cue` whenever it changes (`0`, `false`, or empty stays silent so initial zero counters do not fire on mount). */
  cueKey?: number | string | undefined;
  /** Adds UI-layer trauma shake (`0..1`) when set to a positive value. */
  trauma?: number | undefined;
  /** Native post-layout typewriter reveal count on `<Text>`: reveals the first `N` characters with frontier fade/lift and zero line-wrap jumping (`-1` or omitted shows all). */
  revealChars?: number | undefined;
  /** Per-character kinetic text effect on `<Text>` or nested rich spans (disabled cleanly under reduced motion). */
  charFx?: "wave" | "shake" | "jitter" | "pop" | "rainbow" | undefined;
  /** Its WAI-ARIA role: what screen readers and the probe's selectors (`button/Resume`) name it by. */
  role?: string | undefined;
  /** Its name for screen readers and agents (the probe's UI tree); a control with no text of its own needs one. */
  label?: string | undefined;
  /** A longer account of it for screen readers, read after its label. */
  description?: string | undefined;
  /** A checkbox's or switch's state for screen readers; `"mixed"` is partly checked. */
  checked?: boolean | "mixed" | undefined;
  /** A toggle button's state for screen readers. */
  pressed?: boolean | "mixed" | undefined;
  /** The chosen one of a set (a tab, an option, a row). */
  selected?: boolean | undefined;
  /** Whether what it opens (a menu, a section) is open. */
  expanded?: boolean | undefined;
  /** It is loading: screen readers wait for it. */
  busy?: boolean | undefined;
  /** Its value fails the game's checks: screen readers say invalid, and `aria-invalid:` classes apply. */
  invalid?: boolean | undefined;
  /** Its value can be read and focused, but not edited. */
  readOnly?: boolean | undefined;
  /** The game requires a value; validation remains game-owned. */
  required?: boolean | undefined;
  /** The one of a set the player is at (the page of a breadcrumb, the step of a wizard). */
  current?: boolean | undefined;
  /** Out of the accessibility tree while still drawn (a decoration). */
  hidden?: boolean | undefined;
  /** A dialog that owns the screen: screen readers see only it. */
  modal?: boolean | undefined;
  /** A heading's level, 1 to 6. */
  level?: number | undefined;
  /** Announces its changes: `polite` when the reader is free, `assertive` at once, `off` never. */
  live?: "polite" | "assertive" | "off" | undefined;
  /** A meter's or slider's least value, for screen readers. */
  valueMin?: number | undefined;
  /** A meter's or slider's greatest value. */
  valueMax?: number | undefined;
  /** A meter's or slider's value now. */
  valueNow?: number | undefined;
  /** Its value as words (`"3 of 5"`), read in place of `valueNow`. */
  valueText?: string | undefined;
  /**
   * Analytic antialiased radial wipe of the box's fill, gradient, border
   * (arc gauge), or image (`Image`'s `src` or a pack's `nine-<name>`): the
   * share shown, 0 to 1 (1 whole), bound per tick; from `wipeStart` radians
   * (0 up), clockwise unless `wipeCcw`.
   */
  wipe?: number | undefined;
  /** Where `wipe` starts, in radians: 0 up, clockwise. Default 0. */
  wipeStart?: number | undefined;
  /** `wipe` runs counterclockwise. */
  wipeCcw?: boolean | undefined;
  /** Draw circular radial-wipe border rings with analytic semicircular endcaps (`sd_arc_round`). */
  wipeRound?: boolean | undefined;
  /**
   * Sits on an entity or a world point `[x, y, z]` instead of in its
   * parent's flow: its box's top left at that point as the tick's camera
   * sees it, at its laid-out size (move it with `translate-*` classes, such
   * as `-translate-x-1/2 -translate-y-full` to stand over it). Off the
   * screen, behind the camera or on a dead entity it is hidden (unless
   * `clamp`): it paints nothing, takes no press and leaves the
   * accessibility tree. Never seen by the simulation.
   * World anchors move to the nearest free position around visible HUD
   * bands and docks (`data-anchor-obstacle`), within the safe area; with
   * `clamp` around what the touch controls draw too. They
   * hide only when no free position fits; UI-node popups keep their own placement.
   *
   * A string anchors it to the UI node of that `name` instead: its top
   * left at that node's laid-out box's top left, `lift`'s x and y fractions
   * of that box's size (`lift={[0, 1, 0]}` stands under it), following it
   * every frame; hidden while no node of that name shows. `occlusion`,
   * `declutter` and `clamp` are for world anchors.
   */
  anchor?: Entity | readonly [number, number, number] | string | null | undefined;
  /** The anchor's offset in world units, such as `[0, 2, 0]` over a head. */
  lift?: readonly [number, number, number] | undefined;
  /**
   * Behind a drawn mesh, as the tick's camera sees the anchor's point
   * (other than its own entity's): `fade` draws it at 0.35 opacity, `hide`
   * hides it; `depth` and `depth-fade` run per-pixel GPU occlusion against the
   * scene depth buffer (hard clip or 0.35 dimmed silhouette behind walls).
   */
  occlusion?: "none" | "fade" | "hide" | "depth" | "depth-fade" | undefined;
  /**
   * Projects an anchored panel as a true 3D diegetic plane in world space with
   * physical size `[width, height]` in world units (or a single `width` preserving
   * the layout box's aspect ratio). Renders with projective perspective and
   * accurate inverse-homography pointer hit testing. The panel's middle, not
   * its top left, stands on the anchor.
   */
  worldSize?: number | readonly [number, number] | undefined;
  /**
   * World-space surface normal `[nx, ny, nz]` for a 3D diegetic `worldSize`
   * panel. Omit to billboard toward the camera.
   */
  worldNormal?: readonly [number, number, number] | undefined;
  /**
   * Over another anchored element that declutters: `stack` moves it
   * straight up clear of it, `hide` hides it. Higher `priority`, then the
   * nearer, keeps its place.
   */
  declutter?: "none" | "stack" | "hide" | undefined;
  /**
   * A world anchor keeps the world point its entity had when the node was
   * first seen, instead of following it: a damage number stays where the
   * hit landed, and still shows when the hit killed its entity. Default false.
   */
  anchorPin?: boolean | undefined;
  /** Which of two decluttering anchors keeps its place: higher first (0). */
  priority?: number | undefined;
  /**
   * `edge`: off the screen or behind the camera it stays, pinned
   * `clampMargin` px (24) inside the screen's edge toward its point, and
   * carries `data-clamped` and `data-edge-top|right|bottom|left`. Anchored
   * to a UI node (a tooltip, a popover), its drawn box shifts along each
   * axis to stay `clampMargin` px inside the screen.
   */
  clamp?: "none" | "edge" | undefined;
  /** How far inside the screen's edge `clamp` keeps it, in px (number or 1/2/4-value margin string). Default 24. */
  clampMargin?: number | string | undefined;
  /** Floating UI placement relative to a named UI node anchor (`"bottom-start"`, `"top"`, `"right-end"`, etc.). */
  anchorPlacement?: string | undefined;
  /** Gap in px between a floating node and its UI anchor (default 4). */
  anchorOffset?: number | undefined;
  /** Whether a floating UI node flips to the opposite side when overflowing the viewport (default true). */
  anchorFlip?: boolean | undefined;
  /** Whether a floating UI node matches the width of its UI anchor (default false). */
  anchorMatchWidth?: boolean | undefined;
  /** Whether a floating UI node constrains its max width/height to available viewport space (default false). */
  anchorConstrainSize?: boolean | undefined;
  /** Safe-area boundary used for floating UI node clamping/flipping (`"safe"` | `"hud"` | `"none"`). */
  anchorSafeArea?: "safe" | "hud" | "none" | undefined;
  /** Draws it smaller when what it lays out in its flow is larger than its parent's box, down to this share of its size, 0 to 1; it scrolls when even that is too large. It is laid out as much larger as it is drawn smaller. For a box that fills its parent (`size-full`), as `Screen` does its content. */
  shrinkTo?: number | undefined;
  /** With `shrinkTo`, for a layer whose pieces are placed by hand (`absolute`), as `Hud` holds its `children`: it is drawn smaller for words and controls past its edge. A picture may reach over it, and so may what moves: what a class or a `style` changed from frame to frame carries, wherever it stops, what a transform prop places, what hangs on a `WorldAnchor`, and what lies wholly outside. It never scrolls. */
  shrinkPlaced?: boolean | undefined;
  /** Rotates this element (or an arrow child inside an edge-clamped anchor) smoothly toward the offscreen target's continuous bearing angle (`0°` = up, clockwise). Pass `true` for an upward-pointing icon, or a degree offset (e.g. `-90` for a right-pointing icon). */
  edgeRotate?: boolean | number | undefined;
  /** World distance (in world units) at which the anchored element draws at 1× scale; 0 disables distance scaling. */
  scaleAt?: number | undefined;
  /** Lower clamp for distance scaling when `scaleAt > 0` (default 0.5). */
  scaleMin?: number | undefined;
  /** Upper clamp for distance scaling when `scaleAt > 0` (default 1.5). */
  scaleMax?: number | undefined;
  /** Hide the anchored element beyond this distance along the view axis in world units (0: unlimited). */
  maxDistance?: number | undefined;
  /** Distance thresholds `[near, far]` in world units: sets `data-lod-near`, `data-lod-mid`, or `data-lod-far` on the anchored element. */
  lod?: readonly [number, number] | string | undefined;
  /**
   * What `anchor` and `spotlight` find it by. Of the live nodes that
   * share a name, the last made answers. An `Icon`'s `name` is its icon:
   * name a `View` around it.
   */
  name?: string | undefined;
  /**
   * A tutorial's spotlight: the `name` of the node it lights. Its own
   * `bg-*` covers the whole surface outside that node's box, and it takes
   * every press there (whether it listens or not: nothing under it gets
   * one), so the lit node keeps its own presses. Its children paint as
   * laid out. While no node of that name shows, it is an ordinary box.
   * It carries `data-lit` while its node shows (`data-lit:bg-scrim`, and
   * `group-data-lit/<g>:hidden` for a fallback without a target).
   */
  spotlight?: string | undefined;
  /** `data-*` states class variants read (`data-ready:`). */
  [data: `data-${string}`]: string | number | boolean | undefined;
}
