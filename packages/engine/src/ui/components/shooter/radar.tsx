import { t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { MapRenderer } from "../world/map-renderer";
import "./shooter.en.strings.ts";

export interface RadarBlip {
  id: string;
  /** ally, foe or objective. */
  kind?: string;
  /** Full-map coordinates, normalized, x right and y down. */
  x: number;
  y: number;
  label?: string;
  pinned?: boolean;
}

export interface ShooterRadarProps {
  map?: Texture | 0;
  centerX?: number;
  centerY?: number;
  /** Fraction of the map shown across; default 0.4, nonpositive means 1. */
  zoom?: number;
  /** Degrees clockwise from north; north stays up. */
  heading?: number;
  blips?: ReadonlyArray<RadarBlip>;
  class?: string;
}

/** North-up radar, range rings, sweep, vignette and pinned squad/objective markers. */
export function ShooterRadar(props: ShooterRadarProps) {
  const zoom = () => (props.zoom ?? 0.4) > 0 ? props.zoom ?? 0.4 : 1;
  const cx = () => props.centerX ?? 0.5;
  const cy = () => props.centerY ?? 0.5;
  return <MapRenderer slot="radar" texture={props.map} round radar label={t("shooter.radar.name")}
    region={{ x: cx() - zoom() / 2, y: cy() - zoom() / 2, width: zoom(), height: zoom() }}
    markers={(props.blips ?? []).map((m) => ({ ...m, x: 0.5 + (m.x - cx()) / zoom(), y: 0.5 + (m.y - cy()) / zoom() }))}
    playerHeading={props.heading ?? 0} north={t("shooter.radar.north")} class={props.class} />;
}

export const fixtures: Record<string, Partial<ShooterRadarProps>> = {
  default: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.4,"heading":-20,"blips":[{"id":"a1","kind":"ally","x":0.436,"y":0.54,"label":"Moraine"},{"id":"a2","kind":"ally","x":0.532,"y":0.58,"label":"Quill"},{"id":"f1","kind":"foe","x":0.548,"y":0.412,"label":"Enemy"},{"id":"f2","kind":"foe","x":0.596,"y":0.444,"label":"Enemy"},{"id":"o1","kind":"objective","x":0.476,"y":0.388,"label":"Relay tower"}]},
  empty: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.4,"heading":0,"blips":[]},
  edge: {"map":0,"centerX":0.05,"centerY":0.95,"zoom":0.8,"heading":135,"blips":[{"id":"far","kind":"foe","x":0.9,"y":0.1,"label":"Enemy"},{"id":"near","kind":"objective","x":0.1,"y":0.9,"label":"Drop"}]},
};
