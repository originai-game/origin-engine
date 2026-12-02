import { For, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { MapRenderer } from "../world/map-renderer";
import "./shooter.en.strings.ts";
import "../world/compass.en.strings.ts";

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

/** A bearing tick each 15 degrees round the rim; the cardinal ones long and lit. */
const TICKS = Array.from({ length: 24 }, (_, k) => k * 15);
const CARDINAL = "absolute text-2xs leading-none font-bold whitespace-nowrap";

/**
 * North-up radar: the map with its range rings, sweep and pinned
 * squad/objective markers, under a fine crosshair grid, a bearing ring
 * ticked each 15 degrees with N, E, S and W, and a scanning frame turning
 * round the rim. Read only; the game places every blip.
 */
export function ShooterRadar(props: ShooterRadarProps) {
  const zoom = () => (props.zoom ?? 0.4) > 0 ? props.zoom ?? 0.4 : 1;
  const cx = () => props.centerX ?? 0.5;
  const cy = () => props.centerY ?? 0.5;
  return (
    <View class="@Layout.content relative flex-col items-center max-w-full">
      <MapRenderer slot="radar" texture={props.map} round radar label={t("shooter.radar.name")}
        region={{ x: cx() - zoom() / 2, y: cy() - zoom() / 2, width: zoom(), height: zoom() }}
        markers={(props.blips ?? []).map((m) => ({ ...m, x: 0.5 + (m.x - cx()) / zoom(), y: 0.5 + (m.y - cy()) / zoom() }))}
        playerHeading={props.heading ?? 0} north={t("shooter.radar.north")} class={props.class} />
      {/* The scope over the glass: crosshair grid, bearing ring and the scanning frame. North is the map's own chip. */}
      <View class="absolute inset-0 pointer-events-none">
        <View class="absolute inset-0 rounded-full overflow-hidden">
          <View class="absolute inset-y-0 left-1/2 w-line -translate-x-1/2 bg-linear-to-b from-transparent via-hud-accent/35 to-transparent" />
          <View class="absolute inset-x-0 top-1/2 h-line -translate-y-1/2 bg-linear-to-r from-transparent via-hud-accent/35 to-transparent" />
          <View class="absolute left-1/2 top-1/2 size-1/4 -translate-x-1/2 -translate-y-1/2 rounded-full inset-ring-hairline inset-ring-hud-accent/30" />
        </View>
        <For each={TICKS} key={(d) => d}>
          {(d) => (
            <View class="absolute inset-0" style={{ transform: `rotate(${d()}deg)` }}>
              <View
                class="absolute left-1/2 top-0 w-line h-dot -translate-x-1/2 bg-fg-muted data-cardinal:w-line-thick data-cardinal:h-dot-lg data-cardinal:bg-hud-accent data-cardinal:shadow-glow-sm data-cardinal:shadow-hud-accent"
                data-cardinal={d() % 90 === 0}
              />
            </View>
          )}
        </For>
        <View class={`absolute inset-0 rounded-full animate-[spin_6s] bg-conic from-hud-accent/60 via-transparent via-12% to-transparent mask-[radial-gradient(circle,transparent_66%,black_68%,black_71%,transparent_72%)]`} />
        <View class="absolute inset-0 rounded-full inset-ring-hairline inset-ring-hud-accent/40" />
        <Text class={`${CARDINAL} right-0 top-1/2 -translate-y-1/2 pe-0.5 ${packClass("Hud", "text")}`}>{t("component.compass.e")}</Text>
        <Text class={`${CARDINAL} bottom-0 left-1/2 -translate-x-1/2 pb-0.5 ${packClass("Hud", "text")}`}>{t("component.compass.s")}</Text>
        <Text class={`${CARDINAL} left-0 top-1/2 -translate-y-1/2 ps-0.5 ${packClass("Hud", "text")}`}>{t("component.compass.w")}</Text>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterRadarProps>> = {
  default: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.4,"heading":-20,"blips":[{"id":"a1","kind":"ally","x":0.436,"y":0.54,"label":"Moraine"},{"id":"a2","kind":"ally","x":0.532,"y":0.58,"label":"Quill"},{"id":"f1","kind":"foe","x":0.548,"y":0.412,"label":"Enemy"},{"id":"f2","kind":"foe","x":0.596,"y":0.444,"label":"Enemy"},{"id":"o1","kind":"objective","x":0.476,"y":0.388,"label":"Relay tower"}]},
  empty: {"map":0,"centerX":0.5,"centerY":0.5,"zoom":0.4,"heading":0,"blips":[]},
  edge: {"map":0,"centerX":0.05,"centerY":0.95,"zoom":0.8,"heading":135,"blips":[{"id":"far","kind":"foe","x":0.9,"y":0.1,"label":"Enemy"},{"id":"near","kind":"objective","x":0.1,"y":0.9,"label":"Drop"}]},
};
