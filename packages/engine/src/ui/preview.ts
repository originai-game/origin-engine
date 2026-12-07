// The UI without the game runtime (`@origingame/engine/ui/preview`,
// docs/ui.md §7): crates/og-ui-preview, the retained tree, the text stack
// and the paint pass (no renderer) as a wasm module, behind the transport the
// TSX renderer already speaks. `mount` is the engine's; what it sends goes
// to the module instead of an engine.
//
//   import { loadUiPreview } from "@origingame/engine/ui/preview";
//   const ui = await loadUiPreview();
//   ui.font(await bytes("/fonts/InstrumentSans.ttf"));
//   await ui.attach(canvas.transferControlToOffscreen());
//   ui.surface({ width: 960, height: 540, dpr: devicePixelRatio });
//   ui.mount(Hud, { hp: 8, maxHp: 100 });
//   requestAnimationFrame(function draw(ms) { ui.frame(ms / 1000); requestAnimationFrame(draw); });
//
// The module has no world: a component that reads one (`og.*`) or loads
// art is refused by name. `t` and the format functions answer from the
// cooked string tables the page gives (`bundle`, then `strings`), in the
// locale `settings` sets. One module
// instance is one UI; the module is `dist/ui-preview/og-ui-preview_bg.wasm`
// beside its wasm-bindgen glue (`scripts/build-ui-preview.sh`).

import type { World } from "@origingame/engine";
import { bindUiHost } from "../runtime/host.ts";
import type { Result } from "../runtime/result.ts";
import { decodeWire } from "../runtime/wire.ts";
import { worldFor } from "../runtime/world.ts";
import { mount, readUiState, renderers, type UiChild } from "./index.ts";

/** Where the module's wasm is: its URL, a fetch of it, its bytes or its compiled module. */
export type UiPreviewWasm = URL | string | Response | Promise<Response> | BufferSource | WebAssembly.Module;

export interface UiPreviewSurface {
  /** The surface, CSS px. */
  width: number;
  height: number;
  /** Device pixels a CSS px (default 1). */
  dpr?: number;
  /** The safe area's insets, CSS px (default none). */
  safeArea?: { top: number; right: number; bottom: number; left: number };
}

export interface UiPreviewSettings {
  /** `prefers-contrast: more`. */
  highContrast?: boolean;
  /** `prefers-reduced-motion`. */
  reducedMotion?: boolean;
  /** `pointer: coarse`: a finger. */
  coarsePointer?: boolean;
  /** The player's text size (default 1). */
  textScale?: number;
  /** The writing direction is right to left. */
  rtl?: boolean;
  /** The locale texts are laid out in, BCP 47 (default `en`). */
  language?: string;
}

export interface UiPreview {
  /** The world `mount` and handlers are given: it has an id and nothing behind it. */
  readonly world: World;
  /** Draws on `canvas` with WebGPU; without it the UI lays out, takes input and fires events undrawn. */
  attach(canvas: OffscreenCanvas): Promise<Result<void>>;
  surface(surface: UiPreviewSurface): void;
  settings(settings: UiPreviewSettings): void;
  /** A cooked style pack's data over the default pack; null for the default alone. */
  pack(bytes: Uint8Array | null): Result<void>;
  /** A font file texts draw from, in the order given. */
  font(bytes: Uint8Array): Result<void>;
  /** Loads a cooked icon atlas (`fontBytes` + `cellsBin`) for `<Icon>` rendering. */
  iconAtlas(fontBytes: Uint8Array, cellsBin: Uint8Array): Result<void>;
  /** Uploads an RGBA8 texture for `<Image src={handle}>` and pack `nine-*` / `bg-tex-*` surfaces. */
  texture(name: string, handle: number | bigint, width: number, height: number, rgba: Uint8Array): Result<void>;
  /** Registers a custom WGSL UI material shader for `material-*` and `<View material={...}>`. */
  material(name: string, wgsl: string, paramsBin: Uint8Array): Result<void>;
  /** Registers a cooked VFX blob for `<Effect>` preview rendering. */
  effect(name: string, vfxBytes: Uint8Array): Result<void>;
  /** Delivers Web IME `compositionupdate` / `compositionend` preedit state. */
  composition(preedit: string | null): void;
  /** The manifest (`cooked/bundle.ogb`) of the bundle string tables come from. */
  bundle(manifest: Uint8Array): Result<void>;
  /** The cooked string table `id` (`@ui/...` for a built-in component's), before the mounts that translate with it. */
  strings(id: string, bytes: Uint8Array): Result<void>;
  /** `Component(props)` on the surface; the unmount. */
  mount<P>(Component: (props: P) => UiChild, props: P): () => void;
  /** The pointer on the surface, CSS px; `inside` false once it left. */
  pointer(x: number, y: number, state?: { inside?: boolean; pressed?: boolean; released?: boolean }): void;
  wheel(deltaX: number, deltaY: number): void;
  /** A key pressed, by its `KeyboardEvent.code`. */
  key(code: string, modifiers?: { shift?: boolean; ctrl?: boolean; alt?: boolean; meta?: boolean }): void;
  /** Text typed into the focused `Input`. */
  text(text: string): void;
  /**
   * One frame at `seconds` of the page's clock: input, layout, paint, the draw on an attached canvas,
   * then the handlers of the events it fired, whose writes the next frame shows.
   */
  frame(seconds: number): Result<void>;
  /** What the renderer or a handler reported since the last call. */
  errors(): string[];
}

interface Glue {
  default(input: { module_or_path: UiPreviewWasm }): Promise<unknown>;
  og_ui_preview_attach(canvas: OffscreenCanvas): Promise<Uint8Array>;
  og_ui_preview_surface(width: number, height: number, dpr: number, top: number, right: number, bottom: number, left: number): void;
  og_ui_preview_settings(highContrast: boolean, reducedMotion: boolean, coarsePointer: boolean, textScale: number, rtl: boolean, language: string): void;
  og_ui_preview_pack(bytes?: Uint8Array | null): Uint8Array;
  og_ui_preview_font(bytes: Uint8Array): Uint8Array;
  og_ui_preview_icon_atlas(fontBytes: Uint8Array, cellsBin: Uint8Array): Uint8Array;
  og_ui_preview_texture(name: string, handle: bigint, width: number, height: number, rgba: Uint8Array): Uint8Array;
  og_ui_preview_material(name: string, wgsl: string, paramsBin: Uint8Array): Uint8Array;
  og_ui_preview_effect(name: string, vfxBytes: Uint8Array): Uint8Array;
  og_ui_preview_composition(preedit?: string | null): void;
  og_ui_preview_patch(bytes: Uint8Array): Uint8Array;
  og_ui_preview_viewport(): Uint8Array;
  og_ui_preview_layout(): Uint8Array;
  og_ui_preview_locale(): Uint8Array;
  og_ui_preview_bundle(manifest: Uint8Array): Uint8Array;
  og_ui_preview_strings(id: string, bytes: Uint8Array): Uint8Array;
  og_ui_preview_t(key: string, args?: Uint8Array | null): string;
  og_ui_preview_has(key: string): boolean;
  og_ui_preview_format_number(value: number, format?: Uint8Array | null): string;
  og_ui_preview_format_compact(value: number, decimals?: number | null): string;
  og_ui_preview_format_currency(amount: number, currency: string): string;
  og_ui_preview_format_date(timeMs: number, format?: Uint8Array | null): string;
  og_ui_preview_format_time(timeMs: number, format?: Uint8Array | null): string;
  og_ui_preview_format_duration(seconds: number, style?: string | null): string;
  og_ui_preview_pointer(x: number, y: number, inside: boolean, pressed: boolean, released: boolean): void;
  og_ui_preview_wheel(dx: number, dy: number): void;
  og_ui_preview_key(code: string, shift: boolean, ctrl: boolean, alt: boolean, meta: boolean): void;
  og_ui_preview_text(text: string): void;
  og_ui_preview_frame(seconds: number): Uint8Array;
}

/** The preview's one world. */
const WORLD = 1;

/** Loads the module and binds it as the UI's host: this page's `mount` and `og.ui` reads go to it. */
export async function loadUiPreview(wasm?: UiPreviewWasm): Promise<UiPreview> {
  // Named at run time: the glue exists once scripts/build-ui-preview.sh ran.
  const glueUrl = new URL("../../dist/ui-preview/og-ui-preview.js", import.meta.url).href;
  const glue = (await import(glueUrl)) as Glue;
  await glue.default({ module_or_path: wasm ?? new URL("../../dist/ui-preview/og-ui-preview_bg.wasm", import.meta.url) });
  bindUiHost("UI preview", {
    og_engine_ui_patch: (_world: number, bytes: Uint8Array) => glue.og_ui_preview_patch(bytes),
    og_ui_viewport: () => glue.og_ui_preview_viewport(),
    og_ui_layout: () => glue.og_ui_preview_layout(),
    og_i18n_locale: () => glue.og_ui_preview_locale(),
    og_i18n_t: (_world: number, key: string, args?: Uint8Array | null) => glue.og_ui_preview_t(key, args),
    og_i18n_has: (_world: number, key: string) => glue.og_ui_preview_has(key),
    og_i18n_format_number: (_world: number, value: number, format?: Uint8Array | null) => glue.og_ui_preview_format_number(value, format),
    og_i18n_format_compact: (_world: number, value: number, decimals?: number | null) => glue.og_ui_preview_format_compact(value, decimals),
    og_i18n_format_currency: (_world: number, amount: number, currency: string) => glue.og_ui_preview_format_currency(amount, currency),
    og_i18n_format_date: (_world: number, timeMs: number, format?: Uint8Array | null) => glue.og_ui_preview_format_date(timeMs, format),
    og_i18n_format_time: (_world: number, timeMs: number, format?: Uint8Array | null) => glue.og_ui_preview_format_time(timeMs, format),
    og_i18n_format_duration: (_world: number, seconds: number, style?: string | null) => glue.og_ui_preview_format_duration(seconds, style),
  });
  const world = worldFor(WORLD) as unknown as World;
  let surface: Required<UiPreviewSurface> = { width: 1280, height: 720, dpr: 1, safeArea: { top: 0, right: 0, bottom: 0, left: 0 } };
  let settings: Required<UiPreviewSettings> = { highContrast: false, reducedMotion: false, coarsePointer: false, textScale: 1, rtl: false, language: "en" };
  const reported: string[] = [];
  /** The mounts read the surface, the layout and the locale again, as at an engine's tick boundary. */
  const sync = () => {
    const ui = renderers.get(WORLD);
    if (ui) readUiState(ui, WORLD);
    return ui;
  };
  return {
    world,
    attach: async (canvas) => decodeWire<Result<void>>(await glue.og_ui_preview_attach(canvas)),
    surface(next) {
      surface = { ...surface, ...next };
      const s = surface.safeArea;
      glue.og_ui_preview_surface(surface.width, surface.height, surface.dpr, s.top, s.right, s.bottom, s.left);
      sync();
    },
    settings(next) {
      settings = { ...settings, ...next };
      glue.og_ui_preview_settings(settings.highContrast, settings.reducedMotion, settings.coarsePointer, settings.textScale, settings.rtl, settings.language);
      sync();
    },
    pack: (bytes) => decodeWire<Result<void>>(glue.og_ui_preview_pack(bytes)),
    font: (bytes) => decodeWire<Result<void>>(glue.og_ui_preview_font(bytes)),
    iconAtlas: (fontBytes, cellsBin) => decodeWire<Result<void>>(glue.og_ui_preview_icon_atlas(fontBytes, cellsBin)),
    texture: (name, handle, width, height, rgba) =>
      decodeWire<Result<void>>(glue.og_ui_preview_texture(name, BigInt(handle), width, height, rgba)),
    material: (name, wgsl, paramsBin) => decodeWire<Result<void>>(glue.og_ui_preview_material(name, wgsl, paramsBin)),
    effect: (name, vfxBytes) => decodeWire<Result<void>>(glue.og_ui_preview_effect(name, vfxBytes)),
    composition: (preedit) => glue.og_ui_preview_composition(preedit),
    bundle: (manifest) => decodeWire<Result<void>>(glue.og_ui_preview_bundle(manifest)),
    strings: (id, bytes) => decodeWire<Result<void>>(glue.og_ui_preview_strings(id, bytes)),
    mount: (Component, props) => mount(world, Component, props),
    pointer: (x, y, state = {}) => glue.og_ui_preview_pointer(x, y, state.inside ?? true, state.pressed ?? false, state.released ?? false),
    wheel: (deltaX, deltaY) => glue.og_ui_preview_wheel(deltaX, deltaY),
    key: (code, m = {}) => glue.og_ui_preview_key(code, m.shift ?? false, m.ctrl ?? false, m.alt ?? false, m.meta ?? false),
    text: (text) => glue.og_ui_preview_text(text),
    frame(seconds) {
      const drawn = decodeWire<Result<void>>(glue.og_ui_preview_frame(seconds));
      // An empty batch asks for the frame's events; their handlers' writes are sent before it returns.
      const ui = sync();
      if (ui) {
        ui.flush();
        reported.push(...ui.errors.splice(0));
      }
      return drawn;
    },
    errors: () => reported.splice(0),
  };
}
