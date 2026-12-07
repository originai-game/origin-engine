import type { Texture } from "@origingame/engine";
import { packClass, type UiEvent } from "@origingame/engine/ui";
import { MapRenderer } from "./map-renderer";
import "./world.en.strings.ts";

export interface MinimapMarker {
  /** Its key: a marker keeps its node while it stays in the list. */
  id: string;
  /** Across the shown region, 0 to 1 (not the full texture). */
  x: number;
  /** Down the shown region, 0 to 1. */
  y: number;
  /** neutral, info, success, warn, danger or accent: the dot's colour. Ignored for the player. */
  tone?: string;
  /** The player's own mark instead of a dot. Default false. */
  player?: boolean;
}

export interface MinimapProps {
  /** The map picture; 0 or omitted draws a grid. */
  texture?: Texture | 0;
  /** Optional fog-of-war mask texture multiplied over the displayed region. */
  fogTexture?: Texture | 0;
  /** Optional dynamic GPS polyline points in normalized displayed-region coordinates (`0..1`). */
  route?: ReadonlyArray<{ x: number; y: number }>;
  /** Optional map filter toggle chips rendered beneath the caption. */
  filters?: ReadonlyArray<{ id: string; label: string; active: boolean }>;
  /** Fires when a map filter chip is toggled. */
  onToggleFilter?: ((e: UiEvent, id: string) => void) | undefined;
  /** Texture crop edges, normalized, v down: the left edge, 0 to 1. Markers stay relative to the shown region. Default 0. */
  u0?: number;
  /** The crop's top edge, 0 to 1. Default 0. */
  v0?: number;
  /** The crop's right edge, 0 to 1; at or before u0 it shows a sliver. Default 1. */
  u1?: number;
  /** The crop's bottom edge, 0 to 1; at or above v0 it shows a sliver. Default 1. */
  v1?: number;
  /** Explicit preferred side in px; otherwise the theme's minimap measure. */
  size?: number;
  /** Its markers, keyed rows positioned in the shown region. Default none. */
  markers?: ReadonlyArray<MinimapMarker>;
  /** The zone's name, stroked under the map and its accessible name; empty: none. */
  label?: string;
  /** Caller classes, applied last to the root. */
  class?: string;
}

/**
 * Shows the player a fixed map of the area with dots for themselves and
 * others, from a `texture` crop and `markers`, with the zone's name under it.
 * A texture region (or grid) and region-relative markers in a bezelled rim,
 * with an optional zone label, fog-of-war mask, GPS route, and filter chips.
 *
 * Also known as: mini map, radar, area map, map corner, overview map.
 */
export function Minimap(props: MinimapProps) {
  return <MapRenderer
    label={props.label ?? ""} texture={props.texture} fogTexture={props.fogTexture}
    route={props.route} filters={props.filters} onToggleFilter={props.onToggleFilter}
    grid={7} caption={props.label} bezel
    region={{ x: props.u0 ?? 0, y: props.v0 ?? 0,
      width: Math.max((props.u1 ?? 1) - (props.u0 ?? 0), 0.0001),
      height: Math.max((props.v1 ?? 1) - (props.v0 ?? 0), 0.0001) }}
    markers={(props.markers ?? []).map((m) => ({ ...m, kind: m.player ? "player" : "dot", class: m.player ? "" : packClass("Minimap", "dot", m.tone) }))}
    width={props.size} class={props.class} />;
}

export const fixtures: Record<string, Partial<MinimapProps>> = {
  default: {"texture":0,"u0":0,"v0":0,"u1":1,"v1":1,"size":160,"label":"Ashen Vale","markers":[{"id":"me","x":0.5,"y":0.5,"tone":"neutral","player":true},{"id":"a","x":0.25,"y":0.3,"tone":"danger","player":false},{"id":"b","x":0.72,"y":0.65,"tone":"success","player":false},{"id":"c","x":0.6,"y":0.2,"tone":"warn","player":false}]},
};
