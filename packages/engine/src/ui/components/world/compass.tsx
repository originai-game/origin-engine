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

// Each kind's ink as a ground (the pip) and as text (its icon): theme roles
// paired per scheme by the pack.
const POI_INKS: Record<string, [string, string]> = {
  objective: ["bg-gold", "text-gold"],
  ping: ["bg-hud-accent", "text-hud-accent"],
  enemy: ["bg-foe-ink", "text-foe-ink"],
  ally: ["bg-ally-ink", "text-ally-ink"],
  loot: ["bg-epic", "text-epic"],
};

function poiInk(kind?: string): [string, string] {
  return POI_INKS[kind ?? ""] ?? ["bg-fg", "text-fg"];
}

function PoiCopy(props: { poi: CompassPoi; wrap: number; units: string }) {
  const ink = () => poiInk(props.poi.kind);
  const bearing = () => ((((props.poi.bearing || 0) % TAU) + TAU) % TAU);
  return (
    <View
      class="absolute flex-col items-center gap-y-0.5 top-xxl -translate-x-1/2"
      label={props.poi.label}
      style={{ left: `${((bearing() * K + props.wrap) / 9) * 100}%` }}
    >
      <Show when={props.poi.elevation === "above"}>
        <View class="size-dot-xs rotate-45 border-l-regular border-t-regular border-fg" />
      </Show>
      <Show when={(props.poi.icon ?? "") !== ""} fallback={
        <View class={`size-dot-lg m-0.25 rotate-45 ring-regular ring-entry-hi ${ink()[0]}`} />
      }>
        <Icon class={`size-icon-xxs ${ink()[1]}`} name={props.poi.icon} />
      </Show>
      <Show when={props.poi.elevation === "below"}>
        <View class="size-dot-xs rotate-45 border-r-regular border-b-regular border-fg" />
      </Show>
      <Show when={(props.poi.distance ?? -1) >= 0}>
        <Text class="scheme-dark bg-stage/85 px-1.5 py-0.5 rounded-capsule text-stage-fg text-2xs leading-tight font-bold tabular-nums whitespace-nowrap shadow-plate">{`${formatNumber(props.poi.distance ?? 0, { decimals: 0 })}${props.units}`}</Text>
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
        <Text class="py-0 px-1.25 text-xs leading-snug font-bold tabular-nums text-hud-accent-fg bg-hud-accent rounded-control text-shadow-none shadow-glow-sm shadow-hud-accent">
          {degText()}
        </Text>
      </View>
      <View class={`relative w-full h-xxl overflow-hidden mask-[linear-gradient(to_right,transparent,black_12%,black_88%,transparent)] ${packClass("Hud", "text")}`}>
        <View class="absolute inset-x-0 top-panel h-line bg-linear-to-r from-transparent via-rim to-transparent" />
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
                  class={`absolute top-0 -translate-x-1/2 whitespace-nowrap ${p().cardinal ? "font-display text-xl leading-none font-bold text-fg" : "text-base leading-tight font-semibold text-fg-muted"}`}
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
                class="absolute top-xl w-line-thick h-dot-xs bg-fg-subtle"
                style={{ left: `${((k() * 0.125) / 9) * 100}%` }}
              />
            )}
          </For>
          <For each={Array.from({ length: 24 }, (_, k) => k)} key={(k) => k}>
            {(k) => (
              <View
                class="absolute top-panel w-line-thick h-dot-lg bg-fg-muted"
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
        <View class="absolute top-xl bottom-0 left-1/2 -translate-x-1/2 w-line-thick bg-linear-to-b from-hud-accent to-transparent" />
        <View class="absolute top-xxl left-1/2 -translate-x-1/2 -translate-y-1/2 size-dot-lg rotate-45 bg-hud-accent shadow-glow-sm shadow-hud-accent" />
      </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<CompassProps>> = {
  default: {"heading":0.733,"units":"m","pois":[{"id":"quest","bearing":0.9,"distance":240,"kind":"objective","icon":"star","label":"Quest"},{"id":"camp","bearing":0.15,"distance":85,"kind":"poi","icon":"flag","label":"Camp"},{"id":"foe","bearing":1.6,"distance":-1,"kind":"enemy","icon":"","label":"Enemy"}]},
};
