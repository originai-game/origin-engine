import { For, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { MapRenderer } from "../world/map-renderer";
import "./shooter.en.strings.ts";
import "../world/compass.en.strings.ts";

export interface RadarBlip {
  /** The blip's key. */
  id: string;
  /** ally, foe or objective (the map also draws enemy, boss, loot, poi, neutral, ping and alert); any other value or absent is a plain dot. */
  kind?: string;
  /** Full-map coordinates, normalized, x right and y down: this is the position across, 0 to 1. */
  x: number;
  /** Full-map position down, normalized 0 to 1, y down. */
  y: number;
  /** What a reader calls it (Bravo, Relay); empty or absent is unnamed. */
  label?: string;
  /** Out of range, it rides the radar's inner rim pointing its way; unpinned blips out of range are cut off by the glass. Default false. */
  pinned?: boolean;
}

export interface ShooterRadarProps {
  /** The full map's texture (og.load.texture), cropped round the player; 0 or absent draws a grid. */
  map?: Texture | 0;
  /** Full-map player position across, normalized 0 to 1, x right; the radar's centre. Default 0.5. */
  centerX?: number;
  /** Full-map player position down, normalized 0 to 1, y down. Default 0.5. */
  centerY?: number;
  /** Fraction of the map shown across; default 0.4, nonpositive means 1. */
  zoom?: number;
  /** The player's facing in degrees clockwise from north, the arrow and view cone at the centre; north stays up. Default 0. */
  heading?: number;
  /** Optional tactical zone / callout caption shown beneath the radar (e.g. "B Site · Relay Tower"); empty hides it. */
  callout?: string;
  /** The blips to show, in full-map coordinates. */
  blips?: ReadonlyArray<RadarBlip>;
  /** Classes after its own on the map inside the radar (a width). */
  class?: string;
}

/** A bearing tick each 15 degrees round the rim; the cardinal ones long and lit. */
const TICKS = Array.from({ length: 24 }, (_, k) => k * 15);
const CARDINAL = `absolute ${packClass("ShooterRadar", "cardinal")} whitespace-nowrap`;

/**
 * Where squadmates, enemies and objectives are round the player: a radar
 * centred on the player's position, showing their facing. North-up
 * tactical radar: the map (or crisp tactical coordinate grid when
 * texture === 0) with FOV cone, range rings, sweep, pinned squad/objective
 * markers, bearing ticks, and optional zone callout caption. Read only.
 *
 * Also known as: minimap, mini map, tactical map, motion tracker, compass radar, scanner.
 */
export function ShooterRadar(props: ShooterRadarProps) {
  const zoom = () => (props.zoom ?? 0.4) > 0 ? props.zoom ?? 0.4 : 1;
  const cx = () => props.centerX ?? 0.5;
  const cy = () => props.centerY ?? 0.5;
  return (
    <View class="@Layout.content relative flex-col items-center max-w-full">
      <MapRenderer slot="radar" texture={props.map} round radar cone grid={4} caption={props.callout} label={t("shooter.radar.name")}
        region={{ x: cx() - zoom() / 2, y: cy() - zoom() / 2, width: zoom(), height: zoom() }}
        markers={(props.blips ?? []).map((m) => ({ ...m, x: 0.5 + (m.x - cx()) / zoom(), y: 0.5 + (m.y - cy()) / zoom() }))}
        playerHeading={props.heading ?? 0} north={t("shooter.radar.north")} class={props.class} />
      {/* The scope over the glass: crosshair grid, bearing ring and the scanning frame. North is the map's own chip. */}
      <View class="absolute inset-x-0 top-0 aspect-square pointer-events-none">
        <View class={`absolute inset-0 ${packClass("ShooterRadar", "scope")} overflow-hidden`}>
          <View class={`absolute inset-y-0 left-1/2 w-line -translate-x-1/2 ${packClass("ShooterRadar", "cross-v")}`} />
          <View class={`absolute inset-x-0 top-1/2 h-line -translate-y-1/2 ${packClass("ShooterRadar", "cross-h")}`} />
          <View class={`absolute left-1/2 top-1/2 size-1/4 -translate-x-1/2 -translate-y-1/2 ${packClass("ShooterRadar", "inner-ring")}`} />
        </View>
        <For each={TICKS} key={(d) => d}>
          {(d) => (
            <View class="absolute inset-0" style={{ transform: `rotate(${d()}deg)` }}>
              <View
                class={`absolute left-1/2 top-0 w-line h-dot -translate-x-1/2 ${packClass("ShooterRadar", "tick")} data-cardinal:w-line-thick data-cardinal:h-dot-lg`}
                data-cardinal={d() % 90 === 0}
              />
            </View>
          )}
        </For>
        <View class={`absolute inset-0 ${packClass("ShooterRadar", "sweep")}`} />
        <View class={`absolute inset-0 ${packClass("ShooterRadar", "rim")}`} />
        <Text class={`${CARDINAL} right-0 top-1/2 -translate-y-1/2 pe-0.5 ${packClass("Hud", "text")}`}>{t("component.compass.e")}</Text>
        <Text class={`${CARDINAL} bottom-0 left-1/2 -translate-x-1/2 pb-0.5 ${packClass("Hud", "text")}`}>{t("component.compass.s")}</Text>
        <Text class={`${CARDINAL} left-0 top-1/2 -translate-y-1/2 ps-0.5 ${packClass("Hud", "text")}`}>{t("component.compass.w")}</Text>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterRadarProps>> = {
  default: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.4,"heading":-20,"callout":"B Site · Relay Tower","blips":[{"id":"a1","kind":"ally","x":0.436,"y":0.54,"label":"Moraine"},{"id":"a2","kind":"ally","x":0.532,"y":0.58,"label":"Quill"},{"id":"f1","kind":"foe","x":0.548,"y":0.412,"label":"Enemy"},{"id":"f2","kind":"foe","x":0.596,"y":0.444,"label":"Enemy"},{"id":"o1","kind":"objective","x":0.476,"y":0.388,"label":"Relay tower"}]},
  empty: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.4,"heading":0,"callout":"Sector 01","blips":[]},
  edge: {"map":0,"centerX":0.05,"centerY":0.95,"zoom":0.8,"heading":135,"callout":"South Perimeter","blips":[{"id":"far","kind":"foe","x":0.9,"y":0.1,"label":"Enemy"},{"id":"near","kind":"objective","x":0.1,"y":0.9,"label":"Drop"}]},
};
