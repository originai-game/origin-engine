import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, createEffect, createSignal, packClass, t, untrack, useClock, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { IconButton } from "./icon-button";
import { InputGlyph } from "./input-glyph";
import "./viewport-3d.en.strings.ts";

export interface Viewport3DHotspot {
  /** Stable key passed to `onHotspot`. */
  id: string;
  /** Short callout label shown on the pin. */
  label: string;
  /** Normalized horizontal position across the viewport (0..1). */
  x: number;
  /** Normalized vertical position across the viewport (0..1). */
  y: number;
  /** Highlighted / inspected state. */
  active?: boolean | undefined;
}

export interface Viewport3DLightingPreset {
  /** Stable preset id passed to `onLightingPreset`. */
  id: string;
  /** Short preset label (e.g. "Studio", "Dusk", "Forge"). */
  label: string;
  /** Optional icon name. */
  icon?: string | undefined;
}

export interface Viewport3DOrbitState {
  /** The horizontal orbit angle now, in degrees, wrapped to 0..360. */
  yaw: number;
  /** The vertical pitch now, in degrees, held within `minPitch` and `maxPitch`. */
  pitch: number;
  /** The zoom factor now (1 is the default framing), held within `minZoom` and `maxZoom`. */
  zoom: number;
  /** The yaw this change asked for, in degrees (0 for a zoom or a reset). */
  deltaYaw: number;
  /** The pitch this change asked for, in degrees, before the clamp (0 for a zoom or a reset). */
  deltaPitch: number;
}

export interface Viewport3DProps {
  /** Render-target texture from `og.render.renderTarget` (`0` or omitted renders a studio pedestal placeholder). */
  texture?: Texture | 0 | undefined;
  /** Controlled horizontal orbit angle in degrees (uncontrolled internal state when omitted). */
  yaw?: number | undefined;
  /** Controlled vertical pitch angle in degrees (default `12`). */
  pitch?: number | undefined;
  /** Controlled zoom factor (default `1`). */
  zoom?: number | undefined;
  /** The lower pitch clamp bound in degrees (default `-35`; with `maxPitch`, `-35` to `55`). */
  minPitch?: number | undefined;
  /** The upper pitch clamp bound in degrees (default `55`). */
  maxPitch?: number | undefined;
  /** The lower zoom clamp bound, a factor (default `0.6`; with `maxZoom`, `0.6` to `2.2`). */
  minZoom?: number | undefined;
  /** The upper zoom clamp bound, a factor (default `2.2`). */
  maxZoom?: number | undefined;
  /** Pointer drag sensitivity in degrees per CSS px (default `0.45`). */
  sensitivity?: number | undefined;
  /** Optional idle turntable spin speed in degrees/sec on the deterministic world clock (pauses while dragging); 0 or absent: no spin, negative spins the other way. */
  autoRotate?: number | undefined;
  /** Fires whenever pointer drag, keyboard arrows (Left/Right 12°, Up/Down 8°), the `rotate` action (24°), `+`/`-`, pinch, wheel, a reset, or autoRotate updates the orbit: the new state, and the event when there was one. The game turns its render target's camera by it. */
  onOrbit?: ((state: Viewport3DOrbitState, event?: UiEvent) => void) | undefined;
  /** Fires when wheel, pinch or `+`/`-` changes zoom: the new factor, clamped, and the event. */
  onZoom?: ((zoom: number, event?: UiEvent) => void) | undefined;
  /** Fires when the reset camera button (shown once the view has moved) or `R` key resets the turntable to yaw 0, pitch 12, zoom 1; with the event. */
  onReset?: ((event?: UiEvent) => void) | undefined;
  /** Fires whenever the viewport's layout box changes size so the game can match its `renderTarget` resolution. */
  onResize?: ((size: { width: number; height: number }, event: UiEvent) => void) | undefined;
  /** Live gamepad right-stick vector `[x, y]` (-1..1) for smooth continuous camera orbiting. */
  stick?: readonly [number, number] | undefined;
  /** Controlled 2D camera pan offset `[x, y]` (normalized or world units chosen by the game). */
  pan?: readonly [number, number] | undefined;
  /** Fires when camera pan changes (reset sets `{ x: 0, y: 0 }`). */
  onPan?: ((pan: { x: number; y: number }, event?: UiEvent) => void) | undefined;
  /** Optional studio lighting presets shown as quick-switch pills in the top-start corner. */
  lightingPresets?: ReadonlyArray<Viewport3DLightingPreset> | undefined;
  /** Currently active lighting preset id. */
  lightingPreset?: string | undefined;
  /** Fires when the player selects a lighting preset. */
  onLightingPreset?: ((id: string, event: UiEvent) => void) | undefined;
  /** Optional interactive callout hotspots projected onto the viewport (`0..1` coordinates). */
  hotspots?: ReadonlyArray<Viewport3DHotspot> | undefined;
  /** Fires when the player presses a hotspot pin. */
  onHotspot?: ((id: string, event: UiEvent) => void) | undefined;
  /** Draw a studio vignette & floor pedestal halo around the stage (default `true`). */
  vignette?: boolean | undefined;
  /** Bottom turntable hint label (`false` hides the hint pill; default `"Drag to rotate"`). */
  hint?: string | false | undefined;
  /** Optional input action glyph shown beside the turntable hint (e.g. `"rotate"`). */
  rotateAction?: string | undefined;
  /** Placeholder atlas icon shown on the pedestal when `texture` is `0`/omitted (default `"person"`). */
  placeholderIcon?: string | undefined;
  /** Optional caption shown beneath the placeholder icon when no texture is bound. */
  placeholderLabel?: string | undefined;
  /** Optional foreground HUD overlay (character nameplate, skin selector, rarity badge). */
  overlay?: UiChild | (() => UiChild) | undefined;
  /** Accessible label for the turntable viewport (default "3D model turntable", in the player's language). */
  label?: string | undefined;
  /** Classes after its own, replacing its default size `w-pane-sm h-6xl`. */
  class?: string | undefined;
}

const wrapYaw = (deg: number) => ((deg % 360) + 360) % 360;

/**
 * Lets the player turn and zoom a 3D preview (a character, a skin, a weapon) by dragging, pinching or the keys, given the rendered texture; reports yaw, pitch and zoom.
 * Drop-in 3D turntable preview control displaying an `og.render.renderTarget`
 * `Texture` with pointer drag orbit, wheel/pinch zoom, keyboard/gamepad rotation,
 * studio vignette framing, and turntable affordance hints.
 *
 * Also known as: turntable, model viewer, character preview, 3d preview, inspect view, orbit viewer, skin preview.
 */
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
    const yaw = 0;
    const pitch = 12;
    const zoom = 1;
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
      class={`relative overflow-hidden focus-visible:@Focus.ring select-none ${packClass("Viewport3D", "frame")} ${props.class ?? "w-pane-sm h-6xl"}`}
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
      onPointerDown={(e) => {
        dragging.set(true);
        lastDrag = { x: e.x, y: e.y };
      }}
      onPointerMove={(e) => {
        if (!dragging() || !lastDrag) return;
        const dx = e.x - lastDrag.x;
        const dy = e.y - lastDrag.y;
        lastDrag = { x: e.x, y: e.y };
        applyOrbit(dx * sensitivity(), -dy * sensitivity() * 0.7, undefined, e);
      }}
      onPointerUp={() => {
        dragging.set(false);
        lastDrag = null;
      }}
      onBlur={() => {
        dragging.set(false);
        lastDrag = null;
        pinchStartZoom = null;
      }}
      onWheel={(e) => {
        const next = clampZoom(currentZoom() * Math.exp(-e.y * 0.0012));
        applyOrbit(0, 0, next, e);
      }}
      onPinch={(e) => {
        if (e.key === "start") {
          dragging.set(false);
          lastDrag = null;
          pinchStartZoom = currentZoom();
        } else if (e.key === "move" && pinchStartZoom !== null) {
          const scale = Number(e.value);
          if (Number.isFinite(scale) && scale > 0) {
            applyOrbit(0, 0, clampZoom(pinchStartZoom * scale), e);
          }
        } else {
          pinchStartZoom = null;
        }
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
      onAction={{
        rotate: (e) => applyOrbit(24, 0, undefined, e),
      }}
    >
      <Show
        when={props.texture && props.texture !== 0}
        fallback={
          <View class="absolute inset-0 flex-col items-center justify-center gap-sm pointer-events-none">
            <View class="relative flex items-center justify-center size-xxl rounded-capsule bg-stage-raised/70 inset-ring-hairline inset-ring-stage-border shadow-float">
              <Icon name={props.placeholderIcon ?? "person"} class="size-icon-display text-stage-fg/80" />
            </View>
            <View class="w-3xl h-meter-lg rounded-capsule bg-accent/20 inset-ring-hairline inset-ring-accent/40" />
            <Show when={props.placeholderLabel}>
              <Text class="text-sm font-semibold text-stage-muted">
                {props.placeholderLabel}
              </Text>
            </Show>
          </View>
        }
      >
        <Image src={props.texture} class="absolute inset-0 size-full pointer-events-none" />
      </Show>

      <Show when={props.vignette !== false}>
        <View class="absolute inset-x-0 top-0 h-xl bg-linear-to-b from-stage/75 to-transparent pointer-events-none" />
        <View class="absolute inset-x-0 bottom-0 h-xxl bg-linear-to-t from-stage/85 to-transparent pointer-events-none" />
      </Show>

      <Show when={(props.hotspots ?? []).length > 0}>
        <For each={props.hotspots ?? []} key={(h) => h.id}>
          {(h) => (
            <Button
              variant={h().active ? "primary" : "neutral"}
              size="sm"
              class="absolute -translate-x-1/2 -translate-y-1/2 min-h-0 px-2 py-0.5 rounded-capsule gap-1 shadow-float"
              style={{ left: `${Math.min(Math.max(h().x, 0.05), 0.95) * 100}%`, top: `${Math.min(Math.max(h().y, 0.05), 0.95) * 100}%` }}
              onPress={(e) => props.onHotspot?.(h().id, e)}
            >
              <View class={`size-2 rounded-capsule ${h().active ? "bg-accent-fg" : "bg-accent animate-pulse"}`} />
              <Text class="text-xs font-semibold whitespace-nowrap">{h().label}</Text>
            </Button>
          )}
        </For>
      </Show>

      <Show when={(props.lightingPresets ?? []).length > 0}>
        <View class="absolute top-sm start-sm flex-row items-center gap-xxs">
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
        <View class="absolute top-sm end-sm">
          <IconButton
            variant="ghost-muted"
            size="sm"
            icon="refresh"
            label={t("control.viewport3d.resetCamera")}
            onPress={(e) => resetView(e)}
          />
        </View>
      </Show>

      <Show when={props.overlay !== undefined}>
        <View class="absolute inset-0 pointer-events-none p-md flex-col justify-between">
          {renderOverlay()}
        </View>
      </Show>

      <Show when={showHint()}>
        <View class={`absolute bottom-sm start-1/2 -translate-x-1/2 flex-row items-center gap-xs pointer-events-none ${packClass("Viewport3D", "hint")}`}>
          <Show when={props.rotateAction} fallback={<Icon name="refresh" class="size-icon-xs text-stage-muted" />}>
            <InputGlyph action={props.rotateAction} size="sm" />
          </Show>
          <Text class="text-sm font-semibold text-stage-fg whitespace-nowrap">
            {hintLabel()}
          </Text>
          <Text class="text-sm font-bold tabular-nums text-stage-fg whitespace-nowrap">
            {`${Math.round(wrapYaw(currentYaw())) % 360}°`}
          </Text>
        </View>
      </Show>
    </View>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<Viewport3DProps>> = {
  default: {
    placeholderIcon: "person",
    placeholderLabel: "Valkyrie Armor",
    class: "w-pane-sm h-6xl",
  },
  inspected: {
    yaw: 45,
    pitch: 18,
    zoom: 1.25,
    rotateAction: "rotate",
    placeholderIcon: "sword",
    placeholderLabel: "Sunfire Greatsword",
    overlay: () => (
      <View class="flex-col gap-xxs">
        <Text class="font-display text-base font-bold uppercase text-stage-legendary">Mythic Weapon</Text>
        <Text class="font-display text-lg font-bold text-stage-fg">Sunfire Greatsword</Text>
      </View>
    ),
    class: "w-pane-sm h-6xl",
  },
};
