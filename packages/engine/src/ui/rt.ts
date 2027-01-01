// Ported from NSH (longbridge/nsh 6fa6368f, Apache-2.0, third_party/nsh-jsx/LICENSE-APACHE):
// nsh-platform-web/web/browser/dom.js's renderer calls.
// The renderer compiled TSX calls: nsh-jsx turns a host element into `element` + `prop` +
// `insert` calls on this module, the way NSH's renderer (nsh:rt) takes them.
// Each call appends IDL ops per world; `flush` sends the OGWire
// batch through og_engine_ui_patch and dispatches the events of its reply to
// the handlers by node id. Nodes are plain handles: their state lives in Rust.

import type { World, UiMaterialBinding, UiRect, UiScrollExtents, Viewport } from "@origingame/engine";
import type { UiOp, UiHostTag, UiEventKind } from "../../types/internal.d.ts";
import { decodeUiPatchReply, encodeUiPatch } from "../generated/ui-wire.ts";
import { abi } from "../runtime/host.ts";
import { hasPendingUiEvents, isFrameHeaderActive, pushUiPatchToCommandBuffer } from "../runtime/ui-sync.ts";
import { decodeWire } from "../runtime/wire.ts";
import {
  type Accessor,
  type Deferred,
  createMemo,
  createRenderEffect,
  createRoot,
  createContext,
  createSignal,
  deferring,
  getOwner,
  onCleanup,
  resume,
  runWithOwner,
  untrack,
  useContext,
  batch,
} from "./signals.ts";
import { type Skin, skinPart } from "./skin.ts";
import type { UiFrame } from "./types.ts";

const TAGS: readonly UiHostTag[] = ["view", "text", "image", "scroll", "input", "icon", "line", "effect", "path"];
/** @internal IDL event names and their handler props. */
export const EVENTS = ["onPress", "onTap", "onPointerDown", "onPointerMove", "onPointerEnter", "onPointerLeave", "onPointerUp", "onWheel", "onFocus", "onBlur", "onKey", "onChange", "onAction", "onLongPress", "onHold", "onDragStart", "onDragMove", "onDragEnd", "onDrop", "onPinch", "onRotate", "onSwipe", "onContextMenu", "onScroll", "onAgent", "onLayout", "onArrive", "onCue"] as const;
/** @internal Handler prop name -> wire UiEventKind map. */
export const EVENT_KIND = new Map<string, UiEventKind>(EVENTS.map(name => [name, (name[2]!.toLowerCase() + name.slice(3)) as UiEventKind]));

/**
 * @internal Exhaustive set of non-event host element props accepted by `og-ui` (`ops.rs`, `a11y.rs`, `rt.ts`).
 * Single source of truth used by `spread()` and `definePrimitive` (`behaviors/primitive.ts`).
 */
export const HOST_PROPS: ReadonlySet<string> = new Set([
  // Core / renderer-handled
  "ref", "class", "classList", "part", "style", "src", "frame", "material", "points", "viewBox",
  // Direct transforms, layers & scroll
  "scaleX", "scaleY", "translateX", "translateY", "rotateRad", "directOpacity",
  "layer", "contentClass", "scrollbar", "scrollTop", "scrollLeft",
  // Focus, input actions, drag/drop & touch zones
  "disabled", "tabIndex", "modal", "actions", "agentActions", "agentId", "keys",
  "autofocus", "hold", "holdAction",
  "touchStick", "touchPad", "touchButton", "touchLook", "touchCancel",
  "floatingStick", "touchAim", "touchValue", "deadZone", "knob",
  "focusGroup", "focusMemory", "focusRoving", "focusCursor",
  "focusNextUp", "focusNextDown", "focusNextLeft", "focusNextRight",
  "draggable", "dropTarget", "dropAccept", "pinned", "thumb",
  // Text input (`<Input>`)
  "value", "placeholder", "type", "inputMode", "autoComplete", "secret",
  "multiline", "rows", "maxLength", "readOnly",
  // Vector, path, effect, text & icon
  "closed", "fit", "d", "fillRule", "effect", "params", "solo", "mute", "seed", "delay", "restart", "unit",
  "ruby", "revealChars", "charFx", "glyph", "glyphFallback", "name", "spotlight",
  // Audio, haptics & motion juice cues
  "sound", "exitSound", "haptic", "feedback", "cue", "cueKey", "trauma",
  // Radial wipe
  "wipe", "wipeStart", "wipeCcw", "wipeRound",
  // World/UI anchoring, flight & 3D diegetic panels
  "anchor", "anchorPin", "anchorPlacement", "anchorOffset", "anchorFlip",
  "anchorMatchWidth", "anchorConstrainSize", "anchorSafeArea",
  "flyTo", "flyTime", "flyDelay", "flyArc",
  "lift", "occlusion", "worldSize", "worldNormal", "declutter", "priority",
  "shrinkTo", "shrinkPlaced", "clamp", "clampMargin", "edgeRotate", "scaleAt", "scaleMin", "scaleMax", "maxDistance", "lod",
  // Accessibility (`a11y.rs`)
  "role", "label", "description", "valueText", "checked", "pressed", "selected",
  "expanded", "busy", "invalid", "required", "hidden", "current", "level", "live",
  "valueMin", "valueMax", "valueNow",
]);

/** @internal Returns true when `key` is a valid host element prop, event handler, or `data-*` attribute. */
export function isHostProp(key: string): boolean {
  return HOST_PROPS.has(key) || EVENT_KIND.has(key) || key.startsWith("data-");
}
const APPEND = 0xffff_ffff;

function bytesEqual(a: Uint8Array | null, b: Uint8Array): boolean {
  if (!a || a.byteLength !== b.byteLength) return false;
  for (let i = 0; i < b.byteLength; i++) if (a[i] !== b[i]) return false;
  return true;
}

/** A node the renderer made: a handle on the Rust tree's node `id`. */
export class UiNode {
  /** The text of a run `insert` made for a string, which it keeps for the next one. */
  text?: string;
  readonly id: number;
  readonly ui: Renderer;
  constructor(id: number, ui: Renderer) { this.id = id; this.ui = ui; }
}

/** What an event handler is given. */
export interface UiEvent {
  /** The world the UI belongs to, for writing intents and commands. */
  readonly world: World;
  readonly type: string;
  /** The pointer on the UI's surface. */
  readonly x: number;
  readonly y: number;
  /** A key's name (`onKey`) or the input action (`onAction`). */
  readonly key: string;
  /** A control's new value (`onChange`). */
  readonly value: string;
  readonly bounds: UiRect | null;
  readonly scroll: UiScrollExtents | null;
}

type Transport = (bytes: Uint8Array) => Uint8Array;

/**
 * The string tables the bundle's components import (`import "./x.en.strings.ts"`,
 * which the build turns into a call of this), by bundle id: each world's
 * renderer sends them once, and the host registers them.
 */
const tables: string[] = [];
const renderers = new Set<Renderer>();
/** Keep host-owned caret, focus and scroll state around a component replacement. */
export function refreshRenderers(fn: () => void): void {
  for (const ui of renderers) ui.refresh(true);
  try { fn(); }
  finally { for (const ui of renderers) ui.refresh(false); }
}
export function strings(id: string): void {
  if (!tables.includes(id)) tables.push(id);
}

/** One world's UI: its op buffer, its ids and its handlers. */
export class Renderer {
  private ops: UiOp[] = [];
  private nextId = 1;
  private readonly free: number[] = [];
  private readonly handlers = new Map<number, Map<string, (e: UiEvent) => void>>();
  private readonly owners = new Map<number, Map<string, unknown>>();
  private readonly baseClass = new Map<number, string>();
  private readonly listClass = new Map<number, string>();
  /** The nodes drawn with a part of the skin, by id. */
  private readonly partNames = new Map<number, { node: UiNode; name: string }>();
  /** The frames with other widths on a short screen (`UiFrame.short`), by node. */
  private readonly shorts = new Map<number, { node: UiNode; frame: UiFrame }>();
  /** The nodes whose frame is their part's. */
  private readonly framed = new Set<number>();
  /** How many computations draw each part the game's skin leaves out ([`drew`]). */
  private readonly plain = new Map<string, number>();
  /** The pictures said to be missing. */
  private readonly lost = new Set<string>();
  /** Each node's children as the renderer put them, to free their ids with it. */
  private readonly kids = new Map<number, Set<number>>();
  private readonly parents = new Map<number, number>();
  /** Each node's host tag (`#text` for a text run), so a text run outside a <Text> is refused. */
  private readonly tags = new Map<number, string>();
  /** Nodes taken out of their parent this batch: released at the flush unless put back. */
  private readonly orphans = new Set<number>();
  private flushing = false;
  /** How many of the recorded string tables this world was sent. */
  private tablesSent = 0;
  private viewportBytes: Uint8Array | null = null;
  /** Last FrameHeader revision counters synced by `readUiState()` (-1 until first sync). */
  lastLocaleRev = -1;
  lastViewportRev = -1;
  private readonly useFrameHeaderGate: boolean;
  errors: string[] = [];
  /**
   * The world's tick and its length in seconds, set at each tick boundary
   * before the flush: the UI's clock (a typewriter's pace), never the wall
   * clock, so a replay reveals the same characters on the same tick.
   */
  readonly clock = createSignal({ tick: 0, dt: 0 }, { equals: (a, b) => a.tick === b.tick && a.dt === b.dt });
  /** Moves when the world may have, at a tick boundary: what the reads of it (`useRead`) follow. */
  readonly worldMoved = createSignal(0);
  private readonly deferred: Deferred = new Set();
  /** Whether the last boundary left what draws the world for a later one. */
  private behind = false;
  /**
   * The world's active locale and its loaded locales, set at each tick
   * boundary before the flush: what `t()` and the formatters read, so a
   * `setLocale` redraws every string the UI shows in the new language.
   */
  readonly locale = createSignal("");
  /** The world's skin (`setSkin`); null is the engine's plain look. */
  readonly skin = createSignal<Skin | null>(null);
  /** The actions a control of the game's own drives on touch, by how many do: `Hud` leaves them to it. */
  readonly touched = createSignal<ReadonlyMap<string, number>>(new Map());
  /** A control drives `action` on touch until the answer is called. */
  touches(action: string): () => void {
    const count = (by: number) => this.touched.update((was) => {
      const now = new Map(was), n = (now.get(action) ?? 0) + by;
      if (n > 0) now.set(action, n);
      else now.delete(action);
      return now;
    });
    count(1);
    return () => count(-1);
  }
  /** Current UI viewport, updated only when wire bytes change. */
  readonly viewport = createSignal<Viewport | null>(null, { equals: false });

  private readonly transport: Transport;
  readonly world: World;
  constructor(transport: Transport, world: World, options?: { useFrameHeaderGate?: boolean }) {
    this.transport = transport;
    this.world = world;
    this.useFrameHeaderGate = options?.useFrameHeaderGate ?? false;
    renderers.add(this);
  }

  /**
   * A tick boundary: the clock and the reads of the world move on. When it is
   * `undrawn`, another boundary comes before the UI is next shown, and what
   * only draws a read waits for that one: a frame that catches up on several
   * ticks draws the world once. Effects, and what follows the clock, have
   * every tick.
   */
  boundary(at: { tick: number; dt: number }, undrawn: boolean): void {
    const moved = this.behind || untrack(this.clock).tick !== at.tick;
    const advance = () => {
      if (!undrawn) resume(this.deferred);
      this.clock.set(at);
      if (moved) this.worldMoved.update((n) => n + 1);
    };
    if (undrawn) deferring(this.deferred, advance);
    else batch(advance);
    this.behind = undrawn && moved;
  }

  refresh(begin: boolean): void {
    this.flush();
    this.ops.push({ op: "refresh", begin });
    this.flush();
  }

  syncViewport(bytes: Uint8Array, decode: (b: Uint8Array) => Viewport): void {
    if (bytesEqual(this.viewportBytes, bytes)) return;
    this.viewportBytes = bytes;
    const was = this.isShort();
    this.viewport.set(decode(bytes));
    if (this.isShort() !== was) for (const { node, frame } of this.shorts.values()) this.setFrame(node, frame);
  }

  /** Whether the screen is under 500 tall, as `short:` has it. */
  private isShort(): boolean { return (untrack(() => this.viewport())?.height ?? 500) < 500; }
  setFrame(node: UiNode, frame: UiFrame | null): void {
    if (frame?.short === undefined) this.shorts.delete(node.id);
    else this.shorts.set(node.id, { node, frame });
    const { short, ...own } = frame ?? {};
    const drawn = { ...own, ...(short !== undefined && this.isShort() && { width: short }), ...(typeof frame?.src === "string" && { src: this.texture(frame.src) }) };
    this.setProp(node, "frame", frame ? JSON.stringify(drawn) : "");
  }

  /** Whether ops were written since the last flush. */
  get pending(): boolean { return this.ops.length > 0 || this.orphans.size > 0; }

  /** Sends the string tables recorded since the last flush, so a component's `t()` reads them as it is built. */
  sendTables(): void {
    if (this.tablesSent < tables.length) this.flush();
  }

  private alloc(): UiNode {
    const node = new UiNode(this.free.pop() ?? this.nextId++, this);
    onCleanup(() => { if (!this.parents.has(node.id) && this.tags.has(node.id)) this.orphans.add(node.id); });
    return node;
  }

  element(tag: string): UiNode {
    if (!TAGS.includes(tag as UiHostTag)) throw new Error(`og.ui: no host element <${tag}>`);
    const node = this.alloc();
    this.tags.set(node.id, tag);
    // Native `<Scroll>` allocates its internal document + dual-axis scrollbars in Rust.
    this.ops.push({ op: "create", id: node.id, tag: tag as UiHostTag });
    return node;
  }
  text(value: string): UiNode {
    const node = this.alloc();
    this.tags.set(node.id, "#text");
    this.ops.push({ op: "createText", id: node.id, text: value });
    return node;
  }
  placeholder(): UiNode {
    const node = this.alloc();
    this.ops.push({ op: "placeholder", id: node.id });
    return node;
  }
  setText(node: UiNode, value: string): void { this.ops.push({ op: "setText", id: node.id, text: value }); }
  private emitClass(node: UiNode): void {
    const base = this.baseClass.get(node.id) ?? "";
    const extra = this.listClass.get(node.id) ?? "";
    const named = this.partNames.get(node.id);
    const part = named ? untrack(() => skinPart(this.skin(), named.name))?.class : undefined;
    const combined = [part, base, extra].filter(Boolean).join(" ");
    this.ops.push({ op: "setClass", id: node.id, text: combined });
  }
  setClass(node: UiNode, value: string): void {
    if (value) this.baseClass.set(node.id, value);
    else this.baseClass.delete(node.id);
    this.emitClass(node);
  }
  /** Draws `node` with the skin's part `name`: its classes under the node's own, and its frame. */
  setPart(node: UiNode, name: string): void {
    const had = this.partNames.has(node.id);
    if (name) this.partNames.set(node.id, { node, name });
    else this.partNames.delete(node.id);
    if (name || had) this.emitPart(node, name);
  }
  private emitPart(node: UiNode, name: string): void {
    const part = name ? untrack(() => skinPart(this.skin(), name)) : undefined;
    if (name && !part) this.errors.push(`og.ui: the skin has no part "${name}"`);
    this.emitClass(node);
    // A picture's own `src` shares the frame's texture: only a frame the skin gave is taken back.
    if (part?.frame || this.framed.has(node.id)) prop(node, "frame", part?.frame ?? null);
    if (part?.frame) this.framed.add(node.id);
    else this.framed.delete(node.id);
    prop(node, "feedback", part?.feedback && name);
  }
  /** Changes the skin; what is already drawn takes it at the next flush. */
  setSkin(skin: Skin): void {
    this.skin.set(skin);
    for (const { node, name } of this.partNames.values()) this.emitPart(node, name);
  }
  /** Notes that the running computation draws part `name`, until it runs again. */
  drew(name: string): void {
    if (!getOwner() || untrack(() => this.skin())?.parts[name]) return;
    this.plain.set(name, (this.plain.get(name) ?? 0) + 1);
    onCleanup(() => {
      const left = this.plain.get(name)! - 1;
      if (left > 0) this.plain.set(name, left);
      else this.plain.delete(name);
    });
  }
  /** The parts now drawn with the engine's plain look, the game's skin having none of their name. */
  plainParts(): string[] {
    const skin = untrack(() => this.skin());
    const names = new Set(this.plain.keys());
    for (const { name } of this.partNames.values()) if (!skin?.parts[name] && skinPart(skin, name)) names.add(name);
    return [...names].sort();
  }
  /** The handle of the texture `id`; 0, and an error said once, when there is none. */
  texture(id: string): number {
    if (!id) return 0;
    const res = decodeWire<{ ok: true; value: number } | { ok: false; reason: string }>(abi().og_load_texture((this.world as unknown as { readonly id: number }).id, id));
    if (res.ok) return res.value;
    if (!this.lost.has(id)) {
      this.lost.add(id);
      this.errors.push(`og.ui: the picture "${id}" is not drawn: ${res.reason}`);
    }
    return 0;
  }
  setClassList(node: UiNode, value: string): void {
    if (value) this.listClass.set(node.id, value);
    else this.listClass.delete(node.id);
    this.emitClass(node);
  }
  setStyle(node: UiNode, value: string): void { this.ops.push({ op: "setStyle", id: node.id, text: value }); }
  setMaterial(node: UiNode, material: UiMaterialBinding | undefined): void {
    this.ops.push({ op: "setMaterial", id: node.id, material: material ?? null });
  }
  setPoints(node: UiNode, points: readonly number[]): void {
    if (points.length % 2 || points.some(n => !Number.isFinite(n))) throw new Error("og.ui: points need finite x/y pairs");
    this.ops.push({ op: "setPoints", id: node.id, points: Array.from({ length: points.length / 2 }, (_, i) => ({ x: points[i * 2]!, y: points[i * 2 + 1]! })) });
  }
  setViewBox(node: UiNode, box: readonly number[] | undefined): void {
    const [x, y, width, height] = !box ? [] : box.length === 2 ? [0, 0, ...box] : box;
    if (box && ((box.length !== 2 && box.length !== 4) || box.some(n => !Number.isFinite(n)) || width! <= 0 || height! <= 0)) throw new Error("og.ui: viewBox needs finite coordinates and positive extents");
    this.ops.push({ op: "setViewBox", id: node.id, bounds: box ? { x: x!, y: y!, width: width!, height: height! } : null });
  }
  control(id: number, value: { x: number; y: number } | null): void {
    this.ops.push({ op: "control", id, value });
  }
  setProp(node: UiNode, name: string, value: string): void {
    this.ops.push({ op: "setProp", id: node.id, name, value });
  }
  listen(node: UiNode, name: string, handler: ((e: UiEvent) => void) | undefined): void {
    const event = EVENT_KIND.get(name)!;
    let map = this.handlers.get(node.id);
    if (!map) this.handlers.set(node.id, (map = new Map()));
    let omap = this.owners.get(node.id);
    if (!omap) this.owners.set(node.id, (omap = new Map()));
    const had = map.has(name);
    if (handler) { map.set(name, handler); omap.set(name, getOwner()); }
    else { map.delete(name); omap.delete(name); }
    if (had !== Boolean(handler)) this.ops.push({ op: "listen", id: node.id, event, on: Boolean(handler) });
  }
  insert(parent: number, child: UiNode, before: UiNode | null): void {
    // Text draws only in a <Text>: a bare string child of a View, an Image… is an error, never wrapped.
    const into = this.tags.get(parent);
    if (into !== undefined && into !== "text" && this.tags.get(child.id) === "#text") {
      throw new Error(`og.ui: the text "${child.text ?? ""}" is a bare child of <${into}>: put it in a <Text>`);
    }
    this.ops.push({ op: "insert", parent, child: child.id, before: before ? before.id : APPEND });
    const old = this.parents.get(child.id);
    if (old !== undefined) this.kids.get(old)?.delete(child.id);
    this.parents.set(child.id, parent);
    let set = this.kids.get(parent);
    if (!set) this.kids.set(parent, (set = new Set()));
    set.add(child.id);
    this.orphans.delete(child.id);
  }
  remove(parent: number, child: UiNode): void {
    this.ops.push({ op: "remove", parent, child: child.id });
    this.kids.get(parent)?.delete(child.id);
    this.parents.delete(child.id);
    this.orphans.add(child.id);
  }
  /** Tears down all JS-side tables when the owning engine is destroyed. */
  disposeAll(): void {
    renderers.delete(this);
    resume(this.deferred);
    this.handlers.clear();
    this.owners.clear();
    this.baseClass.clear();
    this.listClass.clear();
    this.partNames.clear();
    this.framed.clear();
    this.shorts.clear();
    this.kids.clear();
    this.parents.clear();
    this.tags.clear();
    this.orphans.clear();
    this.free.length = 0;
    this.errors.length = 0;
    this.ops.length = 0;
    this.viewportBytes = null;
    this.lastLocaleRev = -1;
    this.lastViewportRev = -1;
  }
  private forget(id: number): void {
    for (const kid of this.kids.get(id) ?? []) this.forget(kid);
    this.kids.delete(id);
    this.parents.delete(id);
    this.tags.delete(id);
    this.handlers.delete(id);
    this.owners.delete(id);
    this.baseClass.delete(id);
    this.listClass.delete(id);
    this.partNames.delete(id);
    this.framed.delete(id);
    this.shorts.delete(id);
    this.free.push(id);
  }

  /**
   * Sends the ops written since the last flush (zero FFI on idle ticks when
   * `FrameHeader.ui_events_pending === 0`) and runs handlers of any reply events.
   */
  flush(): void {
    if (this.flushing) return;
    // Zero-FFI idle tick gate: skip `og_engine_ui_patch` entirely when no ops,
    // no orphans, no new string tables, and no pending Rust UI events.
    if (
      this.useFrameHeaderGate &&
      !this.pending &&
      this.tablesSent >= tables.length &&
      isFrameHeaderActive() &&
      !hasPendingUiEvents()
    ) {
      return;
    }
    this.flushing = true;
    try {
      for (; this.tablesSent < tables.length; this.tablesSent++) this.ops.push({ op: "strings", id: tables[this.tablesSent]! });
      for (let round = 0; round < 16; round++) {
        for (const id of this.orphans) { this.ops.push({ op: "release", id }); this.forget(id); }
        this.orphans.clear();
        // Zero-FFI TickCommandBuffer fast path (`CMD_UI_PATCH_SLICE 0x000B`) when
        // no Rust events need synchronous draining and commands are open.
        if (
          this.useFrameHeaderGate &&
          this.ops.length > 0 &&
          isFrameHeaderActive() &&
          !hasPendingUiEvents() &&
          pushUiPatchToCommandBuffer(this.ops)
        ) {
          this.ops.length = 0;
          return;
        }
        const reply = this.transport(encodeUiPatch({ ops: this.ops, checkpoint: null, stores: false }));
        this.ops.length = 0;
        const dispatched = this.events(reply);
        if (!dispatched || this.ops.length === 0) return;
      }
      if (this.ops.length > 0) {
        this.errors.push("og.ui: UI event dispatch exceeded 16 flush rounds with pending ops");
      }
    } finally {
      this.flushing = false;
    }
  }

  /** Runs the reply's handlers; whether there were any. */
  private events(reply: Uint8Array): boolean {
    const decoded = decodeUiPatchReply(reply);
    if (decoded.refusal) {
      this.errors.push(decoded.refusal);
      return false;
    }
    const due: [(e: UiEvent) => void, unknown, UiEvent][] = [];
    for (const { id, event, x, y, key, value, bounds, scroll } of decoded.events) {
      const name = `on${event[0]!.toUpperCase()}${event.slice(1)}`;
      const handler = name && this.handlers.get(id)?.get(name);
      if (handler) due.push([handler, this.owners.get(id)?.get(name), { world: this.world, type: name.slice(2).toLowerCase(), x, y, key, value, bounds, scroll }]);
    }
    const failed = (error: unknown) => this.errors.push(String(error instanceof Error ? (error.stack ?? error.message) : error));
    for (let at = 0; at < due.length;) {
      // One measure pass's layout events are one fact: their handlers share a batch, so what reads
      // them runs once on all of them. Any other event's handler is a batch of its own.
      let end = at + 1;
      if (due[at]![2].type === "layout") while (end < due.length && due[end]![2].type === "layout") end++;
      const run = due.slice(at, end);
      at = end;
      try {
        batch(() => {
          for (const [handler, owner, event] of run) {
            try { runWithOwner(owner, () => untrack(() => handler(event))); } catch (error) { failed(error); }
          }
        });
      } catch (error) { failed(error); }
    }
    return due.length > 0;
  }
}

// ── the calls compiled code makes ──────────────────────────────────────────

/** The mount's renderer, for everything made under it (rows made later too). */
export const RendererContext = createContext<Renderer | null>(null);

function renderer(): Renderer {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: UI elements are made inside a mount (mount from @origingame/engine/ui)");
  return ui;
}

export function element(tag: string): UiNode { return renderer().element(tag); }
export function text(value: unknown): UiNode { return renderer().text(String(value)); }

function styleText(value: unknown): string {
  if (value == null || value === false) return "";
  if (typeof value === "string") return value;
  return Object.entries(value as Record<string, unknown>)
    .filter(([, v]) => v != null && v !== false)
    .map(([k, v]) => `${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}: ${String(v)}`)
    .join("; ");
}

function scalar(value: unknown): string {
  if (value == null || value === false) return value === false ? "false" : "";
  return String(value);
}

/** Sets prop `name` of `node` once (a static value, or a handler). */
export function prop(node: UiNode, name: string, value: unknown): void {
  const ui = node.ui;
  if (name === "children") return;
  if (name === "ref") { ref(value, node); return; }
  if (name === "class") { ui.setClass(node, typeof value === "string" ? value : ""); return; }
  if (name === "part") { ui.setPart(node, typeof value === "string" ? value : ""); return; }
  if (name === "classList") {
    const list = Object.entries((value ?? {}) as Record<string, unknown>).filter(([, on]) => on).map(([c]) => c);
    ui.setClassList(node, list.join(" "));
    return;
  }
  if (name === "style") { ui.setStyle(node, styleText(value)); return; }
  if (name === "src" && typeof value === "string") {
    const handle = ui.texture(value);
    ui.setProp(node, "src", handle ? String(handle) : "");
    return;
  }
  if (name === "frame") {
    ui.setFrame(node, value && typeof value === "object" ? value as UiFrame : null);
    return;
  }
  if (name === "material") { ui.setMaterial(node, value as UiMaterialBinding | undefined); return; }
  if (name === "points") { ui.setPoints(node, (value ?? []) as readonly number[]); return; }
  if (name === "viewBox") { ui.setViewBox(node, value as readonly number[] | undefined); return; }
  if (name === "params" && value != null) {
    const numbers = Array.isArray(value) ? value : Object.values(value);
    if (typeof value !== "object" || numbers.length > 4 || numbers.some(n => typeof n !== "number" || !Number.isFinite(Math.fround(n)))) {
      throw new Error("og.ui: Effect params needs at most four finite numbers by position or name");
    }
    ui.setProp(node, name, Array.isArray(value) ? value.join(",") : JSON.stringify(value));
    return;
  }
  if ((name === "solo" || name === "mute") && value != null) {
    if (!Array.isArray(value) || Array.from(value).some(n => typeof n !== "string")) {
      throw new Error(`og.ui: Effect ${name} needs an array of when switch names`);
    }
    ui.setProp(node, name, JSON.stringify(value));
    return;
  }
  if (name === "onAction") {
    // Input actions where focus is: their names as one prop, one listener.
    const actions = (value ?? {}) as Record<string, ((e: UiEvent) => void) | undefined>;
    const names = Object.keys(actions).filter((k) => typeof actions[k] === "function");
    ui.setProp(node, "actions", names.join(" "));
    ui.listen(node, "onAction", names.length ? (e) => actions[e.key]?.(e) : undefined);
    return;
  }
  if (EVENT_KIND.has(name)) { ui.listen(node, name, typeof value === "function" ? (value as (e: UiEvent) => void) : undefined); return; }
  ui.setProp(node, name, scalar(value));
}

const UNSET = Symbol("unset");

const ARRAY_HOST_PROPS = new Set(["points", "viewBox", "params", "solo", "mute", "lift", "worldSize", "worldNormal", "lod"]);

// Compare with the controls we sent, even if a reactive getter reuses its object.
function propSnapshot(name: string, value: unknown): unknown {
  if (name !== "params" && name !== "solo" && name !== "mute") return value;
  if (Array.isArray(value)) return value.slice();
  return value && typeof value === "object" ? { ...value } : value;
}

function propEqual(name: string, a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if ((name === "frame" || name === "material") && a !== null && b !== null && typeof a === "object" && typeof b === "object") {
    return JSON.stringify(a) === JSON.stringify(b);
  }
  if (ARRAY_HOST_PROPS.has(name) && Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i])) return false;
    return true;
  }
  if (
    (name === "classList" || name === "style" || name === "onAction" || name === "params") &&
    a !== null &&
    b !== null &&
    typeof a === "object" &&
    typeof b === "object" &&
    !Array.isArray(a) &&
    !Array.isArray(b)
  ) {
    const ao = a as Record<string, unknown>;
    const bo = b as Record<string, unknown>;
    const ak = Object.keys(ao);
    const bk = Object.keys(bo);
    if (ak.length !== bk.length) return false;
    for (let i = 0; i < ak.length; i++) {
      const k = ak[i]!;
      if (!Object.hasOwn(bo, k) || !Object.is(ao[k], bo[k])) return false;
    }
    return true;
  }
  return false;
}

/** Follows prop `name`: set again only when `read`'s value actually changes. */
export function bindProp(node: UiNode, name: string, read: () => unknown): void {
  let prev: unknown = UNSET;
  createRenderEffect(() => {
    const next = propSnapshot(name, read());
    if (prev !== UNSET && propEqual(name, prev, next)) return;
    prop(node, name, next);
    prev = next;
  });
}

/**
 * Sets every prop of `props`, followed; a prop that goes is unset. Its
 * `children` go in `node` unless the element has children of its own
 * (`skipChildren`, which the compile passes), and the props in `skip` are
 * left to the element's attributes written after the spread (the compile
 * passes their names), so `<View {...props} class={merged}>` keeps
 * `merged` whatever of `props` changes. A nullish spread is empty, as in JS.
 */
export function spread(node: UiNode, props: Record<string, unknown> | null | undefined, skipChildren = false, skip: readonly string[] = []): void {
  props ??= {};
  if (!skipChildren) insert(node, () => props.children);
  // The values set last run: an unchanged one is not set again (nsh-js's
  // spread_run), so a ref is called once and one changed prop sends one op.
  let prev = new Map<string, unknown>();
  createRenderEffect(() => {
    const next = new Map<string, unknown>();
    for (const key of Object.keys(props)) if (key !== "children" && !skip.includes(key) && isHostProp(key)) next.set(key, propSnapshot(key, props[key]));
    for (const key of prev.keys()) if (!next.has(key)) prop(node, key, undefined);
    for (const [key, value] of next) if (!prev.has(key) || !propEqual(key, prev.get(key), value)) prop(node, key, value);
    prev = next;
  });
}

/** What a child expression may give: nodes, text, nothing, lists and functions of them. */
export type UiChild = UiNode | string | number | boolean | null | undefined | UiChild[] | (() => UiChild);

/** The nodes `value` is now, text nodes reused from `previous` where they were text. */
function nodes(ui: Renderer, value: unknown, previous: UiNode[], out: UiNode[], texts: { i: number }): void {
  if (value == null || typeof value === "boolean") return;
  if (value instanceof UiNode) { out.push(value); return; }
  if (Array.isArray(value)) { for (const item of value) nodes(ui, item, previous, out, texts); return; }
  if (typeof value === "function") { nodes(ui, (value as () => unknown)(), previous, out, texts); return; }
  const s = String(value);
  // A text run that was text before keeps its node.
  while (texts.i < previous.length && previous[texts.i]!.text === undefined) texts.i++;
  const reuse = previous[texts.i];
  if (reuse) {
    texts.i++;
    if (reuse.text !== s) { ui.setText(reuse, s); reuse.text = s; }
    out.push(reuse);
    return;
  }
  const made = ui.text(s);
  made.text = s;
  out.push(made);
}

function dynamic(value: unknown, depth = 0): boolean {
  return typeof value === "function" || (depth < 64 && Array.isArray(value) && value.some((v) => dynamic(v, depth + 1)));
}

/** Puts `value`'s nodes in `parent` before `before` (last without), followed. */
export function insert(parent: UiNode, value: unknown, before: UiNode | null = null): void {
  const ui = parent.ui;
  let previous: UiNode[] = [];
  const show = (v: unknown) => {
    const next: UiNode[] = [];
    nodes(ui, v, previous, next, { i: 0 });
    const kept = new Set(next);
    for (const old of previous) if (!kept.has(old)) ui.remove(parent.id, old);
    const same = next.length === previous.length && next.every((n, i) => n === previous[i]);
    if (!same) {
      // Keep the longest increasing subsequence of old positions. Everything
      // else is new or moved; walk backwards so every anchor is already placed.
      const positions = new Map(previous.map((node, i) => [node, i]));
      const tails: number[] = [], links = new Array<number>(next.length).fill(-1);
      for (let i = 0; i < next.length; i++) {
        const at = positions.get(next[i]!);
        if (at === undefined) continue;
        let lo = 0, hi = tails.length;
        while (lo < hi) { const mid = (lo + hi) >>> 1; if (positions.get(next[tails[mid]!]!)! < at) lo = mid + 1; else hi = mid; }
        links[i] = lo ? tails[lo - 1]! : -1;
        tails[lo] = i;
      }
      const stable = new Set<number>();
      for (let i = tails.at(-1) ?? -1; i >= 0; i = links[i]!) stable.add(i);
      let anchor = before;
      for (let i = next.length - 1; i >= 0; i--) {
        const node = next[i]!;
        if (!stable.has(i)) ui.insert(parent.id, node, anchor);
        anchor = node;
      }
    }
    previous = next;
  };
  // A list with functions in it (consecutive dynamic children, as the
  // compile groups them) is followed with a memo per function.
  if (!dynamic(value)) { show(value); return; }
  if (typeof value !== "function") {
    const items = memoize(value);
    createRenderEffect(() => show(items));
    return;
  }
  createRenderEffect(() => {
    const v = (value as () => unknown)();
    // A function or list of them returned is followed by an effect of its
    // own, so what it reads does not make the outer components again.
    if (typeof v === "function") createRenderEffect(() => show((v as () => unknown)()));
    else if (dynamic(v)) { const items = memoize(v); createRenderEffect(() => show(items)); }
    else show(v);
  });
}

/**
 * A list of children with a memo for each function in it (nsh-js's
 * memoize_run): a change one of them reads runs only that one, and the
 * nodes the others made stay (keeping their focus, scroll and entrance)
 * rather than being made again.
 */
function memoize(value: unknown): unknown {
  if (!Array.isArray(value)) return value;
  return value.map((v) => (typeof v === "function" ? itemMemo(v as () => unknown) : Array.isArray(v) ? memoize(v) : v));
}

function itemMemo(fn: () => unknown): Accessor<unknown> {
  return createMemo(() => {
    const r = fn();
    return typeof r === "function" ? itemMemo(r as () => unknown) : dynamic(r) ? memoize(r) : r;
  });
}

/** A child node or text, set once (`append`) or followed (`insert`). */
export function append(parent: UiNode, child: unknown): void {
  if (child instanceof UiNode) parent.ui.insert(parent.id, child, null);
  else insert(parent, child);
}

/** Calls a component once, untracked: its body is not followed. */
export function component<P>(Component: (props: P) => unknown, props: P): unknown {
  return untrack(() => Component(props));
}

/** `<Show when fallback keyed>`: the branch for `when`, made again when its truthiness (keyed: its value) changes. */
export function cond(when: () => unknown, then: () => unknown, otherwise?: () => unknown, keyed?: boolean): Accessor<unknown> {
  const condition = createMemo(() => (keyed ? when() : Boolean(when())));
  return createMemo(() => {
    const render = condition() ? then : otherwise;
    return typeof render === "function" ? untrack(render) : undefined;
  });
}

interface Row { item: (() => unknown) & { set(v: unknown): void }; index: (() => number) & { set(v: number): void }; output: unknown; dispose: () => void }

/** The key of a `<For>` row without a `key`: an object's `id` when it has one (a keyed collection, which a view model makes afresh on every change), else the item itself. */
function itemKey(item: unknown): unknown {
  if (item !== null && typeof item === "object") {
    const id = (item as { id?: unknown }).id;
    if (id !== undefined && id !== null) return id;
  }
  return item;
}

/** `<For each key>`: one row per item, kept while its key is (by default an object's `id`, else the item itself). */
export function each<T>(source: () => readonly T[] | null | undefined, render: (item: () => T, index: () => number) => unknown, key?: (item: T) => unknown): Accessor<unknown[]> {
  let rows = new Map<unknown, Row[]>();
  onCleanup(() => { for (const list of rows.values()) for (const row of list) row.dispose(); });
  const owner = getOwner();
  return createMemo(() => {
    const items = source() ?? [];
    return untrack(() => {
      const next = new Map<unknown, Row[]>();
      const out: unknown[] = [];
      items.forEach((item, i) => {
        const k = key ? key(item) : itemKey(item);
        let row = rows.get(k)?.shift();
        if (row) {
          row.item.set(item);
          row.index.set(i);
        } else {
          row = runWithOwner(owner, () => createRoot((dispose) => {
            const it = createSignal<unknown>(item), index = createSignal(i);
            return { item: it, index, dispose, output: render(it as () => T, index) } as Row;
          }));
        }
        let list = next.get(k);
        if (!list) next.set(k, (list = []));
        list.push(row);
        out.push(row.output);
      });
      for (const list of rows.values()) for (const row of list) row.dispose();
      rows = next;
      return out;
    });
  });
}

/**
 * Props from several sources, later ones winning, read through (getters kept).
 * A function gives its source: it runs again when what it read changes, and
 * only what reads the props follows it.
 */
export function merge(...from: unknown[]): Record<string, unknown> {
  const sources = from.map((s) => (typeof s === "function" ? createMemo(s as () => unknown) : s));
  const read = (s: unknown) => (typeof s === "function" ? (s as () => unknown)() : s) as Record<string, unknown> | null | undefined;
  return new Proxy(Object.create(null), {
    get(_, name) {
      for (let i = sources.length - 1; i >= 0; i--) {
        const s = read(sources[i]);
        if (s && name in s) return s[name as string];
      }
      return undefined;
    },
    has: (_, name) => sources.some((s) => { const v = read(s); return v != null && name in v; }),
    ownKeys: () => [...new Set(sources.flatMap((s) => Reflect.ownKeys(read(s) ?? {})))],
    getOwnPropertyDescriptor: () => ({ enumerable: true, configurable: true }),
  });
}

/**
 * `props` without `keys`, read through (getters kept): a component spreads
 * the rest onto its host, so its own props never reach the element.
 */
export function omit<T extends object, K extends keyof T>(props: T, keys: readonly K[]): Omit<T, K> {
  const own = new Set<PropertyKey>(keys);
  return new Proxy(props, {
    get: (target, k) => (own.has(k) ? undefined : Reflect.get(target, k)),
    has: (target, k) => !own.has(k) && Reflect.has(target, k),
    ownKeys: (target) => Reflect.ownKeys(target).filter((k) => !own.has(k)),
    getOwnPropertyDescriptor: (target, k) => (own.has(k) ? undefined : Reflect.getOwnPropertyDescriptor(target, k)),
  });
}

/** `ref={x}`: a signal is set, a function called with the node; false when neither (the compile assigns). */
export function ref(target: unknown, node: UiNode, name?: string): boolean {
  if (typeof target === "function") {
    if ("set" in target && typeof (target as { set?: unknown }).set === "function") (target as { set(n: UiNode): void }).set(node);
    else untrack(() => (target as (n: UiNode) => void)(node));
    return true;
  }
  if (typeof name === "string") throw new TypeError(`ref={${name}}: binding cannot be assigned and is neither a signal nor a function`);
  return false;
}

export function metaUrl(path: string): string { return path; }
export function setup(): void {}

/**
 * @internal The development inspector's panel component: src/ui/inspector.tsx
 * sets it in a development bundle (the engine's pump mounts it,
 * src/ui/inspector-host.ts). Here because this module is the one instance the
 * game's bundle and the runtime share.
 */
export const inspector: { panel: ((props: never) => unknown) | null } = { panel: null };
