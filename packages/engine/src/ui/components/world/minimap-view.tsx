import { t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { MapRenderer } from "./map-renderer";
import "./minimap-view.en.strings.ts";

export interface MinimapViewMarker {
  /** Its key: a marker keeps its node while it stays in the list. */
  id: string;
  /** ally, enemy, objective, ping, loot or poi: its glyph and colour; empty is a plain dot. */
  kind?: string;
  /** Full-map coordinates, x right and y down, 0 to 1. */
  x: number;
  /** Full-map coordinate down the map, 0 (top) to 1. */
  y: number;
  /** Its accessible name. */
  label?: string;
  /** Keep out-of-view markers on the rim, dimmed with a bearing tick; unpinned ones out of view are not drawn. Default false. */
  pinned?: boolean;
  /** above or below draws an elevation chevron beside it; empty or anything else none. */
  elevation?: string;
}

export interface MinimapViewProps {
  /** The whole map's picture; 0 or omitted draws a grid. */
  texture?: Texture | 0;
  /** The player's position across the full map, 0 to 1: the view's centre. Default 0.5. */
  centerX?: number;
  /** The player's position down the full map, 0 to 1: the view's centre. Default 0.5. */
  centerY?: number;
  /** Fraction of the map shown across, clamped to 0.01..1. Default 0.3. */
  zoom?: number;
  /** The player's facing, degrees clockwise from north. Default 0. */
  heading?: number;
  /** Player-up: the map turns and the player's arrow points up; otherwise north-up and the arrow turns. Default false. */
  rotate?: boolean;
  /** A square map; otherwise round. Default false. */
  square?: boolean;
  /** Its markers, keyed rows in full-map coordinates. Default none. */
  markers?: ReadonlyArray<MinimapViewMarker>;
  /** The zone's name, a tag under the map and its accessible name; empty uses Minimap and shows no tag. */
  zone?: string;
  /** A short line on a chip beside the zone (the time of day, 21:40); empty or omitted is none. */
  detail?: string;
  /** Fires when the player presses the map, with the press event and the place pressed in full-map coordinates ({ x, y }, x right and y down, 0 to 1, held to the map; turned back to north-up when rotate is on); a press from the keyboard or a pad picks the player's position. When omitted the map is not pressable. */
  onPick?: (e: UiEvent, at: { x: number; y: number }) => void;
  /** Caller classes, applied last to the root. */
  class?: string;
}

/**
 * Shows the player where they are and what is around them, from their
 * position and `heading` on the map and `markers` for allies, enemies and
 * objectives. A round or square player-centred map, with pinning, elevation
 * and optional picking.
 *
 * Also known as: minimap, radar, mini map, player map, local map, rotating minimap.
 */
export function MinimapView(props: MinimapViewProps) {
  const zoom = () => Math.min(Math.max(props.zoom ?? 0.3, 0.01), 1);
  const cx = () => props.centerX ?? 0.5;
  const cy = () => props.centerY ?? 0.5;
  return <MapRenderer
    texture={props.texture} label={props.zone || t("component.minimap-view.name")} caption={props.zone} detail={props.detail}
    region={{ x: cx() - zoom() / 2, y: cy() - zoom() / 2, width: zoom(), height: zoom() }}
    markers={(props.markers ?? []).map((m) => ({ ...m, x: 0.5 + (m.x - cx()) / zoom(), y: 0.5 + (m.y - cy()) / zoom() }))}
    round={!props.square} circularPins={props.rotate} rim={0.5 - 10 / 192} grid={9} bezel cone clipOutside insetMarkers
    rotation={props.rotate ? -(props.heading ?? 0) : 0} playerHeading={props.rotate ? 0 : props.heading ?? 0}
    north={t("component.minimap-view.north")} pickLabel={t("component.minimap-view.name")} onPick={props.onPick ? (e, at) => props.onPick?.(e, {
      x: Math.min(Math.max(cx() + (at.x - 0.5) * zoom(), 0), 1),
      y: Math.min(Math.max(cy() + (at.y - 0.5) * zoom(), 0), 1),
    }) : undefined} class={props.class} />;
}

export const fixtures: Record<string, Partial<MinimapViewProps>> = {
  pinned: {"centerX":0.5,"centerY":0.5,"zoom":0.2,"heading":0,"zone":"Drowned Abbey","markers":[{"id":"quest","kind":"objective","x":0.9,"y":0.2,"label":"Quest","pinned":true},{"id":"mira","kind":"ally","x":0.1,"y":0.7,"label":"Mira","pinned":true},{"id":"far","kind":"enemy","x":0.95,"y":0.95,"label":"Enemy"},{"id":"up","kind":"poi","x":0.53,"y":0.45,"label":"Stairs","elevation":"above"},{"id":"down","kind":"enemy","x":0.45,"y":0.55,"label":"Enemy","elevation":"below"}]},
  default: {"texture":0,"centerX":0.5,"centerY":0.5,"zoom":0.3,"heading":30,"rotate":false,"square":false,"zone":"Ashen Vale","markers":[{"id":"ally","kind":"ally","x":0.45,"y":0.42,"label":"Mira"},{"id":"foe","kind":"enemy","x":0.58,"y":0.55,"label":"Enemy"},{"id":"quest","kind":"objective","x":0.6,"y":0.38,"label":"Quest"},{"id":"ping","kind":"ping","x":0.42,"y":0.6,"label":"Ping"},{"id":"chest","kind":"loot","x":0.53,"y":0.47,"label":"Chest"}]},
  interactive: { square: true, zone: "Ashen Vale", markers: [{ id: "stairs", kind: "poi", x: 0.53, y: 0.45, label: "Stairs", elevation: "above" }], onPick: () => {} },
};
