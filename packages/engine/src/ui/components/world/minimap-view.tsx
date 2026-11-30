import { t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { MapRenderer } from "./map-renderer";
import "./minimap-view.en.strings.ts";

export interface MinimapViewMarker {
  id: string;
  /** ally, enemy, objective, ping, loot or poi. */
  kind?: string;
  /** Full-map coordinates, x right and y down, 0 to 1. */
  x: number;
  y: number;
  label?: string;
  /** Keep out-of-view markers on the rim, dimmed with a bearing tick. */
  pinned?: boolean;
  elevation?: string;
}

export interface MinimapViewProps {
  texture?: Texture | 0;
  centerX?: number;
  centerY?: number;
  /** Fraction of the map shown across, clamped to 0.01..1. Default 0.3. */
  zoom?: number;
  /** Degrees clockwise from north. */
  heading?: number;
  /** Player-up; otherwise north-up. */
  rotate?: boolean;
  square?: boolean;
  markers?: ReadonlyArray<MinimapViewMarker>;
  zone?: string;
  onPick?: (e: UiEvent) => void;
  class?: string;
}

/** A round or square player-centred map, with pinning, elevation and optional picking. */
export function MinimapView(props: MinimapViewProps) {
  const zoom = () => Math.min(Math.max(props.zoom ?? 0.3, 0.01), 1);
  const cx = () => props.centerX ?? 0.5;
  const cy = () => props.centerY ?? 0.5;
  return <MapRenderer
    texture={props.texture} label={props.zone || t("component.minimap-view.name")} caption={props.zone}
    region={{ x: cx() - zoom() / 2, y: cy() - zoom() / 2, width: zoom(), height: zoom() }}
    markers={(props.markers ?? []).map((m) => ({ ...m, x: 0.5 + (m.x - cx()) / zoom(), y: 0.5 + (m.y - cy()) / zoom() }))}
    round={!props.square} circularPins={props.rotate} rim={0.5 - 10 / 192} grid={9} bezel cone clipOutside insetMarkers
    rotation={props.rotate ? -(props.heading ?? 0) : 0} playerHeading={props.rotate ? 0 : props.heading ?? 0}
    north={t("component.minimap-view.north")} pickLabel={t("component.minimap-view.name")} onPick={props.onPick} class={props.class} />;
}

export const fixtures: Record<string, Partial<MinimapViewProps>> = {
  pinned: {"centerX":0.5,"centerY":0.5,"zoom":0.2,"heading":0,"zone":"Drowned Abbey","markers":[{"id":"quest","kind":"objective","x":0.9,"y":0.2,"label":"Quest","pinned":true},{"id":"mira","kind":"ally","x":0.1,"y":0.7,"label":"Mira","pinned":true},{"id":"far","kind":"enemy","x":0.95,"y":0.95,"label":"Enemy"},{"id":"up","kind":"poi","x":0.53,"y":0.45,"label":"Stairs","elevation":"above"},{"id":"down","kind":"enemy","x":0.45,"y":0.55,"label":"Enemy","elevation":"below"}]},
  default: {"texture":0,"centerX":0.5,"centerY":0.5,"zoom":0.3,"heading":30,"rotate":false,"square":false,"zone":"Ashen Vale","markers":[{"id":"ally","kind":"ally","x":0.45,"y":0.42,"label":"Mira"},{"id":"foe","kind":"enemy","x":0.58,"y":0.55,"label":"Enemy"},{"id":"quest","kind":"objective","x":0.6,"y":0.38,"label":"Quest"},{"id":"ping","kind":"ping","x":0.42,"y":0.6,"label":"Ping"},{"id":"chest","kind":"loot","x":0.53,"y":0.47,"label":"Chest"}]},
  interactive: { square: true, zone: "Ashen Vale", markers: [{ id: "stairs", kind: "poi", x: 0.53, y: 0.45, label: "Stairs", elevation: "above" }], onPick: () => {} },
};
