import type { Texture } from "@origingame/engine";
import { For, Image, Line, Show, Text, View, packClass, t, useHudSlot, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Pressable } from "../../controls/pressable";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./minimap-view.en.strings.ts";

/** Internal map coordinates are fractions of the displayed region, x right and y down, never logical UI offsets. */
export interface MapGlyph {
  /** Its key: a marker keeps its node while it stays in the list. */
  id: string;
  /** Across the displayed region, 0 (left) to 1; 0.5 is the centre. */
  x: number;
  /** Down the displayed region, 0 (top) to 1; 0.5 is the centre. */
  y: number;
  /** ally, own, enemy (or foe), boss, objective, loot, poi, neutral, player, ping, alert, car, arrow or start: its glyph's shape, size and colour; empty or another word is a plain dot. */
  kind?: string | undefined;
  /** Its accessible name. */
  label?: string | undefined;
  /** Beyond the rim it stays on the rim with a bearing tick, and is never dropped by clipOutside. Default false. */
  pinned?: boolean | undefined;
  /** above or below draws an elevation chevron beside it; any other value none. */
  elevation?: string | undefined;
  /** A base: a larger dot. Default false. */
  base?: boolean | undefined;
  /** Rotation of its glyph, degrees clockwise; omitted: unrotated. */
  heading?: number | undefined;
  /** A CSS colour filling its glyph over the pack's; empty: the pack's. */
  color?: string | undefined;
  /** Classes on its glyph. */
  class?: string | undefined;
}

export interface MapRendererProps {
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
  /** A fixed width in px over the slot's size role, compact or not (a game's own minimap size). */
  width?: number | undefined;
  /** The HUD slot whose compact state it follows. Default "minimap". */
  slot?: string | undefined;
  /** The map's accessible name, also the press target's when pickLabel is empty; empty: not a named group. */
  label: string;
  /** The map picture; 0 or omitted draws a grid instead (none on a track). */
  texture?: Texture | 0 | undefined;
  /** Texture crop, fractions of the texture (x, y, width, height); markers are already projected into this region by the semantic adapter. Default the whole texture. */
  region?: { x: number; y: number; width: number; height: number } | undefined;
  /** Its markers, keyed rows positioned in the displayed region. Default none. */
  markers?: readonly MapGlyph[] | undefined;
  /** A round map; otherwise square. Default false. */
  round?: boolean | undefined;
  /** Rotation of the map and its markers, degrees clockwise. Default 0. */
  rotation?: number | undefined;
  /** Pin along a circle even for a rotating square map. Default false. */
  circularPins?: boolean | undefined;
  /** Drop unpinned marker centres outside the glass (more than half the map from its centre). Default false. */
  clipOutside?: boolean | undefined;
  /** Inset near-rim centres: unpinned markers beyond the rim are drawn on it, without a bearing tick. Default false. */
  insetMarkers?: boolean | undefined;
  /** How far from the centre pinned markers stand at most, a fraction of the map's size (0.5 is its edge). Default 0.44. */
  rim?: number | undefined;
  /** Grid lines each way when there is no texture, a count. Default 5. */
  grid?: number | undefined;
  /** A radar sweep and two range rings, with a vignette and glare. Default false. */
  radar?: boolean | undefined;
  /** A bezel round the glass, with a vignette and glare. Default false. */
  bezel?: boolean | undefined;
  /** A view cone from the centre, turned by playerHeading. Default false. */
  cone?: boolean | undefined;
  /** The player's arrow at the centre, degrees clockwise from up; omitted: no arrow. */
  playerHeading?: number | undefined;
  /** The north badge's text, turning with the map; empty: none. */
  north?: string | undefined;
  /** A zone tag under the map; empty: none. */
  caption?: string | undefined;
  /** A short chip beside the caption (a distance, a time); empty: none. */
  detail?: string | undefined;
  /** The detail chip's accessible name. */
  detailLabel?: string | undefined;
  /** The camera's view as a rectangle, fractions of the displayed region (x, y, width, height); omitted: none. */
  viewport?: { x: number; y: number; width: number; height: number } | undefined;
  /** The press target's accessible name; empty uses label. */
  pickLabel?: string | undefined;
  /** Fires when the player presses the map, with the press event and where it landed in the displayed region ({ x, y }, x right and y down, 0 to 1, the map's rotation undone, as markers are placed); a press from the keyboard or a pad lands at the centre. When omitted the map is not pressable. */
  onPick?: ((e: UiEvent, at: { x: number; y: number }) => void) | undefined;
  /** A racing track: `path` the course and `driven` the part already driven, as absolute M, L, C and Z paths. Racing paths remain in their author-supplied 260 by 220 coordinate box. */
  track?: { path: string; driven: string } | undefined;
  /** Optional fog-of-war mask texture (`mix-blend-multiply` over the displayed terrain region). */
  fogTexture?: Texture | 0 | undefined;
  /** Optional dynamic GPS / navigation polyline points in normalized displayed-region coordinates (`0..1`). */
  route?: ReadonlyArray<{ x: number; y: number }> | undefined;
  /** Optional map filter toggle chips rendered beneath the map caption. */
  filters?: ReadonlyArray<{ id: string; label: string; active: boolean }> | undefined;
  /** Fires when a map filter chip is toggled. */
  onToggleFilter?: ((e: UiEvent, id: string) => void) | undefined;
}

function clamp01(v: number): number {
  return Number.isFinite(v) ? Math.min(Math.max(v, 0), 1) : 0.5;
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
    <View class={`absolute -translate-x-1/2 -translate-y-1/2 pointer-events-none ${packClass("Map", "pin")} ${props.class ?? ""}`}
      style={{ left: `${at().x * 100}%`, top: `${at().y * 100}%` }} data-edge={edge()} role="image" label={m().label}>
      <Show when={m().kind === "ping" || m().kind === "alert"}>
        <View class="absolute -inset-1 rounded-capsule border-2 border-accent/80 animate-ping pointer-events-none" />
      </Show>
      <View
        class={`relative size-dot data-boss:size-icon-xxs data-objective:size-icon-xxs data-base:size-dot-lg data-player:size-icon-xxs data-ping:size-icon-sm data-alert:size-icon-sm data-car:size-icon-xxs data-arrow:size-0 data-start:w-icon-xxs data-start:h-dot-xs ${packClass("Map", "glyph")} ${m().class ?? ""}`}
        style={{ backgroundColor: m().color || undefined, transform: m().heading === undefined ? undefined : `rotate(${m().heading}deg)` }}
        data-ally={m().kind === "ally"} data-own={m().kind === "own"} data-foe={m().kind === "foe" || m().kind === "enemy"}
        data-boss={m().kind === "boss"} data-objective={m().kind === "objective"} data-loot={m().kind === "loot"}
        data-poi={m().kind === "poi"} data-neutral={m().kind === "neutral"} data-base={m().base}
        data-player={m().kind === "player"} data-ping={m().kind === "ping"} data-alert={m().kind === "alert"}
        data-car={m().kind === "car"} data-arrow={m().kind === "arrow"} data-start={m().kind === "start"} />
      <Show when={edge()}>
        <View class="absolute inset-0" style={{ transform: `rotate(${bearing()}deg)` }}>
          <View class={`absolute left-1/2 -top-xs w-indicator h-dot-xs -translate-x-1/2 ${packClass("Map", "bearing")}`} />
        </View>
      </Show>
      <Show when={m().elevation === "above" || m().elevation === "below"}>
        <View class="absolute -end-xs -top-xs w-dot-lg h-dot">
          <Line class={`size-full ${packClass("Map", "elevation")}`} viewBox={[8, 7]}
            points={m().elevation === "above" ? [1, 5, 4, 2, 7, 5] : [1, 2, 4, 5, 7, 2]}
            label={t(m().elevation === "above" ? "component.minimap-view.above" : "component.minimap-view.below")} />
        </View>
      </Show>
    </View>
    </Show>
  );
}

/**
 * Draws a map of the play area with markers on it, from a `texture` crop and
 * `markers` placed in it, with the player's arrow, a north letter and a zone name.
 * The single map surface: crop, projection, pinning, paths, overlays and hit
 * target. Semantic adapters supply facts only.
 *
 * Also known as: map, minimap, radar, world map, track map, map widget.
 */
export function MapRenderer(props: MapRendererProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot(() => props.slot ?? "minimap");
  const slot = dock ?? fallback;
  const region = () => props.region ?? { x: 0, y: 0, width: 1, height: 1 };
  const track = () => pathPoints(props.track?.path ?? "");
  const driven = () => pathPoints(props.track?.driven ?? "");
  // The press target's box on the surface at the last pointer down; a press with none came from the keyboard or a pad.
  let pressBox: UiEvent["bounds"] = null;
  const pick = (e: UiEvent) => {
    const box = pressBox;
    pressBox = null;
    const dx = box && box.width > 0 ? (e.x - box.x) / box.width - 0.5 : 0;
    const dy = box && box.height > 0 ? (e.y - box.y) / box.height - 0.5 : 0;
    const a = ((props.rotation ?? 0) * Math.PI) / 180;
    props.onPick?.(e, { x: clamp01(0.5 + dx * Math.cos(a) + dy * Math.sin(a)), y: clamp01(0.5 - dx * Math.sin(a) + dy * Math.cos(a)) });
  };
  return (
    <View class={`@container/map @Layout.content flex-col items-center gap-y-1 w-minimap max-w-full data-compact:w-minimap-compact ${props.class ?? ""}`}
      style={{ width: props.width === undefined ? undefined : `${props.width}px` }}
      role={props.label ? "group" : undefined} label={props.label || undefined} data-compact={slot().compact}>
      <View class={`relative w-full ${props.track ? "aspect-13/11" : "aspect-square"} ${props.bezel ? packClass("Map", "bezel", props.round ? "round" : undefined) : ""} ${packClass("Map", "shape", props.round ? "round" : undefined)}`}>
        <View class={`relative size-full overflow-hidden ${packClass("Map", "glass")} ${packClass("Map", "shape", props.round ? "round" : undefined)}`}>
          <View class="absolute inset-0 pointer-events-none" style={{ transform: props.rotation ? `rotate(${props.rotation}deg)` : undefined }}>
            <Show when={(props.texture ?? 0) > 0} fallback={
              <Show when={!props.track}>
                <View class={`absolute inset-0 pointer-events-none ${packClass("Map", "ground")}`}>
                  <For each={Array.from({ length: props.grid ?? 5 }, (_, k) => (k + 1) / ((props.grid ?? 5) + 1))} key={(p) => p}>
                    {(p) => <>
                      <View class={`absolute top-0 bottom-0 w-line ${packClass("Map", "grid")}`} style={{ left: `${p() * 100}%` }} />
                      <View class={`absolute left-0 right-0 h-line ${packClass("Map", "grid")}`} style={{ top: `${p() * 100}%` }} />
                    </>}
                  </For>
                  <View class={`absolute top-0 bottom-0 left-1/2 -translate-x-1/2 w-line ${packClass("Map", "axis")}`} />
                  <View class={`absolute left-0 right-0 top-1/2 -translate-y-1/2 h-line ${packClass("Map", "axis")}`} />
                  <Show when={props.round}>
                    <View class={`absolute inset-1/4 pointer-events-none opacity-soft ${packClass("Map", "range")}`} />
                  </Show>
                </View>
              </Show>
            }>
              <Image class="absolute" src={props.texture ?? 0} style={{
                width: `${100 / region().width}%`, height: `${100 / region().height}%`,
                left: `${-region().x / region().width * 100}%`, top: `${-region().y / region().height * 100}%`,
              }} />
            </Show>
            <Show when={(props.fogTexture ?? 0) > 0}>
              <Image class="absolute mix-blend-multiply pointer-events-none" src={props.fogTexture ?? 0} style={{
                width: `${100 / region().width}%`, height: `${100 / region().height}%`,
                left: `${-region().x / region().width * 100}%`, top: `${-region().y / region().height * 100}%`,
              }} />
            </Show>
            <Show when={(props.route ?? []).length >= 2}>
              <Line
                class="absolute inset-0 size-full stroke-accent/90 stroke-2 pointer-events-none"
                points={(props.route ?? []).flatMap((pt) => [pt.x * 100, pt.y * 100])}
                viewBox={[100, 100]}
                fit="fill"
              />
            </Show>
            <Show when={props.track?.path}>
              <Line class={`absolute inset-0 size-full ${packClass("Map", "track-edge")}`} points={track().points} closed={track().closed} viewBox={[260, 220]} fit="fill" />
              <Line class={`absolute inset-0 size-full ${packClass("Map", "track")}`} points={track().points} closed={track().closed} viewBox={[260, 220]} fit="fill" />
            </Show>
            <Show when={props.track?.driven}>
              <Line class={`absolute inset-0 size-full ${packClass("Map", "driven")}`} points={driven().points} viewBox={[260, 220]} fit="fill" />
            </Show>
            <For each={props.markers ?? []} key={(m) => m.id}>
              {(m) => <MapMarker marker={m()} round={props.round === true || props.circularPins === true} rim={props.rim ?? 0.44} clipOutside={props.clipOutside} insetMarkers={props.insetMarkers} />}
            </For>
            <Show when={props.viewport}>
              <View class={`absolute pointer-events-none ${packClass("TacticalMap", "viewport")}`}
                style={{ left: `${(props.viewport?.x ?? 0) * 100}%`, top: `${(props.viewport?.y ?? 0) * 100}%`, width: `${(props.viewport?.width ?? 0) * 100}%`, height: `${(props.viewport?.height ?? 0) * 100}%` }} />
            </Show>
          </View>
          <Show when={props.radar}>
            <View class={`absolute inset-0 pointer-events-none ${packClass("Map", "sweep")} mask-[radial-gradient(circle,black_48%,transparent_49%)]`} />
            <View class={`absolute left-1/2 top-1/2 size-9/20 -translate-x-1/2 -translate-y-1/2 ${packClass("Map", "range")} pointer-events-none`} />
            <View class={`absolute left-1/2 top-1/2 size-23/25 -translate-x-1/2 -translate-y-1/2 ${packClass("Map", "range")} pointer-events-none`} />
          </Show>
          <Show when={props.cone}>
            <View class={`absolute inset-0 pointer-events-none ${packClass("Map", "cone")}`}
              style={{ transform: `rotate(${props.playerHeading ?? 0}deg)` }}>
              <View class={`absolute left-1/2 bottom-1/2 -translate-x-1/2 w-2/5 h-1/2 ${packClass("Map", "cone-beam")}`} />
              <Line class={`absolute inset-0 size-full ${packClass("Map", "cone-edge")}`} viewBox={[0, 0, 100, 100]} points={[26, 8, 50, 50, 74, 8]} />
            </View>
          </Show>
          <Show when={props.playerHeading !== undefined}>
            <View class="absolute left-1/2 top-1/2 size-minimap-player pointer-events-none" style={{ transform: `translate(-50%, -50%) rotate(${props.playerHeading ?? 0}deg)` }}>
              <Line class={`size-full ${packClass("Map", "player")}`} points={[8, 0, 15, 16, 8, 12, 1, 16]} viewBox={[16, 16]} fit="fill" closed />
            </View>
          </Show>
          <Show when={props.radar || props.bezel}>
            <View class={`absolute inset-0 pointer-events-none ${packClass("Map", "vignette")}`} />
            <View class={`absolute inset-0 pointer-events-none ${packClass("Map", "glare")}`} />
          </Show>
          <Show when={props.onPick}>
            <Pressable label={props.pickLabel ?? props.label} onPointerDown={(e) => { pressBox = e.bounds; }} onPress={pick} class={`absolute inset-0 size-full ${packClass("Map", "hit")}`} />
          </Show>
        </View>
        <Show when={props.north}>
          <View class="absolute inset-0 pointer-events-none" style={{ transform: props.rotation ? `rotate(${props.rotation}deg)` : undefined }}>
            <Text class={`absolute top-0 left-1/2 -translate-x-1/2 whitespace-nowrap ${packClass("Map", "north-badge")}`}
              data-bezel={props.bezel}
              style={{ transform: `translateX(-50%) rotate(${-(props.rotation ?? 0)}deg)` }}>{props.north}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.caption || props.detail}>
        <View class="flex-row flex-wrap items-center justify-center gap-1 max-w-full @Layout.text">
          <Show when={props.caption}><Text class={`@Layout.text whitespace-nowrap truncate ${packClass("Map", "zone")}`}>{props.caption}</Text></Show>
          <Show when={props.detail}><Text class={`@Layout.content max-w-1/2 whitespace-nowrap truncate ${packClass("Map", "detail")}`} label={props.detailLabel}>{props.detail}</Text></Show>
        </View>
      </Show>
      <Show when={(props.filters ?? []).length > 0}>
        <View class="flex-row flex-wrap items-center justify-center gap-1 max-w-full pointer-events-auto">
          <For each={props.filters ?? []} key={(f) => f.id}>
            {(f) => (
              <Button
                size="sm"
                variant={f().active ? "primary" : "ghost-muted"}
                pressed={f().active}
                class="min-h-0 px-2 py-0.5 text-xs"
                onPress={(e) => props.onToggleFilter?.(e, f().id)}
              >
                <Text class="whitespace-nowrap">{f().label}</Text>
              </Button>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}
