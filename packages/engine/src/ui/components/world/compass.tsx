import { For, Icon, Show, Text, View, formatNumber, packClass, t, useHudSlot } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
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

/**
 * Frameless performance-optimized horizon compass strip: renders ONLY the
 * ~9 ticks and visible POIs inside the active 120° bearing window instead of
 * translating 128+ offscreen DOM nodes every frame. Read only.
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
      <View class="flex-col items-center relative z-1 -mb-1">
        <Text class={`py-0 px-1.5 rounded-control ${packClass("Compass", "heading")} bg-stage/90 text-stage-fg text-shadow-lift`}>
          {degText()}
        </Text>
      </View>
      <View class={`relative w-full h-3xl overflow-hidden mask-[linear-gradient(to_right,transparent,black_14%,black_86%,transparent)] ${packClass("Hud", "text")}`}>
        <View class="absolute inset-x-0 top-0 h-xxl bg-gradient-to-b from-stage/85 via-stage/65 to-transparent pointer-events-none" />
        <View class={`absolute inset-x-0 top-panel h-line ${packClass("Compass", "horizon")}`} />
        <For each={visibleTicks()} key={(tk) => tk.deg}>
          {(tk) => (
            <>
              <Show when={tk().cardinal}>
                <Text
                  class={`absolute top-0 -translate-x-1/2 whitespace-nowrap text-shadow-lift ${tk().cardinal?.cardinal ? `${packClass("Compass", "cardinal")} text-stage-fg` : `${packClass("Compass", "intercardinal")} text-stage-muted`}`}
                  style={{ left: `${tk().leftPct}%`, opacity: tk().labelOpacity }}
                >
                  {t(tk().cardinal!.key)}
                </Text>
              </Show>
              <View
                class={tk().major ? `absolute top-panel w-line-thick h-dot-lg -translate-x-1/2 ${packClass("Compass", "tick-major")}` : `absolute top-xl w-line h-dot-xs -translate-x-1/2 ${packClass("Compass", "tick")}`}
                style={{ left: `${tk().leftPct}%` }}
              />
            </>
          )}
        </For>
        <For each={visiblePois()} key={(item) => item.poi.id}>
          {(item) => (
            <View
              class="absolute flex-col items-center gap-y-0.5 top-xl -translate-x-1/2"
              label={item().poi.label}
              style={{ left: `${item().leftPct}%` }}
            >
              <Show when={item().poi.elevation === "above"}>
                <View class={`size-dot-xs ${packClass("Compass", "above")}`} />
              </Show>
              <Show when={(item().poi.icon ?? "") !== ""} fallback={
                <View class={`size-dot-lg m-0.25 ${packClass("Compass", "pip", item().poi.kind)}`} />
              }>
                <Icon class={`size-icon-xs text-shadow-lift ${packClass("Compass", "icon", item().poi.kind)}`} name={item().poi.icon} />
              </Show>
              <Show when={item().poi.elevation === "below"}>
                <View class={`size-dot-xs ${packClass("Compass", "below")}`} />
              </Show>
              <Show when={(item().poi.distance ?? -1) >= 0}>
                <Text class={`px-1 py-0 rounded-control text-2xs font-bold tabular-nums text-shadow-lift whitespace-nowrap ${packClass("Compass", "distance")} bg-stage/90 text-stage-fg`}>
                  {`${formatNumber(item().poi.distance ?? 0, { decimals: 0 })}${props.units ?? ""}`}
                </Text>
              </Show>
            </View>
          )}
        </For>
        <View class={`absolute top-xl bottom-0 left-1/2 -translate-x-1/2 w-line-thick ${packClass("Compass", "needle")}`} />
        <View class={`absolute top-xxl left-1/2 -translate-x-1/2 -translate-y-1/2 size-dot-lg ${packClass("Compass", "caret")}`} />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<CompassProps>> = {
  default: {"heading":0.733,"units":"m","pois":[{"id":"quest","bearing":0.9,"distance":240,"kind":"objective","icon":"star","label":"Quest"},{"id":"camp","bearing":0.15,"distance":85,"kind":"poi","icon":"flag","label":"Camp"},{"id":"foe","bearing":1.6,"distance":-1,"kind":"enemy","icon":"","label":"Enemy"}]},
};
