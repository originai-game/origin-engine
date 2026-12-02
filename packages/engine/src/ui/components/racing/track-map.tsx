import { t } from "@origingame/engine/ui";
import { MapRenderer } from "../world/map-renderer";
import { HudPlate } from "../hud/hud-plate";
import "./racing.en.strings.ts";

export interface RacingTrackMapProps {
  /** Absolute SVG M/L/C/Z path in the track's 260 by 220 box. */
  path: string;
  /** Driven section in the same box. */
  driven: string;
  startX: number;
  startY: number;
  startAngle: number;
  /** Positions in the same 260 by 220 box, heading clockwise from up; the player's arrow draws over the cars. */
  cars?: ReadonlyArray<{ id: string; x: number; y: number; heading: number; color: string; player: boolean; name: string }>;
  name: string;
  length: string;
  class?: string;
}

/** Circuit band, driven line, start line and cars on a light glass plate (HudPlate tactical); geometry remains in the game's coordinate box. */
export function RacingTrackMap(props: RacingTrackMapProps) {
  return <HudPlate variant="tactical" compact class="items-center"><MapRenderer slot="track-map" label={props.name || t("racing.map.name")}
    track={{ path: props.path, driven: props.driven }} caption={props.name} detail={props.length}
    detailLabel={`${t("racing.map.length")} ${props.length}`}
    markers={[
      ...(props.path ? [{ id: "start-line", x: props.startX / 260, y: props.startY / 220, heading: props.startAngle, kind: "start" }] : []),
      ...(props.cars ?? []).filter((c) => !c.player).map((c) => ({ id: c.id, x: c.x / 260, y: c.y / 220, kind: "car", color: c.color, label: c.name })),
      ...(props.cars ?? []).filter((c) => c.player).map((c) => ({ id: c.id, x: c.x / 260, y: c.y / 220, kind: "arrow", heading: c.heading, label: c.name })),
    ]} class={`w-track-map data-compact:w-track-map-compact ${props.class ?? ""}`} /></HudPlate>;
}

export const fixtures: Record<string, Partial<RacingTrackMapProps>> = {
  default: { "path": "M40 170 C10 120 30 50 90 40 C140 30 150 80 190 70 C240 58 250 120 215 150 C185 176 150 140 120 165 C95 188 60 200 40 170 Z", "driven": "M40 170 C10 120 30 50 90 40 C140 30 150 80 190 70", "startX": 40, "startY": 170, "startAngle": -60, "name": "Costa Serpente", "length": "4.8 km", "cars": [{ "id": "okafor", "x": 212, "y": 88, "heading": 0, "color": "#ffd24a", "player": false, "name": "M. Okafor" }, { "id": "lindqvist", "x": 200, "y": 72, "heading": 0, "color": "#4f7bff", "player": false, "name": "S. Lindqvist" }, { "id": "castellanos", "x": 150, "y": 150, "heading": 0, "color": "#55e39a", "player": false, "name": "R. Castellanos" }, { "id": "you", "x": 190, "y": 70, "heading": 100, "color": "", "player": true, "name": "You" }] },
  start: { "path": "M40 170 C10 120 30 50 90 40 C140 30 150 80 190 70 C240 58 250 120 215 150 C185 176 150 140 120 165 C95 188 60 200 40 170 Z", "driven": "", "startX": 40, "startY": 170, "startAngle": -60, "name": "Costa Serpente", "length": "", "cars": [{ "id": "you", "x": 42, "y": 176, "heading": -20, "color": "", "player": true, "name": "You" }, { "id": "okafor", "x": 46, "y": 184, "heading": 0, "color": "#ffd24a", "player": false, "name": "M. Okafor" }] },
  overflow: { "path": "M40 170 C10 120 30 50 90 40 C140 30 150 80 190 70 C240 58 250 120 215 150 C185 176 150 140 120 165 C95 188 60 200 40 170 Z", "driven": "M40 170 C10 120 30 50 90 40", "startX": 40, "startY": 170, "startAngle": -60, "name": "Autodromo Internazionale del Circuito delle Colline di Costa Serpente", "length": "20.832 km Nordschleife", "cars": [{ "id": "you", "x": 90, "y": 40, "heading": 80, "color": "", "player": true, "name": "You" }] },
};
