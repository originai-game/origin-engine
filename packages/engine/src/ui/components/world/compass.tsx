import { For, Icon, Show, Text, View, formatNumber, packClass, t, useHudSlot } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./compass.en.strings.ts";

export interface CompassPoi {
  /** Its key: a point keeps its mark while it stays in the list. */
  id: string;
  /** In radians clockwise from north (0 to 2π); drawn only within 60 degrees either side of the heading. */
  bearing: number;
  /** In m, shown rounded to a whole number under the mark (negative: none). Default none. */
  distance?: number;
  /** objective, ping, enemy, ally, loot or poi: the colour of its icon or pip; empty is the plain one. */
  kind?: string;
  /** An icon of the atlas; empty draws a diamond. */
  icon?: string;
  /** Its accessible name, for a reader. */
  label?: string;
  /** Optional relative vertical elevation indicator: above or below draws a chevron on that side of the mark; level or empty draws none. */
  elevation?: "above" | "below" | "level";
}

export interface CompassProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The player's heading in radians clockwise from north, 0 to 2π; not a finite number reads as 0. Default 0. */
  heading?: number;
  /** Its points of interest, keyed rows; those outside the window are not drawn. Default none. */
  pois?: ReadonlyArray<CompassPoi>;
  /** The distance's unit (m), written straight after the number; default none. */
  units?: string;
}

const RAD_TO_DEG = 180 / Math.PI;
/** Total horizontal FOV displayed across the compass strip in degrees. */
const WINDOW_DEG = 120;
const HALF_WINDOW = WINDOW_DEG / 2;
const RENDER_MARGIN = HALF_WINDOW + 8;

const CARDINALS: Readonly<Record<number, { cardinal: boolean; key: string }>> = {
  0: { cardinal: true, key: "component.compass.n" },
  45: { cardinal: false, key: "component.compass.ne" },
  90: { cardinal: true, key: "component.compass.e" },
  135: { cardinal: false, key: "component.compass.se" },
  180: { cardinal: true, key: "component.compass.s" },
  225: { cardinal: false, key: "component.compass.sw" },
  270: { cardinal: true, key: "component.compass.w" },
  315: { cardinal: false, key: "component.compass.nw" },
};

/** Shortest signed angular delta (target - heading) in [-180, 180). */
function shortestDeltaDeg(targetDeg: number, headingDeg: number): number {
  let d = (targetDeg - headingDeg) % 360;
  if (d >= 180) d -= 360;
  if (d < -180) d += 360;
  return d;
}

function normDeg(d: number): number {
  return ((d % 360) + 360) % 360;
}

interface VisibleTick {
  deg: number;
  leftPct: number;
  major: boolean;
  cardinal?: { cardinal: boolean; key: string };
  labelOpacity: number;
}

/** How far a mark at `pct` across the strip shows: soft fades over both ends, none of it a hard mask. */
function edgeFade(pct: number): number {
  return Math.min(Math.max(Math.min(pct, 100 - pct) / 18, 0), 1);
}

/**
 * Which way the player faces and where points of interest lie, from `heading`
 * and `pois` with their bearing, kind and distance, on a strip across the screen.
 * A game compass strip over the top of the scene: a ruled smoke band fading
 * out at both ends, ticks every 15 degrees (tall each 45), big stroked
 * cardinal letters (north in the accent), the heading in stroked degrees
 * that nudges as it crosses a tick, and the points of interest as icons or
 * diamond pips in their kind's colour with elevation chevrons
 * and distances. Every mark fades softly toward the ends. It draws only the
 * marks inside its 120 degree window. Read only.
 *
 * Also known as: compass bar, heading strip, compass ribbon, bearing indicator, objective marker bar, navigation bar.
 */
export function Compass(props: CompassProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot("compass");
  const slot = dock ?? fallback;
  const headingDeg = () => {
    const h = props.heading ?? 0;
    return Number.isFinite(h) ? normDeg(h * RAD_TO_DEG) : 0;
  };
  const degInt = () => Math.round(headingDeg()) % 360;
  const degText = () => `${String(degInt()).padStart(3, "0")}°`;

  const visibleTicks = (): VisibleTick[] => {
    const h = headingDeg();
    const startTick = Math.ceil((h - RENDER_MARGIN) / 15) * 15;
    const endTick = Math.floor((h + RENDER_MARGIN) / 15) * 15;
    const list: VisibleTick[] = [];
    for (let raw = startTick; raw <= endTick; raw += 15) {
      const d = normDeg(raw);
      const delta = shortestDeltaDeg(d, h);
      const leftPct = 50 + (delta / WINDOW_DEG) * 100;
      const card = CARDINALS[d];
      const labelOpacity = card ? Math.min(Math.max((Math.abs(delta) - 4) / 8, 0), 1) : 0;
      list.push({
        deg: d,
        leftPct,
        major: d % 45 === 0,
        cardinal: card,
        labelOpacity,
      });
    }
    return list;
  };

  const visiblePois = () => {
    const h = headingDeg();
    const out: Array<{ poi: CompassPoi; leftPct: number }> = [];
    for (const poi of props.pois ?? []) {
      const bDeg = normDeg((poi.bearing || 0) * RAD_TO_DEG);
      const delta = shortestDeltaDeg(bDeg, h);
      if (Math.abs(delta) <= RENDER_MARGIN) {
        out.push({ poi, leftPct: 50 + (delta / WINDOW_DEG) * 100 });
      }
    }
    return out;
  };

  return (
    <View
      class={`@container/compass @Layout.content flex-col items-center w-compass max-w-full ${props.class ?? ""}`}
      data-compact={slot().compact}
      role="status"
      label={t("component.compass.name")}
      valueText={degText()}
    >
      <View class="flex-col items-center relative z-1 mb-0.5">
        <Text class={`px-2.5 ${packClass("Compass", "heading")}`} cue="nudge" cueKey={Math.round(headingDeg() / 15)}>
          {degText()}
        </Text>
      </View>
      <View class="relative flex-col w-full overflow-hidden">
        <View class={`absolute inset-x-0 top-0 h-11 pointer-events-none ${packClass("Compass", "ground")}`} />
        <View class="relative w-full h-7 overflow-hidden">
          <For each={visibleTicks()} key={(tk) => tk.deg}>
            {(tk) => (
              <Show when={tk().cardinal}>
                <Text
                  class={`absolute top-1 -translate-x-1/2 whitespace-nowrap ${tk().cardinal?.cardinal ? `${packClass("Compass", "cardinal")} ${tk().deg === 0 ? packClass("Compass", "cardinal", "north") : ""}` : `top-2 ${packClass("Compass", "intercardinal")}`}`}
                  style={{ left: `${tk().leftPct}%`, opacity: tk().labelOpacity * edgeFade(tk().leftPct) }}
                >
                  {t(tk().cardinal!.key)}
                </Text>
              </Show>
            )}
          </For>
          <View class={`absolute top-0 bottom-0 left-1/2 -translate-x-1/2 w-indicator pointer-events-none ${packClass("Compass", "needle")}`} />
        </View>
        <View class="relative w-full h-px @Surface.hairline overflow-visible">
          <View class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 size-icon-xs @Surface.mark pointer-events-none" />
        </View>
        <View class="relative w-full h-3.5 overflow-hidden">
          <For each={visibleTicks()} key={(tk) => tk.deg}>
            {(tk) => (
              <View
                class={tk().major ? `absolute top-0 w-indicator h-3 -translate-x-1/2 ${packClass("Compass", "tick-major")}` : `absolute top-0 w-line-thick h-1.5 -translate-x-1/2 ${packClass("Compass", "tick")}`}
                style={{ left: `${tk().leftPct}%`, opacity: edgeFade(tk().leftPct) }}
              />
            )}
          </For>
        </View>
        <View class="relative w-full h-14 overflow-hidden">
          <For each={visiblePois()} key={(item) => item.poi.id}>
            {(item) => (
              <View
                class="absolute top-1 flex-col items-center gap-y-0.5 -translate-x-1/2"
                label={item().poi.label}
                style={{ left: `${item().leftPct}%`, opacity: edgeFade(item().leftPct) }}
              >
                <Show when={item().poi.elevation === "above"}>
                  <View class={`size-dot-lg ${packClass("Compass", "above")}`} />
                </Show>
                <Show when={(item().poi.icon ?? "") !== ""} fallback={
                  <View class={`size-icon-sm m-0.5 ${packClass("Compass", "pip")} ${packClass("Compass", "pip", item().poi.kind)}`} />
                }>
                  <Icon class={`size-icon-lg ${packClass("Compass", "icon")} ${packClass("Compass", "icon", item().poi.kind)}`} name={item().poi.icon} />
                </Show>
                <Show when={item().poi.elevation === "below"}>
                  <View class={`size-dot-lg ${packClass("Compass", "below")}`} />
                </Show>
                <Show when={(item().poi.distance ?? -1) >= 0}>
                  <Text class={`whitespace-nowrap ${packClass("Compass", "distance")}`}>
                    {`${formatNumber(item().poi.distance ?? 0, { decimals: 0 })}${props.units ?? ""}`}
                  </Text>
                </Show>
              </View>
            )}
          </For>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<CompassProps>> = {
  default: {"heading":0.733,"units":"m","pois":[{"id":"quest","bearing":0.9,"distance":240,"kind":"objective","icon":"star","label":"Quest"},{"id":"camp","bearing":0.15,"distance":85,"kind":"poi","icon":"flag","label":"Camp"},{"id":"foe","bearing":1.6,"distance":-1,"kind":"enemy","icon":"","label":"Enemy"},{"id":"ally","bearing":0.45,"distance":32,"kind":"ally","icon":"","label":"Mira","elevation":"above"},{"id":"cache","bearing":1.2,"distance":140,"kind":"loot","icon":"gem","label":"Cache","elevation":"below"}]},
  north: {"heading":0.05,"units":"m","pois":[{"id":"gate","bearing":6.1,"distance":1240,"kind":"objective","icon":"star","label":"Ninefold Gate"},{"id":"ping","bearing":0.4,"distance":58,"kind":"ping","icon":"","label":"Ping"}]},
};
