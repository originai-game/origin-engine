import type { Texture } from "@origingame/engine";
import { MapRenderer } from "./map-renderer";
import "./world.en.strings.ts";

export interface MinimapMarker {
  id: string;
  /** Across the shown region, 0 to 1 (not the full texture). */
  x: number;
  /** Down the shown region, 0 to 1. */
  y: number;
  /** neutral, info, success, warn, danger or accent. */
  tone?: string;
  player?: boolean;
}

export interface MinimapProps {
  texture?: Texture | 0;
  /** Texture crop edges, normalized, v down. Markers stay relative to the shown region. */
  u0?: number;
  v0?: number;
  u1?: number;
  v1?: number;
  /** Explicit preferred side in px; otherwise the theme's minimap measure. */
  size?: number;
  markers?: ReadonlyArray<MinimapMarker>;
  label?: string;
  class?: string;
}

const TONES: Record<string, string> = {
  info: "bg-info", success: "bg-success", warn: "bg-warn", danger: "bg-foe", accent: "bg-hud-accent",
};

/** A texture region (or grid) and region-relative markers, with an optional zone label. */
export function Minimap(props: MinimapProps) {
  return <MapRenderer
    label={props.label ?? ""} texture={props.texture} grid={7} caption={props.label}
    region={{ x: props.u0 ?? 0, y: props.v0 ?? 0,
      width: Math.max((props.u1 ?? 1) - (props.u0 ?? 0), 0.0001),
      height: Math.max((props.v1 ?? 1) - (props.v0 ?? 0), 0.0001) }}
    markers={(props.markers ?? []).map((m) => ({ ...m, kind: m.player ? "player" : "dot", class: m.player ? "" : TONES[m.tone ?? ""] ?? "bg-fg" }))}
    class={`${props.size === undefined ? "" : `w-[${props.size}px] data-compact:w-[${props.size}px]`} ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<MinimapProps>> = {
  default: {"texture":0,"u0":0,"v0":0,"u1":1,"v1":1,"size":160,"label":"Ashen Vale","markers":[{"id":"me","x":0.5,"y":0.5,"tone":"neutral","player":true},{"id":"a","x":0.25,"y":0.3,"tone":"danger","player":false},{"id":"b","x":0.72,"y":0.65,"tone":"success","player":false},{"id":"c","x":0.6,"y":0.2,"tone":"warn","player":false}]},
};
