import type { Texture } from "@origingame/engine";
import { For, Image, Line, Show, Text, View, packClass, t, useHudSlot, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./minimap-view.en.strings.ts";

/** Internal map coordinates are fractions of the displayed region, x right and y down, never logical UI offsets. */
export interface MapGlyph {
  id: string;
  x: number;
  y: number;
  kind?: string | undefined;
  label?: string | undefined;
  pinned?: boolean | undefined;
  elevation?: string | undefined;
  base?: boolean | undefined;
  heading?: number | undefined;
  color?: string | undefined;
  class?: string | undefined;
}

export interface MapRendererProps {
  class?: string | undefined;
  /** A fixed width in px over the slot's size role, compact or not (a game's own minimap size). */
  width?: number | undefined;
  slot?: string | undefined;
  label: string;
  texture?: Texture | 0 | undefined;
  /** Texture crop; markers are already projected into this region by the semantic adapter. */
  region?: { x: number; y: number; width: number; height: number } | undefined;
  markers?: readonly MapGlyph[] | undefined;
  round?: boolean | undefined;
  /** Rotation of the map and its markers, degrees clockwise. */
  rotation?: number | undefined;
  /** Pin along a circle even for a rotating square map. */
  circularPins?: boolean | undefined;
  /** Drop unpinned marker centres outside the glass, and inset near-rim centres. */
  clipOutside?: boolean | undefined;
  insetMarkers?: boolean | undefined;
  rim?: number | undefined;
  grid?: number | undefined;
  radar?: boolean | undefined;
  bezel?: boolean | undefined;
  cone?: boolean | undefined;
  playerHeading?: number | undefined;
  north?: string | undefined;
  caption?: string | undefined;
  detail?: string | undefined;
  detailLabel?: string | undefined;
  viewport?: { x: number; y: number; width: number; height: number } | undefined;
  pickLabel?: string | undefined;
  onPick?: ((e: UiEvent) => void) | undefined;
  /** Racing paths remain in their author-supplied 260 by 220 coordinate box. */
  track?: { path: string; driven: string } | undefined;
}

// M/L/C/Z are the racing map's absolute path contract, including lowercase aliases.
function pathPoints(d: string): { points: number[]; closed: boolean } {
  const toks = d.match(/[MLCZmlcz]|-?\d*\.?\d+(?:e[-+]?\d+)?/g) ?? [];
  const points: number[] = [];
  const push = (x: number, y: number) => points.push(Math.round(x * 1000) / 1000, Math.round(y * 1000) / 1000);
  let i = 0, cmd = "", cx = 0, cy = 0, sx = 0, sy = 0;
  let closed = false;
  while (i < toks.length) {
    const tok = toks[i]!;
    if (/[a-zA-Z]/.test(tok)) {
      if (cmd.toUpperCase() === "Z") { closed = true; push(sx, sy); }
      cmd = tok.toUpperCase(); i++; continue;
    }
    const n = () => Number(toks[i++]);
    if (cmd === "M") {
      cx = n(); cy = n(); sx = cx; sy = cy; push(cx, cy); cmd = "L";
    } else if (cmd === "L") {
      cx = n(); cy = n(); push(cx, cy);
    } else if (cmd === "C") {
      const x1 = n(), y1 = n(), x2 = n(), y2 = n(), x3 = n(), y3 = n();
      for (let k = 1; k <= 16; k++) {
        const u = k / 16, w = 1 - u;
        push(w * w * w * cx + 3 * w * w * u * x1 + 3 * w * u * u * x2 + u * u * u * x3,
          w * w * w * cy + 3 * w * w * u * y1 + 3 * w * u * u * y2 + u * u * u * y3);
      }
      cx = x3; cy = y3;
    } else { i++; }
  }
  if (cmd === "Z") { closed = true; push(sx, sy); }
  return { points, closed };
}

function MapMarker(props: { marker: MapGlyph; round: boolean; rim: number; clipOutside?: boolean | undefined; insetMarkers?: boolean | undefined; class?: string }) {
  const m = () => props.marker;
  const raw = () => ({ x: m().x - 0.5, y: m().y - 0.5 });
  const distance = () => props.round ? Math.hypot(raw().x, raw().y) : Math.max(Math.abs(raw().x), Math.abs(raw().y));
  const edge = () => m().pinned === true && distance() > props.rim;
  const at = () => {
    const p = raw();
    const k = (m().pinned || props.insetMarkers) && distance() > props.rim ? props.rim / distance() : 1;
    return { x: 0.5 + p.x * k, y: 0.5 + p.y * k };
  };
  const bearing = () => Math.atan2(raw().x, -raw().y) * 180 / Math.PI;
  return (
    <Show when={!props.clipOutside || m().pinned || distance() <= 0.5}>
    <View class={`absolute -translate-x-1/2 -translate-y-1/2 pointer-events-none data-edge:opacity-soft ${props.class ?? ""}`}
      style={{ left: `${at().x * 100}%`, top: `${at().y * 100}%` }} data-edge={edge()} role="image" label={m().label}>
      <View
        class={`relative size-dot rounded-full bg-fg ring-regular ring-well data-ally:bg-ally-ink data-own:bg-hud-accent data-foe:rounded-none data-foe:rotate-45 data-foe:bg-danger data-foe:shadow-glow-sm data-foe:shadow-foe data-boss:size-icon-xxs data-boss:rounded-none data-boss:rotate-45 data-boss:bg-danger data-objective:size-icon-xxs data-objective:rounded-none data-objective:rotate-45 data-objective:bg-gold data-loot:rounded-none data-loot:bg-epic data-poi:bg-ally-ink data-neutral:rounded-none data-neutral:rotate-45 data-neutral:bg-gold data-base:size-dot-lg data-base:rounded-control data-player:size-icon-xxs data-player:bg-hud-accent data-player:border-regular data-player:border-accent data-ping:size-icon-sm data-ping:bg-transparent data-ping:inset-ring-regular data-ping:inset-ring-warn data-ping:animate-ping data-alert:size-icon-sm data-alert:bg-transparent data-alert:inset-ring-regular data-alert:inset-ring-foe data-alert:animate-ping data-car:size-icon-xxs data-car:bg-sheen data-arrow:size-0 data-arrow:rounded-none data-arrow:bg-transparent data-arrow:ring-0 data-arrow:border-x-pointer-side data-arrow:border-b-pointer data-arrow:border-x-transparent data-arrow:border-b-fg data-start:w-icon-xxs data-start:h-dot-xs data-start:rounded-none data-start:ring-0 ${packClass("Map", "marker")} ${m().class ?? ""}`}
        style={{ backgroundColor: m().color || undefined, transform: m().heading === undefined ? undefined : `rotate(${m().heading}deg)` }}
        data-ally={m().kind === "ally"} data-own={m().kind === "own"} data-foe={m().kind === "foe" || m().kind === "enemy"}
        data-boss={m().kind === "boss"} data-objective={m().kind === "objective"} data-loot={m().kind === "loot"}
        data-poi={m().kind === "poi"} data-neutral={m().kind === "neutral"} data-base={m().base}
        data-player={m().kind === "player"} data-ping={m().kind === "ping"} data-alert={m().kind === "alert"}
        data-car={m().kind === "car"} data-arrow={m().kind === "arrow"} data-start={m().kind === "start"} />
      <Show when={edge()}>
        <View class="absolute inset-0" style={{ transform: `rotate(${bearing()}deg)` }}>
          <View class="absolute left-1/2 -top-xs w-indicator h-dot-xs -translate-x-1/2 rounded-capsule bg-fg" />
        </View>
      </Show>
      <Show when={m().elevation === "above" || m().elevation === "below"}>
        <View class="absolute -end-xs -top-xs w-dot-lg h-dot">
          <Line class="size-full stroke-fg stroke-[1.5]" viewBox={[8, 7]}
            points={m().elevation === "above" ? [1, 5, 4, 2, 7, 5] : [1, 2, 4, 5, 7, 2]}
            label={t(m().elevation === "above" ? "component.minimap-view.above" : "component.minimap-view.below")} />
        </View>
      </Show>
    </View>
    </Show>
  );
}

/** The single map surface: crop, projection, pinning, paths, overlays and hit target. Semantic adapters supply facts only. */
export function MapRenderer(props: MapRendererProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot(() => props.slot ?? "minimap");
  const slot = dock ?? fallback;
  const region = () => props.region ?? { x: 0, y: 0, width: 1, height: 1 };
  const track = () => pathPoints(props.track?.path ?? "");
  const driven = () => pathPoints(props.track?.driven ?? "");
  return (
    <View class={`@container/map @Layout.content flex-col items-center gap-y-1 w-minimap max-w-full text-fg data-compact:w-minimap-compact ${packClass("Map", "root")} ${props.class ?? ""}`}
      style={{ width: props.width === undefined ? undefined : `${props.width}px` }}
      role={props.label ? "group" : undefined} label={props.label || undefined} data-compact={slot().compact}>
      <View class={`relative w-full ${props.track ? "aspect-13/11" : "aspect-square"} ${props.bezel ? "p-1.25 bg-conic from-rim-strong via-rim-soft to-rim-strong shadow-float" : ""} ${props.round ? "rounded-full" : "rounded-card"} ${packClass("Map", "frame")}`}>
        <View class={`relative size-full ${props.round ? "rounded-full" : "rounded-card"} ${props.track ? "" : "overflow-hidden bg-tile shadow-minimap"}`}>
          <View class="absolute inset-0 pointer-events-none" style={{ transform: props.rotation ? `rotate(${props.rotation}deg)` : undefined }}>
            <Show when={(props.texture ?? 0) > 0} fallback={
              <For each={Array.from({ length: props.grid ?? 0 }, (_, k) => (k + 1) / ((props.grid ?? 0) + 1))} key={(p) => p}>
                {(p) => <>
                  <View class="absolute top-0 bottom-0 w-line bg-rim" style={{ left: `${p() * 100}%` }} />
                  <View class="absolute left-0 right-0 h-line bg-rim" style={{ top: `${p() * 100}%` }} />
                </>}
              </For>
            }>
              <Image class="absolute" src={props.texture ?? 0} style={{
                width: `${100 / region().width}%`, height: `${100 / region().height}%`,
                left: `${-region().x / region().width * 100}%`, top: `${-region().y / region().height * 100}%`,
              }} />
            </Show>
            <Show when={props.track?.path}>
              <Line class="absolute inset-0 size-full stroke-well stroke-14" points={track().points} closed={track().closed} viewBox={[260, 220]} fit="fill" />
              <Line class="absolute inset-0 size-full stroke-rim-strong stroke-4" points={track().points} closed={track().closed} viewBox={[260, 220]} fit="fill" />
            </Show>
            <Show when={props.track?.driven}>
              <Line class="absolute inset-0 size-full stroke-hud-accent stroke-4" points={driven().points} viewBox={[260, 220]} fit="fill" />
            </Show>
            <For each={props.markers ?? []} key={(m) => m.id}>
              {(m) => <MapMarker marker={m()} round={props.round === true || props.circularPins === true} rim={props.rim ?? 0.44} clipOutside={props.clipOutside} insetMarkers={props.insetMarkers} />}
            </For>
            <Show when={props.viewport}>
              <View class={`absolute pointer-events-none ${packClass("StrategyMinimap", "viewport")}`}
                style={{ left: `${(props.viewport?.x ?? 0) * 100}%`, top: `${(props.viewport?.y ?? 0) * 100}%`, width: `${(props.viewport?.width ?? 0) * 100}%`, height: `${(props.viewport?.height ?? 0) * 100}%` }} />
            </Show>
          </View>
          <Show when={props.radar}>
            <View class="absolute inset-0 pointer-events-none -bg-conic-32 from-sheen to-transparent to-18% mask-[radial-gradient(circle,black_48%,transparent_49%)]" />
            <View class="absolute left-1/2 top-1/2 size-9/20 -translate-x-1/2 -translate-y-1/2 rounded-full border border-rim pointer-events-none" />
            <View class="absolute left-1/2 top-1/2 size-23/25 -translate-x-1/2 -translate-y-1/2 rounded-full border border-rim pointer-events-none" />
          </Show>
          <Show when={props.cone}>
            <View class="absolute left-1/2 top-1/2 w-2/5 h-4/5 pointer-events-none -bg-conic-30 from-hud-accent to-transparent to-17%"
              style={{ transform: `translate(-50%, -50%) rotate(${props.playerHeading ?? 0}deg)` }} />
          </Show>
          <Show when={props.playerHeading !== undefined}>
            <View class="absolute left-1/2 top-1/2 size-minimap-player pointer-events-none" style={{ transform: `translate(-50%, -50%) rotate(${props.playerHeading ?? 0}deg)` }}>
              <Line class="size-full stroke-fg stroke-[1.5]" points={[8, 0, 15, 16, 8, 12, 1, 16]} viewBox={[16, 16]} fit="fill" closed />
            </View>
          </Show>
          <Show when={props.radar || props.bezel}>
            <View class="absolute inset-0 pointer-events-none rounded-full bg-radial from-transparent from-50% to-shade-deep to-72%" />
            <View class="absolute inset-0 pointer-events-none bg-linear-to-b from-sheen to-transparent to-30% inset-ring-hairline inset-ring-border" />
          </Show>
          <Show when={props.onPick}>
            <Button variant="ghost" label={props.pickLabel ?? props.label} onPress={props.onPick} class={`absolute inset-0 size-full ${packClass("Map", "hit")}`} />
          </Show>
        </View>
        <Show when={props.north}>
          <View class="absolute inset-0 pointer-events-none" style={{ transform: props.rotation ? `rotate(${props.rotation}deg)` : undefined }}>
            <Text class={`absolute top-0 left-1/2 -translate-x-1/2 text-xs font-bold whitespace-nowrap data-bezel:rounded-full data-bezel:bg-foe data-bezel:text-foe-fg data-bezel:ring-regular data-bezel:ring-key-fg ${packClass("Chip", "frame")} ${packClass("Map", "north")}`}
              data-bezel={props.bezel}
              style={{ transform: `translateX(-50%) rotate(${-(props.rotation ?? 0)}deg)` }}>{props.north}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.caption || props.detail}>
        <View class="flex-row flex-wrap items-center justify-center gap-1 max-w-full @Layout.text">
          <Show when={props.caption}><Text class={`@Layout.text text-caption @sm/map:text-reading font-semibold whitespace-nowrap truncate ${packClass("Plate", "frame", "tag")} ${packClass("Map", "caption")}`}>{props.caption}</Text></Show>
          <Show when={props.detail}><Text class={`@Layout.content max-w-1/2 text-xs font-bold tabular-nums whitespace-nowrap truncate ${packClass("Chip", "frame")}`} label={props.detailLabel}>{props.detail}</Text></Show>
        </View>
      </Show>
    </View>
  );
}
