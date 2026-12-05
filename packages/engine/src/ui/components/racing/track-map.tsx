import { t } from "@origingame/engine/ui";
import { MapRenderer } from "../world/map-renderer";
import { HudPlate } from "../hud/hud-plate";
import "./racing.en.strings.ts";

export interface RacingTrackMapProps {
  /** The circuit as an absolute SVG M/L/C/Z path in the track's 260 by 220 box; empty also leaves out the start line. */
  path: string;
  /** The section the player has driven, a path in the same box, drawn over the circuit; empty draws none. */
  driven: string;
  /** The start line's centre across the 260 by 220 box, in its units from the left. */
  startX: number;
  /** The start line's centre down the 260 by 220 box, in its units from the top. */
  startY: number;
  /** The start line's turn in degrees clockwise; 0 lays it level. */
  startAngle: number;
  /** The cars, keyed rows of { id, x, y, heading, color, player, name }: x and y in the same 260 by 220 box; heading in degrees clockwise from up, turning the player's arrow only; color a CSS colour on a rival's dot (empty: the pack's); player marks the player's arrow, drawn over the cars; name read out for the marker. Default none. */
  cars?: ReadonlyArray<{ id: string; x: number; y: number; heading: number; color: string; player: boolean; name: string }>;
  /** The circuit's name as the game words it, as the map's caption; empty hides the caption and reads Track map. */
  name: string;
  /** The lap length as the game words it (4.8 km), beside the name; empty hides it. */
  length: string;
  /** Caller classes, applied last to the map inside the plate. */
  class?: string;
}

/**
 * Where the player and their rivals are on the circuit, and how much of the
 * lap they have driven, from `path`, `driven` and `cars`. Circuit band,
 * driven line, start line and cars on a light glass plate (HudPlate
 * tactical); geometry remains in the game's coordinate box.
 *
 * Also known as: minimap, circuit map, course map, race map, track overview, mini map.
 */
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
