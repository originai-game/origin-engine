// Ported from NSH (longbridge/nsh 6fa6368f, Apache-2.0, third_party/nsh-jsx/LICENSE-APACHE):
// nsh-platform-web/web/browser/dom.js's renderer calls.
// The renderer compiled TSX calls (docs/ui.md
// §7): nsh-jsx turns a host element into `element` + `prop` +
// `insert` calls on this module, the way NSH's renderer (nsh:rt) takes them.
// Each call appends IDL ops per world; `flush` sends the OGWire
// batch through og_engine_ui_patch and dispatches the events of its reply to
// the handlers by node id. Nodes are plain handles: their state lives in Rust.

import type { World, UiLayout, UiMaterialBinding, UiRect, UiScrollExtents, Viewport } from "@origingame/engine";
import type { UiOp, UiHostTag, UiEventKind } from "../../types/internal.d.ts";
import { decodeUiPatchReply, encodeUiPatch } from "../generated/ui-wire.ts";
import {
  type Accessor,
  createMemo,
  createRenderEffect,
  createRoot,
  createContext,
  createSignal,
  getOwner,
  onCleanup,
  runWithOwner,
  untrack,
  useContext,
  batch,
} from "./signals.ts";

const TAGS: readonly UiHostTag[] = ["view", "text", "image", "scroll", "input", "icon", "line", "effect"];
/** IDL event names and their handler props. */
const EVENTS = ["onPress", "onTap", "onPointerDown", "onPointerMove", "onPointerEnter", "onPointerLeave", "onPointerUp", "onWheel", "onFocus", "onBlur", "onKey", "onChange", "onAction", "onLongPress", "onHold", "onDragStart", "onDragMove", "onDragEnd", "onDrop", "onPinch", "onRotate", "onSwipe", "onContextMenu", "onScroll", "onAgent", "onLayout", "onArrive", "onCue"] as const;
const EVENT_KIND = new Map<string, UiEventKind>(EVENTS.map(name => [name, (name[2]!.toLowerCase() + name.slice(3)) as UiEventKind]));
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
  /** Each node's children as the renderer put them, to free their ids with it. */
  private readonly kids = new Map<number, Set<number>>();
  /** Each `Scroll`'s built-in vertical & horizontal bar tracks `[verticalId, horizontalId]`. */
  private readonly bars = new Map<number, [number, number]>();
  /** Per-scroll axis bar visibility `[showV, showH]`. */
  private readonly barVisibility = new Map<number, [boolean, boolean]>();
  /** Raw `contentClass` supplied for a `<Scroll>`'s inner document. */
  private readonly docContentClass = new Map<number, string>();
  /** A viewport's intrinsic document; only the viewport participates in its parent's flex sizing. */
  private readonly documents = new Map<number, UiNode>();
  private readonly parents = new Map<number, number>();
  /** Each node's host tag (`#text` for a text run), so a text run outside a <Text> is refused. */
  private readonly tags = new Map<number, string>();
  /** Nodes taken out of their parent this batch: released at the flush unless put back. */
  private readonly orphans = new Set<number>();
  private flushing = false;
  /** How many of the recorded string tables this world was sent. */
  private tablesSent = 0;
  private viewportBytes: Uint8Array | null = null;
  private layoutBytes: Uint8Array | null = null;
  errors: string[] = [];
  /**
   * The world's tick and its length in seconds, set at each tick boundary
   * before the flush: the UI's clock (a typewriter's pace), never the wall
   * clock, so a replay reveals the same characters on the same tick.
   */
  readonly clock = createSignal({ tick: 0, dt: 0 }, { equals: (a, b) => a.tick === b.tick && a.dt === b.dt });
  /**
   * The world's active locale and its loaded locales, set at each tick
   * boundary before the flush: what `t()` and the formatters read, so a
   * `setLocale` redraws every string the UI shows in the new language.
   */
  readonly locale = createSignal("");
  /** Current UI viewport, updated only when wire bytes change. */
  readonly viewport = createSignal<Viewport | null>(null, { equals: false });
  /** Current resolved declarative UI layout, updated only when wire bytes change. */
  readonly layout = createSignal<UiLayout | null>(null, { equals: false });

  private readonly transport: Transport;
  readonly world: World;
  constructor(transport: Transport, world: World) { this.transport = transport; this.world = world; renderers.add(this); }

  refresh(begin: boolean): void {
    this.flush();
    this.ops.push({ op: "refresh", begin });
    this.flush();
  }

  syncViewport(bytes: Uint8Array, decode: (b: Uint8Array) => Viewport): void {
    if (bytesEqual(this.viewportBytes, bytes)) return;
    this.viewportBytes = bytes;
    this.viewport.set(decode(bytes));
  }

  syncLayout(bytes: Uint8Array, decode: (b: Uint8Array) => UiLayout): void {
    if (bytesEqual(this.layoutBytes, bytes)) return;
    this.layoutBytes = bytes;
    this.layout.set(decode(bytes));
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
    this.ops.push({ op: "create", id: node.id, tag: tag as UiHostTag });
    if (tag === "scroll") {
      this.scrollbar(node);
      const document = this.element("view");
      this.barVisibility.set(node.id, [true, true]);
      this.insert(node.id, document, null);
      this.documents.set(node.id, document);
      this.emitDocumentClass(node.id);
      this.emitClass(node);
    }
    return node;
  }
  private static readonly VBAR_CLASS = "@Scrollbar.track group-data-overflow-x/scroll:bottom-3.5";
  private static readonly HBAR_CLASS = "@Scrollbar.track.horizontal group-data-overflow-y/scroll:end-3.5";

  private emitDocumentClass(scrollId: number): void {
    const document = this.documents.get(scrollId);
    if (!document) return;
    const [showV, showH] = this.barVisibility.get(scrollId) ?? [true, true];
    const extra = this.docContentClass.get(scrollId) ?? "";
    const gutterV = showV && !/\bpe-/.test(extra) ? " group-data-overflow-y/scroll:pe-3.5" : "";
    const gutterH = showH && !/\bpb-/.test(extra) ? " group-data-overflow-x/scroll:pb-3.5" : "";
    this.setClass(document, `@Layout.document${gutterV}${gutterH}${extra ? ` ${extra}` : ""}`);
  }

  /**
   * A `Scroll`'s own dual-axis bars (vertical + horizontal): each track sits
   * pinned over its edge (`Scrollbar.track` / `Scrollbar.track.horizontal`,
   * `Scrollbar.thumb` / `Scrollbar.thumb.horizontal`), whose thumb the tree
   * sizes and moves along that axis and automatically hides while that axis
   * has no overflow. `scrollbar={false}` hides both; `"x"` or `"y"` shows
   * only one axis.
   */
  private scrollbar(scroll: UiNode): void {
    const vTrack = this.alloc();
    const vThumb = this.alloc();
    const hTrack = this.alloc();
    const hThumb = this.alloc();
    this.bars.set(scroll.id, [vTrack.id, hTrack.id]);
    this.ops.push(
      { op: "create", id: vTrack.id, tag: "view" },
      { op: "setClass", id: vTrack.id, text: Renderer.VBAR_CLASS },
      { op: "setProp", id: vTrack.id, name: "pinned", value: "true" },
      { op: "setProp", id: vTrack.id, name: "role", value: "scrollbar" },
      { op: "setProp", id: vTrack.id, name: "data-axis", value: "y" },
      { op: "create", id: vThumb.id, tag: "view" },
      { op: "setClass", id: vThumb.id, text: "@Scrollbar.thumb" },
      { op: "setProp", id: vThumb.id, name: "thumb", value: "." },
      { op: "insert", parent: vTrack.id, child: vThumb.id, before: APPEND },
      { op: "insert", parent: scroll.id, child: vTrack.id, before: APPEND },
      { op: "create", id: hTrack.id, tag: "view" },
      { op: "setClass", id: hTrack.id, text: Renderer.HBAR_CLASS },
      { op: "setProp", id: hTrack.id, name: "pinned", value: "true" },
      { op: "setProp", id: hTrack.id, name: "role", value: "scrollbar" },
      { op: "setProp", id: hTrack.id, name: "data-axis", value: "x" },
      { op: "create", id: hThumb.id, tag: "view" },
      { op: "setClass", id: hThumb.id, text: "@Scrollbar.thumb.horizontal" },
      { op: "setProp", id: hThumb.id, name: "thumb", value: "." },
      { op: "insert", parent: hTrack.id, child: hThumb.id, before: APPEND },
      { op: "insert", parent: scroll.id, child: hTrack.id, before: APPEND },
    );
    this.parents.set(vThumb.id, vTrack.id);
    this.parents.set(vTrack.id, scroll.id);
    this.parents.set(hThumb.id, hTrack.id);
    this.parents.set(hTrack.id, scroll.id);
    this.kids.set(vTrack.id, new Set([vThumb.id]));
    this.kids.set(hTrack.id, new Set([hThumb.id]));
    this.kids.set(scroll.id, new Set([vTrack.id, hTrack.id]));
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
    const combined = base && extra ? `${base} ${extra}` : base || extra;
    this.ops.push({ op: "setClass", id: node.id, text: this.documents.has(node.id) ? `group/scroll @Layout.viewport ${combined}` : combined });
  }
  setClass(node: UiNode, value: string): void {
    if (value) this.baseClass.set(node.id, value);
    else this.baseClass.delete(node.id);
    this.emitClass(node);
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
    if (name === "contentClass" && this.documents.has(node.id)) {
      this.docContentClass.set(node.id, value);
      this.emitDocumentClass(node.id);
      return;
    }
    const bar = name === "scrollbar" ? this.bars.get(node.id) : undefined;
    if (bar !== undefined) {
      const [vBar, hBar] = bar;
      const showV = value !== "false" && value !== "x";
      const showH = value !== "false" && value !== "y";
      this.barVisibility.set(node.id, [showV, showH]);
      this.ops.push(
        { op: "setClass", id: vBar, text: showV ? Renderer.VBAR_CLASS : `${Renderer.VBAR_CLASS} hidden` },
        { op: "setClass", id: hBar, text: showH ? Renderer.HBAR_CLASS : `${Renderer.HBAR_CLASS} hidden` },
      );
      this.emitDocumentClass(node.id);
      return;
    }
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
    parent = this.documents.get(parent)?.id ?? parent;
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
    parent = this.documents.get(parent)?.id ?? parent;
    this.ops.push({ op: "remove", parent, child: child.id });
    this.kids.get(parent)?.delete(child.id);
    this.parents.delete(child.id);
    this.orphans.add(child.id);
  }
  /** Tears down all JS-side tables when the owning engine is destroyed. */
  disposeAll(): void {
    renderers.delete(this);
    this.handlers.clear();
    this.owners.clear();
    this.baseClass.clear();
    this.listClass.clear();
    this.kids.clear();
    this.bars.clear();
    this.barVisibility.clear();
    this.docContentClass.clear();
    this.documents.clear();
    this.parents.clear();
    this.tags.clear();
    this.orphans.clear();
    this.free.length = 0;
    this.errors.length = 0;
    this.ops.length = 0;
    this.viewportBytes = null;
    this.layoutBytes = null;
  }
  private forget(id: number): void {
    for (const kid of this.kids.get(id) ?? []) this.forget(kid);
    this.kids.delete(id);
    this.bars.delete(id);
    this.barVisibility.delete(id);
    this.docContentClass.delete(id);
    this.documents.delete(id);
    this.parents.delete(id);
    this.tags.delete(id);
    this.handlers.delete(id);
    this.owners.delete(id);
    this.baseClass.delete(id);
    this.listClass.delete(id);
    this.free.push(id);
  }

  /**
   * Sends the ops written since the last flush (an empty batch asks only for
   * the events) and runs the handlers of the events in the reply. Their writes
   * are sent before this returns.
   */
  flush(): void {
    if (this.flushing) return;
    this.flushing = true;
    try {
      for (; this.tablesSent < tables.length; this.tablesSent++) this.ops.push({ op: "strings", id: tables[this.tablesSent]! });
      for (let round = 0; round < 16; round++) {
        for (const id of this.orphans) { this.ops.push({ op: "release", id }); this.forget(id); }
        this.orphans.clear();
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
  if (name === "classList") {
    const list = Object.entries((value ?? {}) as Record<string, unknown>).filter(([, on]) => on).map(([c]) => c);
    ui.setClassList(node, list.join(" "));
    return;
  }
  if (name === "style") { ui.setStyle(node, styleText(value)); return; }
  if (name === "material") { ui.setMaterial(node, value as UiMaterialBinding | undefined); return; }
  if (name === "points") { ui.setPoints(node, (value ?? []) as readonly number[]); return; }
  if (name === "viewBox") { ui.setViewBox(node, value as readonly number[] | undefined); return; }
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

/** Follows prop `name`: set again whenever `read`'s value changes. */
export function bindProp(node: UiNode, name: string, read: () => unknown): void {
  createRenderEffect(() => prop(node, name, read()));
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
    for (const key of Object.keys(props)) if (key !== "children" && !skip.includes(key)) next.set(key, props[key]);
    for (const key of prev.keys()) if (!next.has(key)) prop(node, key, undefined);
    for (const [key, value] of next) if (!prev.has(key) || !Object.is(prev.get(key), value)) prop(node, key, value);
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

/** Props from several sources, later ones winning, read through (getters kept). */
export function merge(...sources: unknown[]): Record<string, unknown> {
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
export function list(): never { throw new Error("og.ui: <List> is not an engine primitive; use <For>"); }

/**
 * @internal The development inspector's panel component: src/ui/inspector.tsx
 * sets it in a development bundle (the engine's pump mounts it,
 * src/ui/inspector-host.ts). Here because this module is the one instance the
 * game's bundle and the runtime share.
 */
export const inspector: { panel: ((props: never) => unknown) | null } = { panel: null };

/**
 * @internal The built-in FlowScreen (src/ui/components/flow/flow-screen.tsx), set
 * by the entry of a bundle whose project.ts declares a `flow`
 * (node/build.ts); the UI registration pass mounts it for that flow.
 */
export const flowScreen: { component: ((props: Record<string, never>) => unknown) | null } = { component: null };
