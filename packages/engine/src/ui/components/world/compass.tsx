import { For, Icon, Show, Text, View, formatNumber, packClass, t, useHudSlot } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudPlate } from "../hud/hud-plate";
import "./compass.en.strings.ts";

export interface CompassPoi {
  id: string;
  /** In radians clockwise from north (0 to 2π). */
  bearing: number;
  /** In m (negative: none). */
  distance?: number;
  /** objective, ping, enemy, ally, loot or poi. */
  kind?: string;
  /** An icon of the atlas; empty draws a diamond. */
  icon?: string;
  /** For a reader. */
  label?: string;
  /** Optional relative vertical elevation indicator: above, below, or level. */
  elevation?: "above" | "below" | "level";
}

export interface CompassProps {
  class?: string;
  /** The player's heading in radians clockwise from north, 0 to 2π. */
  heading?: number;
  /** Its points. */
  pois?: ReadonlyArray<CompassPoi>;
  /** The distance's unit (m). */
  units?: string;
}

/**
 * A strip of the horizon centred on the heading: the cardinal letters
 * large, the intercardinal ones dim, a tick each 15 degrees and a tall
 * one each 45, on a dark band that fades out at both ends. The heading
 * stands on a tag in the HUD's accent over it with a caret under the
 * ticks; each point of interest is a mark under the strip with its
 * distance. A lap (360 degrees) is three windows wide, so a window shows
 * 120 degrees; the strip is three laps and every mark repeats at its
 * bearing on each lap.
 */
const TAU = Math.PI * 2;
const K = 0.4774648;

const POINTS: ReadonlyArray<{ at: number; cardinal: boolean; key: string }> = [
  { at: 0, cardinal: true, key: "component.compass.n" },
  { at: 0.375, cardinal: false, key: "component.compass.ne" },
  { at: 0.75, cardinal: true, key: "component.compass.e" },
  { at: 1.125, cardinal: false, key: "component.compass.se" },
  { at: 1.5, cardinal: true, key: "component.compass.s" },
  { at: 1.875, cardinal: false, key: "component.compass.sw" },
  { at: 2.25, cardinal: true, key: "component.compass.w" },
  { at: 2.625, cardinal: false, key: "component.compass.nw" },
];

function PoiCopy(props: { poi: CompassPoi; wrap: number; units: string }) {
  const bearing = () => ((((props.poi.bearing || 0) % TAU) + TAU) % TAU);
  return (
    <View
      class="absolute flex-col items-center gap-y-0.5 top-xxl -translate-x-1/2"
      label={props.poi.label}
      style={{ left: `${((bearing() * K + props.wrap) / 9) * 100}%` }}
    >
      <Show when={props.poi.elevation === "above"}>
        <View class={`size-dot-xs ${packClass("Compass", "above")}`} />
      </Show>
      <Show when={(props.poi.icon ?? "") !== ""} fallback={
        <View class={`size-dot-lg m-0.25 ${packClass("Compass", "pip", props.poi.kind)}`} />
      }>
        <Icon class={`size-icon-xxs ${packClass("Compass", "icon", props.poi.kind)}`} name={props.poi.icon} />
      </Show>
      <Show when={props.poi.elevation === "below"}>
        <View class={`size-dot-xs ${packClass("Compass", "below")}`} />
      </Show>
      <Show when={(props.poi.distance ?? -1) >= 0}>
        <Text class={`px-1.5 py-0.5 whitespace-nowrap ${packClass("Compass", "distance")}`}>{`${formatNumber(props.poi.distance ?? 0, { decimals: 0 })}${props.units}`}</Text>
      </Show>
    </View>
  );
}

/**
 * A compass strip: the cardinal and intercardinal points and ticks sliding
 * under the heading, the heading in degrees on a tab, and the points of
 * interest with their distances. Read only.
 */
export function Compass(props: CompassProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot("compass");
  const slot = dock ?? fallback;
  const heading = () => {
    const h = props.heading ?? 0;
    return Number.isFinite(h) ? (((h % TAU) + TAU) % TAU) : 0;
  };
  const deg = () => Math.round(heading() * 57.2957795) % 360;
  const degText = () => `${String(deg()).padStart(3, "0")}°`;
  const pois = () => props.pois ?? [];
  return (
    <View class={`@container/compass @Layout.content flex-col items-center w-compass max-w-full ${props.class ?? ""}`} data-compact={slot().compact} role="status" label={t("component.compass.name")} valueText={degText()}>
      <HudPlate variant="minimal" class="w-full items-center">
      <View class="flex-col items-center relative z-1 -mb-1">
        <Text class={`py-0 px-1.25 ${packClass("Compass", "heading")}`}>
          {degText()}
        </Text>
      </View>
      <View class={`relative w-full h-xxl overflow-hidden mask-[linear-gradient(to_right,transparent,black_12%,black_88%,transparent)] ${packClass("Hud", "text")}`}>
        <View class={`absolute inset-x-0 top-panel h-line ${packClass("Compass", "horizon")}`} />
        <View
          class="absolute top-0 bottom-0 left-1/2 w-9/1"
          style={{ transform: `translateX(${(-(heading() * K + 3) / 9) * 100}%)` }}
        >
          <For each={POINTS.flatMap((p) => [0, 3, 6, 9].map((lap) => ({ at: p.at + lap, cardinal: p.cardinal, key: p.key, lap })))} key={(p) => `${p.key}-${p.lap}`}>
            {(p) => {
              const opacity = () => {
                const d = Math.abs(p().at - heading() * K - 3);
                return Math.min(Math.max((d - 0.05) * 25, 0), 1);
              };
              return (
                <Text
                  class={`absolute top-0 -translate-x-1/2 whitespace-nowrap ${p().cardinal ? packClass("Compass", "cardinal") : packClass("Compass", "intercardinal")}`}
                  style={{ left: `${(p().at / 9) * 100}%`, opacity: opacity() }}
                >
                  {t(p().key)}
                </Text>
              );
            }}
          </For>
          <For each={Array.from({ length: 72 }, (_, k) => k)} key={(k) => k}>
            {(k) => (
              <View
                class={`absolute top-xl w-line-thick h-dot-xs ${packClass("Compass", "tick")}`}
                style={{ left: `${((k() * 0.125) / 9) * 100}%` }}
              />
            )}
          </For>
          <For each={Array.from({ length: 24 }, (_, k) => k)} key={(k) => k}>
            {(k) => (
              <View
                class={`absolute top-panel w-line-thick h-dot-lg ${packClass("Compass", "tick-major")}`}
                style={{ left: `${((k() * 0.375) / 9) * 100}%` }}
              />
            )}
          </For>
          <For each={pois()} key={(poi) => poi.id}>
            {(poi) => (
              <View class="absolute inset-0">
                <PoiCopy poi={poi()} wrap={0} units={props.units ?? ""} />
                <PoiCopy poi={poi()} wrap={3} units={props.units ?? ""} />
                <PoiCopy poi={poi()} wrap={6} units={props.units ?? ""} />
              </View>
            )}
          </For>
        </View>
        <View class={`absolute top-xl bottom-0 left-1/2 -translate-x-1/2 w-line-thick ${packClass("Compass", "needle")}`} />
        <View class={`absolute top-xxl left-1/2 -translate-x-1/2 -translate-y-1/2 size-dot-lg ${packClass("Compass", "caret")}`} />
      </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<CompassProps>> = {
  default: {"heading":0.733,"units":"m","pois":[{"id":"quest","bearing":0.9,"distance":240,"kind":"objective","icon":"star","label":"Quest"},{"id":"camp","bearing":0.15,"distance":85,"kind":"poi","icon":"flag","label":"Camp"},{"id":"foe","bearing":1.6,"distance":-1,"kind":"enemy","icon":"","label":"Enemy"}]},
};
