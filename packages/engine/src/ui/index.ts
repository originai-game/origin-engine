// @origingame/engine/ui: what a game's TSX imports. The primitives compile away (nsh-jsx makes their host elements
// in place); these definitions give them their types and serve a primitive used
// as a value. `mount` puts a component on a world's UI; `useStore` reads a store
// as a signal; `t` and the formatters read the mount's world.

import type { DurationStyle, ParticleEmitter, Texture, VfxAsset, VfxSpawnDesc, Viewport, World } from "@origingame/engine";
import { abi } from "../runtime/host.ts";
import { isFrameHeaderActive, readUiHeaderRevs } from "../runtime/ui-sync.ts";
import { decodeWire, encodeWireOpt } from "../runtime/wire.ts";
import { WorldContext, useClock, useRead, useRecord, useResource, useWorld, type RecordTarget } from "./reactive.ts";
import { type Renderer, Renderer as UiRenderer, RendererContext, type UiNode as RtUiNode, component, cond, each, element, insert, spread } from "./rt.ts";
import { type Accessor, batch, catchError, createMemo, createRoot, createSignal, onCleanup, provide, untrack, useContext } from "./signals.ts";

export { batch, createContext, createEffect, createMemo, createRenderEffect, createRoot, createSignal, onCleanup, provide, untrack, useContext } from "./signals.ts";
export { merge, omit } from "./rt.ts";
export { useClock, useRead, useRecord, useResource, useWorld, type RecordTarget } from "./reactive.ts";
export type { Accessor, Context, Signal } from "./signals.ts";
import type { HostProps, UiChild, UiFrame, UiNode } from "./types.ts";
export type { HostProps, UiChild, UiEvent, UiFrame, UiMaterialBinding, UiNode } from "./types.ts";
import { type Skin, type SkinArt, type SkinPart, type SkinRect, type SkinTimeline, pieceClass, pieceImage, skinFeedback, skinPart } from "./skin.ts";
export { beatCue } from "./skin.ts";
export { mountLoading, type LoadingView } from "./loading.ts";
export type { Skin, SkinArt, SkinBeat, SkinFeedback, SkinFeedbacks, SkinPart, SkinPiece, SkinRect, SkinState, SkinTimeline } from "./skin.ts";
export {
  parseRichMarkup,
  type ParsedRichMarkup,
  type RichCharFx,
  type RichPause,
  type RichSpan,
  type RichSpeed,
  type RichTone,
} from "./rich-markup.ts";
export * from "./behaviors/index.ts";

/** Adds deterministic UI-layer trauma shake (`0..1`), decaying smoothly over time (no-op under reduced motion). */
export function shakeUi(trauma = 0.5): void {
  const clamped = Number.isFinite(trauma) ? Math.max(0, Math.min(1, trauma)) : 0.5;
  abi().og_ui_feedback("trauma", clamped);
}

/** Triggers a pack UI feedback event (`"tick"`, `"step"`, `"confirm"`, etc.) with optional `rise` (`0..1`). */
export function playUiFeedback(event: string, rise = 0): void {
  const clamped = Number.isFinite(rise) ? Math.max(0, Math.min(1, rise)) : 0;
  abi().og_ui_feedback(event, clamped);
}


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

/** A box: it stacks its children downwards (`flex-row` sets them side by side, `grid` and `absolute` do as they do in Tailwind) and draws its ground, border and shadow. What everything else is built from. */
export const View = host<HostProps>("view");
/**
 * A paragraph: its strings, the `<Text>` spans nested in it and the `<Icon>` and `<Image>` in it are laid out as one
 * text, wrapping and aligning together. A span draws in its own classes' size, weight, slant, family, colour and
 * decoration; an icon or image is an inline box its px size (an em square without one), centred on the text's
 * middle. A span with `onPress` is pressed on its glyphs (a link). `select-text` lets the player select it and copy.
 * `ruby` on a span is its annotation (furigana), drawn at half its size centred over it; its line grows to hold it.
 */
export const Text = host<HostProps & { ruby?: string | undefined; revealChars?: number | undefined; charFx?: "wave" | "shake" | "jitter" | "pop" | "rainbow" | undefined }>("text");
/** A texture (`og.load.texture` handle, canonical asset id string, or 0 for none) drawn over its box. */
export const Image = host<HostProps & { src?: Texture | string | 0 | undefined }>("image");
/** One glyph of the pack's icon set by `name`, an em square in the ink of its `text-<colour>` class. */
export const Icon = host<HostProps & { name?: string | undefined }>("icon");
/** A bounded viewport around an intrinsic document. `class` sizes the viewport; `contentClass` arranges its children. */
export const Scroll = host<HostProps & { contentClass?: string | undefined; scrollTop?: number | undefined; scrollLeft?: number | undefined }>("scroll");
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
 * A GPU-evaluated vector path (Slug quadratic/cubic Bézier SDF): `d` is SVG
 * path data (`M L H V C S Q T A Z`), filled by `fill-*` or `bg-gradient-*`
 * (using `fillRule`), stroked by `stroke-*` classes, and optionally mapped
 * from `viewBox` (`[w, h]` or `[x, y, w, h]`) with `fit="fill" | "contain"`.
 */
export const Path = host<HostProps & { d: string; fillRule?: "nonzero" | "evenodd" | undefined; viewBox?: readonly [number, number] | readonly [number, number, number, number] | undefined; fit?: "fill" | "contain" | undefined }>("path");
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
 * `restart`, `seed` or the effective params change. As in `og.vfx.spawn`,
 * `params` supplies up to four numbers by name or declaration order; omitted
 * values use the loaded asset's defaults. `solo` selects `when` switches
 * (1 unless supplied), `mute` turns them off even if soloed. Unknown names
 * or non-switch selections warn and prevent playback until corrected.
 * `seed` and the start tick are its randomness.
 * What it draws is the node's ink (`text-<colour>`) times its own colour, in
 * painter's order where the node stands, clipped as it is. Reduced motion
 * draws nothing and shakes nothing; its sounds and events still come.
 */
export const Effect = host<HostProps & {
  effect?: ParticleEmitter | VfxAsset | 0 | undefined;
  params?: VfxSpawnDesc["params"];
  solo?: VfxSpawnDesc["solo"];
  mute?: VfxSpawnDesc["mute"];
  seed?: number | undefined;
  delay?: number | undefined;
  restart?: string | number | undefined;
  unit?: number | undefined;
}>("effect");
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
      return untrack(() => (typeof fb === "function" && fb.length > 0 ? (fb as (e: unknown, r: () => void) => UiChild)(caught.caught, reset) : fb));
    }
    const content = catchError(() => {
      const content = props.children;
      return typeof content === "function" ? (content as () => UiChild)() : content;
    }, e => err.set({ caught: e }));
    return content;
  })) as unknown as UiChild;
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

/** Each world's renderer: its op buffer and handlers. */
/** @internal */
export const renderers = new Map<number, Renderer>();
/** Active unmount callbacks per world so Engine.destroy() tears down every mount cleanly. */
const activeMounts = new Map<number, Set<() => void>>();
/** Mounts created during GameDesc.ui registration, unmounted on hot reload. */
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

/** @internal Syncs locale and viewport into `ui`'s reactive signals in one batch.
 * Zero-FFI on idle ticks when `FrameHeader` revision counters are unchanged. */
export function readUiState(ui: Renderer, world: number): void {
  if (isFrameHeaderActive()) {
    const revs = readUiHeaderRevs();
    const localeChanged = revs.localeRev !== ui.lastLocaleRev;
    const viewportChanged = revs.viewportRev !== ui.lastViewportRev;
    if (!localeChanged && !viewportChanged) return;
    batch(() => {
      if (localeChanged) {
        readLocale(ui, world);
        ui.lastLocaleRev = revs.localeRev;
      }
      if (viewportChanged) {
        ui.syncViewport(abi().og_ui_viewport(world), (b) => decodeWire<Viewport>(b));
        ui.lastViewportRev = revs.viewportRev;
      }
    });
    return;
  }
  batch(() => {
    readLocale(ui, world);
    ui.syncViewport(abi().og_ui_viewport(world), (b) => decodeWire<Viewport>(b));
  });
}

/** The UI layers a mount may be on. */
export type UiLayer = "hud" | "menu" | "modal" | "popover" | "toast" | "tooltip" | "system";

/** Mounts children at the surface layer, retaining their reactive context and lifetime. Defaults its full-screen wrapper to `pointer-events-none` so portaled overlays never block clicks outside their own content. */
export function Portal(props: { layer: UiLayer; class?: string | undefined; children: UiChild }): UiChild {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: Portal is used inside a mount");
  const root = ui.element("view");
  spread(root, {
    get class() { return `absolute inset-0 grid grid-cols-1 grid-rows-1 pointer-events-none ${props.class ?? ""}`; },
    get layer() { return props.layer; },
  });
  insert(root, () => props.children);
  ui.insert(0, root, null);
  onCleanup(() => ui.remove(0, root));
  return null;
}

/**
 * Gives `world`'s interface its skin: what every control and every `part`
 * looks like. Call it once, before the first `mount`; a later call changes
 * what is already drawn. Its parts are taken from the screens' designs, which
 * `og brief uiScreen` starts (`og api show Skin` has the steps).
 *
 * ```ts
 * setSkin(world, {
 *   theme: { colors: COLORS },
 *   parts: { order: { class: ORDER_CLASS, frame: ORDER, states: { lit: ORDER_LIT }, pieces: { label: ORDER_LABEL } } },
 * });
 * ```
 */
export function setSkin(world: World, skin: Skin): void {
  const set = decodeWire<{ ok: true } | { ok: false; reason: string }>(
    abi().og_ui_configure(idOf(world), encodeWireOpt({ feedback: skinFeedback(skin), ...(skin.theme && { theme: skin.theme }) })),
  );
  if (!set.ok) throw new Error(`og.ui: the skin: ${set.reason}`);
  rendererFor(world).setSkin(skin);
}

/** A part of the skin as a component reads it. */
export interface PartLook {
  /** Its classes. */
  readonly class: string;
  /** Its stretched picture, for the root's `frame`. */
  readonly frame: UiFrame | undefined;
  /** Its picture drawn whole, for a `Plate`. */
  readonly art: SkinArt | undefined;
  /** The frames its states fade in. */
  readonly states: SkinPart["states"];
  /** Its name when it has feedback of its own, for the root's `feedback`. */
  readonly feedback: string | undefined;
  /** The place `name` in its picture, and whether it is cut through it; none, and an error said once, when the picture has no such opening. */
  opening(name: string): { readonly rect: SkinRect; readonly hole: boolean } | undefined;
  /** The classes of its inner piece `name`, "" without it. */
  piece(name: string): string;
  /** The picture its inner piece `name` is filled with. */
  image(name: string): string | undefined;
}

/**
 * The part a component is drawn with, followed as the skin changes: the one
 * `name` answers, else the component's own `kind`. For a component with inner
 * pieces; one box or one text takes `part="…"`.
 */
export function usePart(kind: string, name?: () => string | undefined): Accessor<PartLook> {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: usePart is read inside a mount");
  // Its own memo: a name read from a view that changes every tick is one look.
  const named = createMemo(() => name?.());
  return createMemo(() => {
    const skin = ui.skin();
    const asked = named();
    let part = skinPart(skin, asked ?? kind);
    // The openings said to be missing; those of a missing part go without saying.
    const told = part ? new Set<string>() : null;
    if (!part) {
      ui.errors.push(`og.ui: the skin has no part "${asked ?? kind}"`);
      part = skinPart(skin, kind) ?? {};
    }
    const found = part;
    const drawn = () => { ui.drew(asked ?? kind); return found; };
    return {
      get class() { return drawn().class ?? ""; },
      get frame() { return drawn().frame; },
      get art() { return drawn().art; },
      get states() { return drawn().states; },
      feedback: found.feedback && (asked ?? kind),
      opening: (name) => {
        const hole = found.art?.open?.[name];
        const rect = hole ?? found.art?.face?.[name];
        if (rect) return { rect, hole: hole !== undefined };
        if (told && !told.has(name)) {
          told.add(name);
          ui.errors.push(`og.ui: the picture of the skin's part "${asked ?? kind}" has no opening "${name}": what goes in it is not drawn`);
        }
        return undefined;
      },
      piece: (piece) => pieceClass(drawn(), piece),
      image: (piece) => pieceImage(drawn(), piece),
    };
  });
}

/** Answers whether the skin has a part of that name, as the skin changes: for a control that shows nothing rather than the engine's plain look. */
export function useOwnPart(): (name: string) => boolean {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: useOwnPart is read inside a mount");
  return (name) => ui.skin()?.parts[name] !== undefined;
}

/** The skin's timeline `name`, for `Timeline`: its beats, and the errors for what it lacks. */
export function useSkinTimeline(name: () => string): { beat(beat: string): SkinTimeline[string] | undefined } {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: a Timeline is drawn inside a mount");
  const beats = createMemo(() => {
    const found = ui.skin()?.timelines?.[name()];
    if (!found) ui.errors.push(`og.ui: the skin has no timeline "${name()}": all of it shows at once`);
    return found;
  });
  return {
    beat: (beat) => {
      const found = beats();
      if (found && !found[beat]) ui.errors.push(`og.ui: the skin's timeline "${name()}" has no beat "${beat}": it shows at the start`);
      return found?.[beat];
    },
  };
}

/** Loads a texture by canonical asset id inside a mounted UI component (render-side, deterministic). */
export function useTexture(id: string): Texture | 0 {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: useTexture is read inside a mount");
  return ui.texture(id) as Texture | 0;
}

/**
 * Puts `Component(props)` on `world`'s UI, on `layer` (`hud` without one), and
 * sends it at once, so it builds while the game loads. Returns the unmount.
 * What it draws is designed first, a line of words over the view as much as a
 * HUD: `og brief uiScreen "<the idea>: <each element and its words>"`.
 *
 * Text on the `hud` layer is over the scene, so it wears the theme's scene halo
 * (`text-shadow-tag`: an edge and a soft pool, dark under its ink and light only
 * under a near-black ink) and reads on sky, grass and snow with no plate under it; a text's own
 * `text-shadow-*` replaces the halo (`text-shadow-none`: none). The other layers
 * pass down no text shadow.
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
/** Localized time: `clock` (2:05), `stopwatch` for lap times (2:05.42), or `short` for cooldowns. */
export function formatDuration(seconds: number, style?: DurationStyle): string {
  return abi().og_i18n_format_duration(localized(), seconds, style);
}
/** `amount` of money in the mount's locale, `$1,234.50`, by its ISO `currency` code (`og.i18n.formatCurrency`); redrawn when the locale changes. */
export function formatCurrency(amount: number, currency: string): string {
  return abi().og_i18n_format_currency(localized(), amount, currency);
}
