import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, createEffect, createSignal, t, untrack, useClock, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { InputGlyph } from "./input-glyph";
import "./viewport-3d.en.strings.ts";

export interface Viewport3DHotspot {
  /** Stable agent/probe identifier (`agentId`). */
  id: string;
  /** Accessible label read by screen readers and probes. */
  label: string;
  /** Normalized horizontal position (`0..1`). */
  x: number;
  /** Normalized vertical position (`0..1`). */
  y: number;
  /** Whether this item is currently active. */
  active?: boolean | undefined;
}

export interface Viewport3DLightingPreset {
  /** Stable agent/probe identifier (`agentId`). */
  id: string;
  /** Accessible label read by screen readers and probes. */
  label: string;
  /** Icon name rendered for this preset. */
  icon?: string | undefined;
}

export interface Viewport3DOrbitState {
  /** Current camera yaw angle in radians. */
  yaw: number;
  /** Current camera pitch angle in radians. */
  pitch: number;
  /** Current camera zoom factor. */
  zoom: number;
  /** Incremental yaw change in radians. */
  deltaYaw: number;
  /** Incremental pitch change in radians. */
  deltaPitch: number;
}

export interface Viewport3DProps {
  /** Render-target texture handle displayed in the 3D viewport. */
  texture?: Texture | 0 | undefined;
  /** Current camera yaw angle in radians. */
  yaw?: number | undefined;
  /** Current camera pitch angle in radians. */
  pitch?: number | undefined;
  /** Current camera zoom factor. */
  zoom?: number | undefined;
  /** Minimum clamped camera pitch in radians. */
  minPitch?: number | undefined;
  /** Maximum clamped camera pitch in radians. */
  maxPitch?: number | undefined;
  /** Minimum clamped zoom factor. */
  minZoom?: number | undefined;
  /** Maximum clamped zoom factor. */
  maxZoom?: number | undefined;
  /** Pointer drag rotation sensitivity. */
  sensitivity?: number | undefined;
  /** Continuously orbits the preview when idle. */
  autoRotate?: number | undefined;
  /** Fired when the user orbits the viewport camera. */
  onOrbit?: ((state: Viewport3DOrbitState, event?: UiEvent) => void) | undefined;
  /** Fired when the user zooms the viewport camera. */
  onZoom?: ((zoom: number, event?: UiEvent) => void) | undefined;
  /** Fired when the user resets the viewport camera. */
  onReset?: ((event?: UiEvent) => void) | undefined;
  /** Fired when the viewport layout bounds change. */
  onResize?: ((size: { width: number; height: number }, event: UiEvent) => void) | undefined;
  /** Enables on-screen virtual stick orbiting on touch devices. */
  stick?: readonly [number, number] | undefined;
  /** Enables pointer panning in addition to orbiting. */
  pan?: readonly [number, number] | undefined;
  /** Fired when the user pans the viewport camera. */
  onPan?: ((pan: { x: number; y: number }, event?: UiEvent) => void) | undefined;
  /** Selectable lighting presets shown in the viewport toolbar. */
  lightingPresets?: ReadonlyArray<Viewport3DLightingPreset> | undefined;
  /** Active lighting preset identifier. */
  lightingPreset?: string | undefined;
  /** Fired when the user selects a lighting preset. */
  onLightingPreset?: ((id: string, event: UiEvent) => void) | undefined;
  /** Interactive 2D markers positioned over the 3D viewport. */
  hotspots?: ReadonlyArray<Viewport3DHotspot> | undefined;
  /** Fired when a viewport hotspot is activated. */
  onHotspot?: ((id: string, event: UiEvent) => void) | undefined;
  /** Renders a subtle dark edge vignette over the viewport. */
  vignette?: boolean | undefined;
  /** Interaction hint caption shown in the viewport corner. */
  hint?: string | false | undefined;
  /** Gamepad/input axis action used to orbit the viewport. */
  rotateAction?: string | undefined;
  /** Fallback icon name shown before a texture is ready. */
  placeholderIcon?: string | undefined;
  /** Fallback label shown before a texture is ready. */
  placeholderLabel?: string | undefined;
  /** Custom UI overlay rendered on top of the viewport. */
  overlay?: UiChild | (() => UiChild) | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

const wrapYaw = (deg: number) => ((deg % 360) + 360) % 360;

/** Interactive 3D preview viewport supporting orbit, zoom, pan, hotspots, and lighting presets. */
export function Viewport3D(props: Viewport3DProps): UiChild {
  const clock = useClock();
  const internalYaw = createSignal(props.yaw ?? 0);
  const internalPitch = createSignal(props.pitch ?? 12);
  const internalZoom = createSignal(props.zoom ?? 1);
  const internalPan = createSignal<{ x: number; y: number }>({ x: props.pan?.[0] ?? 0, y: props.pan?.[1] ?? 0 });
  const dragging = createSignal(false);

  let lastDrag: { x: number; y: number } | null = null;
  let pinchStartZoom: number | null = null;
  let lastSize: { width: number; height: number } | null = null;

  const minPitch = () => props.minPitch ?? -35;
  const maxPitch = () => props.maxPitch ?? 55;
  const minZoom = () => props.minZoom ?? 0.6;
  const maxZoom = () => props.maxZoom ?? 2.2;
  const sensitivity = () => props.sensitivity ?? 0.45;

  const currentYaw = () => (props.yaw !== undefined ? props.yaw : internalYaw());
  const currentPitch = () => (props.pitch !== undefined ? props.pitch : internalPitch());
  const currentZoom = () => (props.zoom !== undefined ? props.zoom : internalZoom());
  const currentPan = () => (props.pan !== undefined ? { x: props.pan[0], y: props.pan[1] } : internalPan());

  const clampPitch = (p: number) => Math.min(maxPitch(), Math.max(minPitch(), p));
  const clampZoom = (z: number) => Math.min(maxZoom(), Math.max(minZoom(), z));

  const applyOrbit = (dYaw: number, dPitch: number, nextZoom?: number, event?: UiEvent) => {
    const yaw = wrapYaw(untrack(currentYaw) + dYaw);
    const pitch = clampPitch(untrack(currentPitch) + dPitch);
    const zoom = nextZoom !== undefined ? clampZoom(nextZoom) : untrack(currentZoom);
    if (props.yaw === undefined) internalYaw.set(yaw);
    if (props.pitch === undefined) internalPitch.set(pitch);
    if (nextZoom !== undefined && props.zoom === undefined) internalZoom.set(zoom);
    if (nextZoom !== undefined) props.onZoom?.(zoom, event);
    props.onOrbit?.({ yaw, pitch, zoom, deltaYaw: dYaw, deltaPitch: dPitch }, event);
  };

  const applyPan = (dx: number, dy: number, event?: UiEvent) => {
    const cur = untrack(currentPan);
    const next = { x: cur.x + dx, y: cur.y + dy };
    if (props.pan === undefined) internalPan.set(next);
    props.onPan?.(next, event);
  };

  const resetView = (e?: UiEvent) => {
    const yaw = 0, pitch = 12, zoom = 1;
    if (props.yaw === undefined) internalYaw.set(yaw);
    if (props.pitch === undefined) internalPitch.set(pitch);
    if (props.zoom === undefined) internalZoom.set(zoom);
    if (props.pan === undefined) internalPan.set({ x: 0, y: 0 });
    props.onPan?.({ x: 0, y: 0 }, e);
    props.onReset?.(e);
    props.onOrbit?.({ yaw, pitch, zoom, deltaYaw: 0, deltaPitch: 0 }, e);
  };

  let lastAutoTick = -1;
  createEffect(() => {
    const st = props.stick;
    const stickActive = Boolean(st && Math.hypot(st[0], st[1]) > 0.15);
    const speed = props.autoRotate ?? 0;
    if (!stickActive && (!speed || !Number.isFinite(speed) || dragging())) {
      lastAutoTick = -1;
      return;
    }
    const c = clock();
    if (c.tick === lastAutoTick || c.dt <= 0) return;
    lastAutoTick = c.tick;
    if (stickActive && st) {
      untrack(() => applyOrbit(st[0] * 110 * c.dt, -st[1] * 65 * c.dt));
    } else if (speed && Number.isFinite(speed) && !dragging()) {
      untrack(() => applyOrbit(speed * c.dt, 0));
    }
  });

  const yawDeltaFromZero = (deg: number) => {
    const w = wrapYaw(deg);
    return Math.min(w, 360 - w);
  };
  const isDirty = () =>
    yawDeltaFromZero(currentYaw()) > 1
    || Math.abs(currentPitch() - 12) > 1
    || Math.abs(currentZoom() - 1) > 0.02
    || Math.abs(currentPan().x) > 0.01
    || Math.abs(currentPan().y) > 0.01;
  const hasOverlay = () => Object.prototype.hasOwnProperty.call(props, "overlay") && (typeof props.overlay === "function" || props.overlay !== undefined);
  const renderOverlay = () => {
    const o = props.overlay;
    return typeof o === "function" ? o() : o;
  };
  const showHint = () => props.hint !== false;
  const hintLabel = () => (typeof props.hint === "string" ? props.hint : t("control.viewport3d.dragToRotate"));

  return (
    <View
      role="group"
      label={props.label ?? t("control.viewport3d.label")}
      tabIndex={0}
      keys="ArrowLeft ArrowRight ArrowUp ArrowDown Equal Minus NumpadAdd NumpadSubtract KeyR KeyW KeyA KeyS KeyD"
      data-dragging={dragging() || undefined}
      class={`relative overflow-hidden rounded-lg bg-zinc-950/90 border border-white/15 surface-rim shadow-panel focus-visible:outline-2 focus-visible:outline-white/75 select-none ${props.class ?? "w-[420px] h-[360px]"}`}
      onLayout={(e) => {
        const b = e.bounds;
        if (!b || b.width <= 0 || b.height <= 0) return;
        const w = Math.round(b.width);
        const h = Math.round(b.height);
        if (!lastSize || lastSize.width !== w || lastSize.height !== h) {
          lastSize = { width: w, height: h };
          props.onResize?.({ width: w, height: h }, e);
        }
      }}
      onPointerDown={(e) => { dragging.set(true); lastDrag = { x: e.x, y: e.y }; }}
      onPointerMove={(e) => {
        if (!dragging() || !lastDrag) return;
        const dx = e.x - lastDrag.x;
        const dy = e.y - lastDrag.y;
        lastDrag = { x: e.x, y: e.y };
        applyOrbit(dx * sensitivity(), -dy * sensitivity() * 0.7, undefined, e);
      }}
      onPointerUp={() => { dragging.set(false); lastDrag = null; }}
      onBlur={() => { dragging.set(false); lastDrag = null; pinchStartZoom = null; }}
      onWheel={(e) => { applyOrbit(0, 0, clampZoom(currentZoom() * Math.exp(-e.y * 0.0012)), e); }}
      onPinch={(e) => {
        if (e.key === "start") { dragging.set(false); lastDrag = null; pinchStartZoom = currentZoom(); }
        else if (e.key === "move" && pinchStartZoom !== null) {
          const scale = Number(e.value);
          if (Number.isFinite(scale) && scale > 0) applyOrbit(0, 0, clampZoom(pinchStartZoom * scale), e);
        } else { pinchStartZoom = null; }
      }}
      onKey={(e) => {
        if (e.key === "ArrowLeft") applyOrbit(-12, 0, undefined, e);
        else if (e.key === "ArrowRight") applyOrbit(12, 0, undefined, e);
        else if (e.key === "ArrowUp") applyOrbit(0, 8, undefined, e);
        else if (e.key === "ArrowDown") applyOrbit(0, -8, undefined, e);
        else if (e.key === "Equal" || e.key === "NumpadAdd") applyOrbit(0, 0, currentZoom() * 1.15, e);
        else if (e.key === "Minus" || e.key === "NumpadSubtract") applyOrbit(0, 0, currentZoom() / 1.15, e);
        else if (e.key === "KeyW") applyPan(0, 0.1, e);
        else if (e.key === "KeyS") applyPan(0, -0.1, e);
        else if (e.key === "KeyA") applyPan(-0.1, 0, e);
        else if (e.key === "KeyD") applyPan(0.1, 0, e);
        else if (e.key === "KeyR") resetView(e);
      }}
      onAction={{ rotate: (e) => applyOrbit(24, 0, undefined, e) }}
    >
      <Show
        when={props.texture && props.texture !== 0}
        fallback={
          <View class="absolute inset-0 flex-col items-center justify-center gap-3 pointer-events-none">
            <View class="relative flex items-center justify-center size-16 rounded-full bg-zinc-900/80 border border-white/10">
              <Icon name={props.placeholderIcon ?? "person"} class="size-8 text-zinc-400" />
            </View>
            <Show when={props.placeholderLabel}>
              <Text class="text-sm font-medium text-zinc-400">{props.placeholderLabel}</Text>
            </Show>
          </View>
        }
      >
        <Image src={props.texture} class="absolute inset-0 size-full pointer-events-none" />
      </Show>

      <Show when={props.vignette !== false}>
        <View class="absolute inset-x-0 top-0 h-14 bg-linear-to-b from-black/60 to-transparent pointer-events-none" />
        <View class="absolute inset-x-0 bottom-0 h-20 bg-linear-to-t from-black/75 to-transparent pointer-events-none" />
      </Show>

      <Show when={(props.hotspots ?? []).length > 0}>
        <For each={props.hotspots ?? []} key={(h) => h.id}>
          {(h) => (
            <Button
              variant={h().active ? "primary" : "neutral"}
              size="sm"
              class="absolute -translate-x-1/2 -translate-y-1/2 min-h-0 px-2 py-0.5 rounded-full gap-1"
              style={{ left: `${Math.min(Math.max(h().x, 0.05), 0.95) * 100}%`, top: `${Math.min(Math.max(h().y, 0.05), 0.95) * 100}%` }}
              onPress={(e) => props.onHotspot?.(h().id, e)}
            >
              <View class={`size-1.5 rounded-full ${h().active ? "bg-zinc-950" : "bg-white/85 animate-pulse"}`} />
              <Text class="text-xs font-semibold whitespace-nowrap">{h().label}</Text>
            </Button>
          )}
        </For>
      </Show>

      <Show when={(props.lightingPresets ?? []).length > 0}>
        <View class="absolute top-3 start-3 flex-row items-center gap-1">
          <For each={props.lightingPresets ?? []} key={(p) => p.id}>
            {(p) => (
              <Button
                variant={p().id === props.lightingPreset ? "primary" : "ghost-muted"}
                size="sm"
                pressed={p().id === props.lightingPreset}
                class="min-h-0 px-2 py-0.5 text-xs"
                leadingIcon={p().icon}
                onPress={(e) => props.onLightingPreset?.(p().id, e)}
              >
                <Text class="whitespace-nowrap">{p().label}</Text>
              </Button>
            )}
          </For>
        </View>
      </Show>

      <Show when={isDirty()}>
        <View class="absolute top-3 end-3">
          <Button variant="ghost-muted" size="sm" class="min-h-0 px-2 py-1" label={t("control.viewport3d.resetCamera")} onPress={(e) => resetView(e)}>
            <Icon name="refresh" class="size-4" />
          </Button>
        </View>
      </Show>

      <Show when={hasOverlay()}>
        <View class="absolute inset-0 pointer-events-none p-4 flex-col justify-between">
          {renderOverlay()}
        </View>
      </Show>

      <Show when={showHint()}>
        <View class="absolute bottom-3 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 flex-row items-center gap-1.5 px-2.5 py-1 rounded-full bg-black/70 border border-white/15 surface-rim pointer-events-none">
          <Show when={props.rotateAction} fallback={<Icon name="refresh" class="size-3.5 text-zinc-400" />}>
            <InputGlyph action={props.rotateAction} size="sm" />
          </Show>
          <Text class="text-xs font-medium text-zinc-200 whitespace-nowrap">{hintLabel()}</Text>
          <Text class="text-xs font-mono tabular-nums text-zinc-400 whitespace-nowrap">{`${Math.round(wrapYaw(currentYaw())) % 360}°`}</Text>
        </View>
      </Show>
    </View>
  );
}
