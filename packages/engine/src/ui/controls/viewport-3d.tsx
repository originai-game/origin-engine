import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, createEffect, createSignal, t, untrack, useClock, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { InputGlyph } from "./input-glyph";
import "./viewport-3d.en.strings.ts";

export interface Viewport3DHotspot {
  id: string;
  label: string;
  x: number;
  y: number;
  active?: boolean | undefined;
}

export interface Viewport3DLightingPreset {
  id: string;
  label: string;
  icon?: string | undefined;
}

export interface Viewport3DOrbitState {
  yaw: number;
  pitch: number;
  zoom: number;
  deltaYaw: number;
  deltaPitch: number;
}

export interface Viewport3DProps {
  texture?: Texture | 0 | undefined;
  yaw?: number | undefined;
  pitch?: number | undefined;
  zoom?: number | undefined;
  minPitch?: number | undefined;
  maxPitch?: number | undefined;
  minZoom?: number | undefined;
  maxZoom?: number | undefined;
  sensitivity?: number | undefined;
  autoRotate?: number | undefined;
  onOrbit?: ((state: Viewport3DOrbitState, event?: UiEvent) => void) | undefined;
  onZoom?: ((zoom: number, event?: UiEvent) => void) | undefined;
  onReset?: ((event?: UiEvent) => void) | undefined;
  onResize?: ((size: { width: number; height: number }, event: UiEvent) => void) | undefined;
  stick?: readonly [number, number] | undefined;
  pan?: readonly [number, number] | undefined;
  onPan?: ((pan: { x: number; y: number }, event?: UiEvent) => void) | undefined;
  lightingPresets?: ReadonlyArray<Viewport3DLightingPreset> | undefined;
  lightingPreset?: string | undefined;
  onLightingPreset?: ((id: string, event: UiEvent) => void) | undefined;
  hotspots?: ReadonlyArray<Viewport3DHotspot> | undefined;
  onHotspot?: ((id: string, event: UiEvent) => void) | undefined;
  vignette?: boolean | undefined;
  hint?: string | false | undefined;
  rotateAction?: string | undefined;
  placeholderIcon?: string | undefined;
  placeholderLabel?: string | undefined;
  overlay?: UiChild | (() => UiChild) | undefined;
  label?: string | undefined;
  class?: string | undefined;
}

const wrapYaw = (deg: number) => ((deg % 360) + 360) % 360;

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
  const renderOverlay = () => (typeof props.overlay === "function" ? props.overlay() : props.overlay);
  const showHint = () => props.hint !== false;
  const hintLabel = () => (typeof props.hint === "string" ? props.hint : t("control.viewport3d.dragToRotate"));

  return (
    <View
      role="group"
      label={props.label ?? t("control.viewport3d.label")}
      tabIndex={0}
      keys="ArrowLeft ArrowRight ArrowUp ArrowDown Equal Minus NumpadAdd NumpadSubtract KeyR KeyW KeyA KeyS KeyD"
      data-dragging={dragging() || undefined}
      class={`relative overflow-hidden rounded-lg bg-zinc-950/90 border border-white/10 focus-visible:outline-2 focus-visible:outline-amber-400/80 select-none ${props.class ?? "w-[420px] h-[360px]"}`}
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
              <View class={`size-1.5 rounded-full ${h().active ? "bg-zinc-950" : "bg-amber-400 animate-pulse"}`} />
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

      <Show when={props.overlay !== undefined}>
        <View class="absolute inset-0 pointer-events-none p-4 flex-col justify-between">
          {renderOverlay()}
        </View>
      </Show>

      <Show when={showHint()}>
        <View class="absolute bottom-3 start-1/2 -translate-x-1/2 flex-row items-center gap-1.5 px-2.5 py-1 rounded-full bg-black/70 border border-white/10 pointer-events-none">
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
