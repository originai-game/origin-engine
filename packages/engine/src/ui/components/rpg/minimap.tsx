import type { Texture } from "@origingame/engine";
import { t } from "@origingame/engine/ui";
import { MapRenderer } from "../world/map-renderer";
import "./rpg.en.strings.ts";

export interface RpgMinimapProps {
  /** The full map's texture (og.load.texture), cropped round the player; 0 draws a plain grid in its place. */
  map: Texture | 0;
  /** Full-map player position across, normalized 0 to 1, x right; the dial's centre. Default 0.5. */
  centerX?: number;
  /** Full-map player position down, normalized 0 to 1, y down. Default 0.5. */
  centerY?: number;
  /** Fraction of the map shown across; default 0.5, nonpositive means 1. */
  zoom?: number;
  /** The player's facing in degrees clockwise from north, the arrow at the centre; north stays up. */
  heading: number;
  /** Full-map coordinates, keyed rows of { id, kind, x, y, label, pinned }: kind ally, foe (or enemy), boss, objective, loot, poi, neutral, ping or alert (its shape; any other a plain dot); x and y 0 to 1 across and down the full map; label what a reader calls it; pinned blips ride the inner rim, pointing their way, when out of range (unpinned ones are cut off by the dial). */
  blips?: ReadonlyArray<{ id: string; kind: string; x: number; y: number; label: string; pinned?: boolean }>;
  /** The place's name (Ashen Vale), on a tag under the dial and as its label; empty hides the tag. */
  place: string;
  /** The time of day as the game words it (21:40), on a chip beside the place; empty hides it. */
  clock: string;
  /** Classes after its own on the map's root (a width). */
  class?: string;
}

/**
 * Where the player is and what is near: a north-up minimap round the
 * player's position and facing, with ally, foe, boss and objective blips,
 * the place's name and the clock. In a bezelled dial, larger than the
 * generic map.
 *
 * Also known as: mini map, radar, local map, compass map, map hud, overhead map.
 */
export function RpgMinimap(props: RpgMinimapProps) {
  const zoom = () => (props.zoom ?? 0.5) > 0 ? props.zoom ?? 0.5 : 1;
  const cx = () => props.centerX ?? 0.5;
  const cy = () => props.centerY ?? 0.5;
  return <MapRenderer texture={props.map} round label={props.place || t("rpg.map.name")}
    region={{ x: cx() - zoom() / 2, y: cy() - zoom() / 2, width: zoom(), height: zoom() }}
    markers={(props.blips ?? []).map((m) => ({ ...m, x: 0.5 + (m.x - cx()) / zoom(), y: 0.5 + (m.y - cy()) / zoom() }))}
    playerHeading={props.heading} north={t("rpg.minimap.north")} caption={props.place} detail={props.clock} bezel
    class={`w-5xl data-compact:w-4xl ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<RpgMinimapProps>> = {
  default: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.5,"heading":0,"place":"Ashen Vale","clock":"06:40","blips":[{"id":"boss","kind":"boss","x":0.56,"y":0.4,"label":"Ashen Colossus"},{"id":"gate","kind":"objective","x":0.44,"y":0.37,"label":"The Ninefold Gate"},{"id":"a1","kind":"ally","x":0.46,"y":0.55,"label":"Brannoch"},{"id":"a2","kind":"ally","x":0.53,"y":0.57,"label":"Sylvenne"}]},
  empty: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.5,"heading":0,"place":"","clock":"","blips":[]},
  edge: {"map":0,"centerX":0.05,"centerY":0.95,"zoom":0.9,"heading":135,"place":"Saltmarsh","clock":"","blips":[{"id":"far","kind":"foe","x":0.9,"y":0.1,"label":"Wolf"},{"id":"near","kind":"objective","x":0.1,"y":0.9,"label":"Shrine"}]},
  overflow: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.5,"heading":-30,"place":"The Drowned Abbey of Saint Wendreth beneath the Mere","clock":"Night, 23:59:59","blips":[]},
};
