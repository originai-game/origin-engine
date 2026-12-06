// @origingame/engine/ui: what a game's TSX imports (docs/ui.md
// §2.1). The primitives compile away (nsh-jsx makes their host elements
// in place); these definitions give them their types and serve a primitive used
// as a value. `mount` puts a component on a world's UI; `useStore` reads a store
// as a signal; `t` and the formatters read the mount's world.

import type { AnyComponent, AnyResource, Entity, ParticleEmitter, Texture, UiHudSlot, UiLayout, Value, VfxAsset, Viewport, World } from "@origingame/engine";
import { abi } from "../runtime/host.ts";
import { isFrameHeaderActive, readUiHeaderRevs } from "../runtime/ui-sync.ts";
import { decodeWire, encodeWireOpt } from "../runtime/wire.ts";
import { type Renderer, Renderer as UiRenderer, RendererContext, type UiNode as RtUiNode, component, cond, each, element, insert, spread } from "./rt.ts";
import { type Accessor, batch, catchError, createContext, createMemo, createRoot, createSignal, onCleanup, provide, untrack, useContext } from "./signals.ts";

export { batch, createContext, createEffect, createMemo, createRenderEffect, createRoot, createSignal, onCleanup, provide, untrack, useContext } from "./signals.ts";
export { merge } from "./rt.ts";
export type { Accessor, Context, Signal } from "./signals.ts";
import type { HostProps, PackComponent, PackSlot, PackVariant, UiChild, UiNode } from "./types.ts";
export type { HostProps, PackComponent, PackSlot, PackVariant, UiChild, UiEvent, UiMaterialBinding, UiNode } from "./types.ts";
export * from "./behaviors/index.ts";


/** The id the host calls take: the runtime's world (WorldImpl) carries it. */
function idOf(world: World): number {
  return (world as unknown as { readonly id: number }).id;
}

function host<P extends HostProps>(tag: string): (props: P) => UiNode {
  return (props) => {
    const node = element(tag);
    spread(node, props as unknown as Record<string, unknown>);
    return node;
  };
}

/** A box: it lays out its children by its classes (`flex`, `grid`, `absolute`) and draws its ground, border and shadow. What everything else is built from. */
export const View = host<HostProps>("view");
/**
 * A paragraph: its strings, the `<Text>` spans nested in it and the `<Icon>` and `<Image>` in it are laid out as one
 * text, wrapping and aligning together. A span draws in its own classes' size, weight, slant, family, colour and
 * decoration; an icon or image is an inline box its px size (an em square without one), centred on the text's
 * middle. A span with `onPress` is pressed on its glyphs (a link). `select-text` lets the player select it and copy.
 * `ruby` on a span is its annotation (furigana), drawn at half its size centred over it; its line grows to hold it.
 */
export const Text = host<HostProps & { ruby?: string | undefined }>("text");
/** A texture (`og.load.texture`; 0 none) drawn over its box, stretched; a class's `nine-<name>` slices a pack's. */
export const Image = host<HostProps & { src?: Texture | 0 | undefined }>("image");
/** One glyph of the pack's icon set by `name`, an em square in the ink of its `text-<colour>` class. */
export const Icon = host<HostProps & { name?: string | undefined }>("icon");
/** A bounded viewport around an intrinsic document. `class` sizes the viewport; `contentClass` arranges its children. */
export const Scroll = host<HostProps & { contentClass?: string | undefined }>("scroll");
/**
 * A polyline in its box: `points` are x, y pairs in CSS px from the box's
 * top left, stroked by `stroke-*` classes (colour and width; the ink and 1
 * px without), round joins and caps, `closed` back to the first point. With
 * `viewBox` (`[w, h]` or `[x, y, w, h]`) the points are in that space,
 * mapped onto the laid-out box as it paints: stretched to fill it, or with
 * `fit="contain"` scaled uniformly and centred; the stroke stays in px. No
 * fill, curves or dashes: what can be an image is an `Image`.
 */
export const Line = host<HostProps & { points: readonly number[]; closed?: boolean | undefined; viewBox?: readonly [number, number] | readonly [number, number, number, number] | undefined; fit?: "fill" | "contain" | undefined }>("line");
/**
 * An engine effect played in the UI: `effect` is an `og.load.emitter` handle
 * (the `type particles` asset `og.ParticleSystem` runs in the world) or an
 * `og.load.vfx` handle (the composed effect `og.Vfx` plays), 0 none; without
 * one the node plays its class's `effect-<name>` of the pack. One asset, one
 * evaluation: the node asks the effect what it cues and draws each tick as
 * the world does. Its emitters, flipbooks and glows draw; its sounds play;
 * its shakes shake the camera; its events (`event`, `impact`) fire `onCue`
 * with the name as `key`. Its meshes, trails, beams, lights and decals need
 * the scene and do not draw (a warning names the first). Its origin is the
 * centre of the laid-out box, 1 unit `unit` CSS px (1 unless given) and +y up
 * (`gravity 0 -600 0` falls down the screen); a `box` emitter shape is the
 * box itself. An effect authored for the world, in metres, draws at a HUD's
 * size with `unit` the px a metre should cover. It starts when the node
 * first draws, `delay` seconds later when given, and again whenever
 * `restart` changes; `seed` and the tick it started are its randomness.
 * What it draws is the node's ink (`text-<colour>`) times its own colour, in
 * painter's order where the node stands, clipped as it is. Reduced motion
 * draws nothing and shakes nothing; its sounds and events still come.
 */
export const Effect = host<HostProps & { effect?: ParticleEmitter | VfxAsset | 0 | undefined; seed?: number | undefined; delay?: number | undefined; restart?: string | number | undefined; unit?: number | undefined }>("effect");
/**
 * A text field the player types in: `value` its text, `onChange` each edit (`value` the new text), `placeholder` shown while empty.
 * `type` and `inputMode` choose the on-screen keyboard, `secret` masks what is typed, `multiline` takes several lines, `maxLength` caps its length.
 */
export const Input = host<HostProps & {
  value?: string | undefined;
  placeholder?: string | undefined;
  type?: "text" | "password" | "number" | "email" | "url" | "tel" | "search" | undefined;
  inputMode?: "none" | "text" | "decimal" | "numeric" | "tel" | "search" | "email" | "url" | undefined;
  autoComplete?: string | undefined;
  secret?: boolean | undefined;
  multiline?: boolean | undefined;
  /** A multi-line field at least this many lines tall (more than 1 makes it multi-line). */
  rows?: number | undefined;
  maxLength?: number | undefined;
}>("input");

/** `<Show when={c} fallback={…} keyed>`: compiled to the renderer's `cond`. */
export function Show<T>(props: { when: T | undefined | null | false; fallback?: UiChild; keyed?: boolean; children: UiChild | ((value: () => NonNullable<T>) => UiChild) }): UiChild {
  return cond(() => props.when, () => {
    const child = props.children;
    return typeof child === "function" && child.length > 0 ? child(() => props.when as NonNullable<T>) : child;
  }, () => props.fallback, props.keyed) as UiChild;
}
/** `<For each={items} key={(i) => i.slot}>{(item, index) => …}</For>`: compiled to the renderer's `each`. A row is kept while its key is; without `key`, an object item's `id` is its key (a keyed collection keeps its rows, its entrances and its state, when the view model makes the array afresh), and any other item is its own. */
export function For<T>(props: { each: readonly T[] | undefined | null; key?: (item: T) => unknown; children: (item: () => T, index: () => number) => UiChild }): UiChild {
  return each(() => props.each, (item, index) => props.children(item, index), props.key) as UiChild;
}

const MATCH = Symbol("Match");
type MatchProps<T> = { when: T | undefined | null | false; children: UiChild | ((value: () => NonNullable<T>) => UiChild) };

/** One case of a `Switch`: shown when `when` is truthy and no case before it is. */
export function Match<T>(props: MatchProps<T>): UiChild {
  return { [MATCH]: props } as unknown as UiChild;
}

/**
 * `<Switch fallback={…}><Match when={a}>…</Match><Match when={b}>…</Match></Switch>`:
 * the first case whose `when` holds, made again only when which case holds
 * changes; `fallback` when none does.
 */
export function Switch(props: { fallback?: UiChild; children: UiChild }): UiChild {
  const cases = createMemo(() => {
    const out: MatchProps<unknown>[] = [];
    const walk = (c: unknown): void => {
      if (Array.isArray(c)) c.forEach(walk);
      else if (typeof c === "function") walk(c());
      else if (c && typeof c === "object" && MATCH in c) out.push((c as { [MATCH]: MatchProps<unknown> })[MATCH]);
    };
    walk(props.children);
    return out;
  });
  const index = createMemo(() => cases().findIndex((c) => Boolean(c.when)));
  return createMemo(() => {
    const i = index();
    if (i < 0) return untrack(() => props.fallback);
    const c = cases()[i]!;
    return untrack(() => {
      const content = c.children;
      return typeof content === "function" && content.length > 0 ? content(() => c.when as never) : content;
    });
  }) as unknown as UiChild;
}

/**
 * Catches errors while rendering and updating its subtree and renders
 * `fallback` instead, passing the thrown error and a `reset` callback that
 * retries rendering `children`.
 */
export function ErrorBoundary(props: { fallback: UiChild | ((error: unknown, reset: () => void) => UiChild); children: UiChild }): UiChild {
  const err = createSignal<{ caught: unknown } | null>(null, { equals: false });
  const reset = () => err.set(null);
  return batch(() => createMemo(() => {
    const caught = err();
    if (caught !== null) {
      const fb = props.fallback;
      return untrack(() => (typeof fb === "function" ? (fb as (e: unknown, r: () => void) => UiChild)(caught.caught, reset) : fb));
    }
    const content = catchError(() => {
      const content = props.children;
      return typeof content === "function" ? (content as () => UiChild)() : content;
    }, e => err.set({ caught: e }));
    return content;
  })) as unknown as UiChild;
}

/**
 * The pack's classes for a component's slot (and its variant): put it last
 * in the slot's `class`. It answers a `@Component.slot[.variant]` token that
 * the UI's class resolver replaces with the pack's strings; the cook folds a
 * call with literal arguments into the strings themselves.
 *
 * The component and slot are checked against `OgUi.PackSlots`, the slots the
 * default pack and the project's pack declare, and so is a variant written
 * as a literal. A variant computed at run time (a `string`: a tone or rarity
 * from game data) is not checked: one the pack does not declare takes the
 * slot's own dressing.
 */
export function packClass<C extends PackComponent, S extends PackSlot<C>, V extends string>(component: C, slot: S, variant: (V & (string extends V ? unknown : never)) | undefined): string;
export function packClass<C extends PackComponent, S extends PackSlot<C>>(component: C, slot: S, variant?: PackVariant<C, S> | undefined): string;
export function packClass(component: string, slot: string, variant?: string | undefined): string {
  return variant ? `@${component}.${slot}.${variant}` : `@${component}.${slot}`;
}

const WorldContext = createContext<World | null>(null);

/** The world of the mount being built or run. */
export function useWorld(): World {
  const world = useContext(WorldContext);
  if (!world) throw new Error("og.ui: useWorld is read inside a mount");
  return world;
}

/**
 * The world's tick and its length in seconds (`dt`), as of the last tick
 * boundary: what a component paces itself by (a typewriter's characters per
 * second), never the wall clock. Read inside a mount.
 */
export function useClock(): Accessor<{ tick: number; dt: number }> {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: useClock is read inside a mount");
  return ui.clock;
}

/**
 * The active UI viewport (width, height, DPR, safe area, breakpoint and HUD
 * band), updated reactively at tick boundaries when the surface changes.
 * Read inside a mount.
 */
export function useViewport(): Accessor<Viewport> {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: useViewport is read inside a mount");
  const wid = idOf(ui.world);
  if (ui.viewport() === null) {
    ui.syncViewport(abi().og_ui_viewport(wid), (b) => decodeWire<Viewport>(b));
  }
  return () => ui.viewport()!;
}

/**
 * The resolved declarative UI layout for the active viewport breakpoint
 * (engine defaults → active style pack → configured `file.layout`), updated
 * reactively when the viewport breakpoint, style or layout changes. Read inside
 * a mount.
 */
export function useLayout(): Accessor<UiLayout> {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: useLayout is read inside a mount");
  const wid = idOf(ui.world);
  if (ui.layout() === null) {
    ui.syncLayout(abi().og_ui_layout(wid), (b) => decodeWire<UiLayout>(b));
  }
  return () => ui.layout()!;
}

/**
 * The resolved HUD slot placement rule for `name` at the active breakpoint
 * (zone, order, gap, align, direction, compact, scale, opacity, hidden).
 * Unknown slot names fall back to a visible default in `top-start`, compact
 * on phones as the layout's own slots are.
 */
export function useHudSlot(name: string | Accessor<string>): Accessor<UiHudSlot> {
  const layout = useLayout();
  const viewport = useViewport();
  return createMemo(() => {
    const key = typeof name === "function" ? name() : name;
    const current = layout();
    const phone = viewport().breakpoint === "phonePortrait" || viewport().breakpoint === "phoneLandscape";
    return (
      current.hud.slots[key] ?? {
        zone: "top-start",
        order: 0,
        gap: current.hud.gap,
        align: "start",
        direction: "column",
        compact: phone,
        scale: 1,
        opacity: 1,
        hidden: false,
      }
    );
  });
}

/** Each world's renderer: its op buffer and handlers. */
/** @internal */
export const renderers = new Map<number, Renderer>();
/** Active unmount callbacks per world so Engine.destroy() tears down every mount cleanly. */
const activeMounts = new Map<number, Set<() => void>>();
/** Mounts created during GameDesc.ui / FlowScreen registration, unmounted on hot reload. */
const presentationMounts = new Map<number, Set<() => void>>();
let capturingPresentation: Set<() => void> | null = null;

/** @internal */
export function rendererFor(world: World): Renderer {
  let ui = renderers.get(idOf(world));
  if (!ui) {
    ui = new UiRenderer(
      (bytes) => abi().og_engine_ui_patch(idOf(world), bytes),
      world,
      { useFrameHeaderGate: true },
    );
    renderers.set(idOf(world), ui);
  }
  return ui;
}

/** @internal Unmounts any prior registration mounts for `worldId`, then captures new mounts made by `run`. */
export function runPresentationMounts(worldId: number, run: () => void): void {
  const previous = presentationMounts.get(worldId);
  if (previous) {
    presentationMounts.delete(worldId);
    for (const unmount of [...previous]) unmount();
  }
  const next = new Set<() => void>();
  presentationMounts.set(worldId, next);
  const outer = capturingPresentation;
  capturingPresentation = next;
  try {
    run();
  } finally {
    capturingPresentation = outer;
  }
}

/** @internal Tears down all mounts and renderer tables for an engine being destroyed. */
export function disposeRenderer(worldId: number): void {
  presentationMounts.delete(worldId);
  const mounts = activeMounts.get(worldId);
  if (mounts) {
    activeMounts.delete(worldId);
    for (const unmount of [...mounts]) {
      try { unmount(); } catch { /* engine is being torn down */ }
    }
  }
  const ui = renderers.get(worldId);
  if (ui) {
    ui.disposeAll();
    renderers.delete(worldId);
  }
}

/** @internal Sets `ui.locale` to the world's locale and its loaded locales; read at each tick boundary. */
export function readLocale(ui: Renderer, world: number): void {
  const locale = decodeWire<{ active: string; locales: string[]; generation: number }>(abi().og_i18n_locale(world));
  ui.locale.set(`${locale.active}|${locale.locales.join(",")}|${locale.generation}`);
}

/** @internal Syncs locale, viewport, and resolved layout into `ui`'s reactive signals in one batch.
 * Zero-FFI on idle ticks when `FrameHeader` revision counters are unchanged. */
export function readUiState(ui: Renderer, world: number): void {
  if (isFrameHeaderActive()) {
    const revs = readUiHeaderRevs();
    const localeChanged = revs.localeRev !== ui.lastLocaleRev;
    const viewportChanged = revs.viewportRev !== ui.lastViewportRev;
    const layoutChanged = revs.layoutRev !== ui.lastLayoutRev;
    if (!localeChanged && !viewportChanged && !layoutChanged) return;
    batch(() => {
      if (localeChanged) {
        readLocale(ui, world);
        ui.lastLocaleRev = revs.localeRev;
      }
      if (viewportChanged || layoutChanged) {
        const h = abi();
        if (viewportChanged) {
          ui.syncViewport(h.og_ui_viewport(world), (b) => decodeWire<Viewport>(b));
          ui.lastViewportRev = revs.viewportRev;
        }
        if (layoutChanged) {
          ui.syncLayout(h.og_ui_layout(world), (b) => decodeWire<UiLayout>(b));
          ui.lastLayoutRev = revs.layoutRev;
        }
      }
    });
    return;
  }
  batch(() => {
    readLocale(ui, world);
    const h = abi();
    ui.syncViewport(h.og_ui_viewport(world), (b) => decodeWire<Viewport>(b));
    ui.syncLayout(h.og_ui_layout(world), (b) => decodeWire<UiLayout>(b));
  });
}

/** The UI layers a mount may be on. */
export type UiLayer = "hud" | "menu" | "modal" | "popover" | "toast" | "tooltip" | "system";

/** Mounts children at the surface layer, retaining their reactive context and lifetime. Defaults its full-screen wrapper to `pointer-events-none` so portaled overlays never block clicks outside their own content. */
export function Portal(props: { layer: UiLayer; class?: string | undefined; children: UiChild }): UiChild {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: Portal is used inside a mount");
  const root = ui.element("view");
  ui.setClass(root, `absolute inset-0 grid grid-cols-1 grid-rows-1 pointer-events-none ${props.class ?? ""}`);
  spread(root, { get layer() { return props.layer; } });
  insert(root, () => props.children);
  ui.insert(0, root, null);
  onCleanup(() => ui.remove(0, root));
  return null;
}

/**
 * Puts `Component(props)` on `world`'s UI, on `layer` (`hud` without one), and
 * sends it at once, so it builds while the game loads. Returns the unmount.
 */
export function mount<P>(world: World, Component: (props: P) => UiChild, props: P, options?: { layer?: UiLayer }): () => void {
  const wid = idOf(world);
  const ui = rendererFor(world);
  ui.sendTables();
  readUiState(ui, wid);
  let dispose!: () => void;
  let root!: RtUiNode;
  try {
    root = createRoot((d) => {
      dispose = d;
      return batch(() =>
        provide(RendererContext, ui, () => provide(WorldContext, world, () => {
          const node = element("view");
          // The mount is the UI's surface, one grid cell: a component's root is
          // stretched to the surface's size (definite, so its `flex-1` and `h-full`
          // children fill it) unless it sizes or places itself. The cell is
          // `minmax(0, 1fr)` both ways: a grid item's automatic minimum is its
          // content, so a long row would widen an implicit track past the
          // surface and carry the screen off it.
          ui.setClass(node, "absolute inset-0 grid grid-cols-1 grid-rows-1");
          ui.setProp(node, "layer", options?.layer ?? "hud");
          insert(node, component(Component, props));
          return node;
        })),
      );
    });
  } catch (e) {
    dispose?.();
    throw e;
  }
  ui.insert(0, root, null);
  ui.flush();
  let done = false;
  const unmount = () => {
    if (done) return;
    done = true;
    activeMounts.get(wid)?.delete(unmount);
    presentationMounts.get(wid)?.delete(unmount);
    dispose();
    if (renderers.get(wid) === ui) {
      ui.remove(0, root);
      ui.flush();
    }
  };
  let set = activeMounts.get(wid);
  if (!set) activeMounts.set(wid, (set = new Set()));
  set.add(unmount);
  capturingPresentation?.add(unmount);
  return unmount;
}

/**
 * A store as a signal accessor, subscribed while the component lives. An
 * object's fields are read apart: `state().vitals` is followed only by what
 * reads it and runs again only when `vitals` changes, so a system may publish
 * its whole view model every tick and the tree redraws what moved. A write
 * that changes nothing redraws nothing.
 */
export function useStore<T>(store: { subscribe(run: (value: T) => void): () => void }): Accessor<T> {
  const value = createSignal<T>(undefined as T, { equals: false });
  onCleanup(store.subscribe((v) => value.set(v)));
  const names = createMemo<readonly string[] | undefined>(() => {
    const v = value();
    return v !== null && typeof v === "object" && !Array.isArray(v) ? Object.keys(v) : undefined;
  }, undefined, { equals: (a, b) => a === b || (!!a && !!b && a.length === b.length && a.every((key, i) => key === b[i])) });
  const fields = createMemo(() => {
    const keys = names();
    if (!keys) return undefined;
    const view = {};
    for (const key of keys) {
      Object.defineProperty(view, key, { get: createMemo(() => (value() as Record<string, unknown> | null)?.[key]), enumerable: true });
    }
    return view as T;
  });
  return () => fields() ?? value();
}

/** `next`, or `prev` wherever the two hold the same plain data: a read that changed nothing gives the value it gave before. */
function kept<T>(next: T, prev: unknown): T {
  if (Object.is(next, prev) || typeof next !== "object" || next === null || typeof prev !== "object" || prev === null) return next;
  const list = Array.isArray(next);
  if (list !== Array.isArray(prev)) return next;
  const proto = Object.getPrototypeOf(next);
  if (!list && proto !== Object.prototype && proto !== null) return next;
  const from = next as Record<string, unknown>, before = prev as Record<string, unknown>;
  const keys = Object.keys(from);
  let same = keys.length === Object.keys(before).length;
  const out: Record<string, unknown> = list ? [] as unknown as Record<string, unknown> : {};
  for (const key of keys) {
    const part = kept(from[key], before[key]);
    out[key] = part;
    same &&= Object.hasOwn(before, key) && Object.is(part, before[key]);
  }
  return (same ? prev : out) as T;
}

/**
 * What `read` makes of the world, read again at each tick boundary: how a
 * component shows the simulation's own state (a record, a resource, an engine
 * fact such as `og.abilities.view` or `og.story.quests`) without the game
 * copying it into a store each tick. A read that gives the same data gives
 * the same value, part by part, so only what changed redraws. `read` only
 * reads: it never writes the world, and what it reads never feeds the
 * simulation. It runs outside every system; in a component mounted from
 * inside a system, its first read is that system's and needs the resources
 * read among the system's reads. Read inside a mount.
 */
export function useRead<T>(read: (world: World) => T): Accessor<T> {
  const world = useWorld(), clock = useClock();
  return createMemo<T>((prev) => {
    clock();
    return kept(untrack(() => read(world)), prev);
  });
}

/**
 * An entity's component as the simulation last left it, read again at each
 * tick boundary (`useRead`): `const health = useRecord(hero, og.Stat)`, then
 * `<StatBar value={health()?.value ?? 0} max={100} />`. `entity` is an entity
 * or a function giving one (a prop); undefined while there is no entity, it
 * is dead or it has no such component. Read inside a mount.
 */
export function useRecord<C extends AnyComponent>(entity: Entity | null | undefined | Accessor<Entity | null | undefined>, component: C): Accessor<Value<C> | undefined> {
  return useRead((world) => {
    const e = typeof entity === "function" ? entity() : entity;
    if (!e) return undefined;
    const got = world.get(e, component);
    return got.ok ? got.value : undefined;
  });
}

/**
 * A resource's fields as the simulation last left them, read again at each
 * tick boundary (`useRead`): `const score = useResource(Score)`, then
 * `<Text>{score()?.value}</Text>`. A copy of its fields, never the live
 * handle, so nothing here writes it; undefined for a resource the world does
 * not have. Read inside a mount.
 */
export function useResource<R extends AnyResource>(resource: R): Accessor<Value<R> | undefined> {
  return useRead((world) => {
    const got = world.resource(resource);
    if (!got.ok) return undefined;
    const handle = got.value as Record<string, unknown>, fields: Record<string, unknown> = {};
    for (const key of Object.keys(handle)) {
      const value = handle[key];
      if (typeof value !== "function") fields[key] = value;
    }
    return fields as Value<R>;
  });
}

/** The mount's world, read with its locale so the caller redraws when the locale changes. */
function localized(): number {
  useContext(RendererContext)?.locale();
  return idOf(useWorld());
}

/** The translation of `key` in the mount's locale (`params` fill its slots); redrawn when the locale changes. */
export function t(key: string, params?: Record<string, unknown>): string {
  return abi().og_i18n_t(localized(), key, encodeWireOpt(params));
}
/** `value` in the mount's locale: its grouping, separators and digits (`og.i18n.formatNumber`, whose `format` it takes); redrawn when the locale changes. */
export function formatNumber(value: number, format?: unknown): string {
  return abi().og_i18n_format_number(localized(), value, encodeWireOpt(format));
}
/** `value` written short in the mount's locale, `1.2K`, `1.2M`, `1.2万`, with `decimals` places (`og.i18n.formatCompact`); redrawn when the locale changes. */
export function formatCompact(value: number, decimals?: number): string {
  return abi().og_i18n_format_compact(localized(), value, decimals);
}
/** `seconds` as a clock face, `2:05` and `1:02:03`, or by `style` a narrow cooldown label (`og.i18n.formatDuration`); redrawn when the locale changes. */
export function formatDuration(seconds: number, style?: string): string {
  return abi().og_i18n_format_duration(localized(), seconds, style);
}
/** `amount` of money in the mount's locale, `$1,234.50`, by its ISO `currency` code (`og.i18n.formatCurrency`); redrawn when the locale changes. */
export function formatCurrency(amount: number, currency: string): string {
  return abi().og_i18n_format_currency(localized(), amount, currency);
}
