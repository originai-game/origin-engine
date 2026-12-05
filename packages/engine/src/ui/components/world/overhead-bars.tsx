import { For, Show, View, packClass, t } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import "./world.en.strings.ts";

export interface OverheadBar {
  /** Its key: a bar keeps its node while it stays in the list. */
  id: string;
  /** The unit, by its bits (0: at, a world point x y z). */
  entity: number;
  /** A world point x y z without an entity, in world units; a missing or unreadable part is 0. */
  at: string;
  /** Its health out of max, in the game's own units. */
  value: number;
  /** Full health, in the same units as value; zero or less draws the bar empty. */
  max: number;
  /** Whose it is: own (green, also empty or any other word), ally (blue), enemy (red) or neutral (yellow). */
  side?: string;
  /** A thin resource line under the health (mana, energy), out of resourceMax. Default 0. */
  resource?: number;
  /** The resource's full amount; 0 or omitted draws no resource line. */
  resourceMax?: number;
}

export interface OverheadBarsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The units' bars, keyed rows of { id, entity, at, value, max, side, resource, resourceMax }: entity the unit by its bits (0: at, a world point x y z); value its health out of max; side whose it is, own (green), ally (blue), enemy (red) or neutral (yellow); resource out of resourceMax a thin line under the health (mana, energy), resourceMax 0 draws none. */
  bars?: ReadonlyArray<OverheadBar>;
  /** World units over each unit's point (its head). Default 0. */
  height?: number;
  /** Distance in world units at which bars are drawn at scale 1 (nearer is larger); zero or omitted turns distance scaling off. */
  scaleAt?: number;
  /** Minimum world-distance scale when `scaleAt` is set. Default 0.5. */
  scaleMin?: number;
  /** Maximum world-distance scale when `scaleAt` is set. Default 1.5. */
  scaleMax?: number;
  /** Hidden beyond this distance from the camera, in world units; zero or omitted is unlimited. */
  maxDistance?: number;
}

function parsePoint(at: string): [number, number, number] {
  const parts = (at || "0 0 0").trim().split(/\s+/).map(Number);
  return [
    Number.isFinite(parts[0]) ? parts[0]! : 0,
    Number.isFinite(parts[1]) ? parts[1]! : 0,
    Number.isFinite(parts[2]) ? parts[2]! : 0,
  ];
}

/**
 * Shows the health of many units at once, each over its head, from `bars`
 * giving each unit's health, side and an optional mana or energy line.
 * A health bar over every unit: a thick dark-rimmed well cut in quarters,
 * the fill in the side's colour with a draining trail ghost, and an
 * optional resource line under it, each anchored over its own unit and
 * grouped in one list. Read only.
 *
 * Also known as: health bars, unit health bars, floating health bars, hp bars, squad bars, overhead health.
 */
export function OverheadBars(props: OverheadBarsProps) {
  const height = () => props.height ?? 0;
  return (
    <View class={`@container/overhead-bars ${props.class ?? ""}`} role="group" label={t("world.bars.name")}>
      <For each={props.bars ?? []} key={(b) => b.id}>
        {(b) => {
          const anchor = () => (b().entity ? (b().entity as Entity) : parsePoint(b().at));
          const share = () => (b().max > 0 ? Math.min(Math.max(b().value / b().max, 0), 1) : 0);
          const resourceShare = () =>
            (b().resourceMax ?? 0) > 0
              ? Math.min(Math.max((b().resource ?? 0) / (b().resourceMax ?? 1), 0), 1)
              : 0;
          return (
            <View
              anchor={anchor()}
              lift={[0, height(), 0]}
              occlusion="fade"
              declutter="stack"
              scaleAt={props.scaleAt}
              scaleMin={props.scaleMin}
              scaleMax={props.scaleMax}
              maxDistance={props.maxDistance}
              class="-translate-x-1/2 pointer-events-none flex-col items-center gap-y-0.5"
            >
              <View class={`relative h-meter-thick w-4xl max-w-full overflow-hidden ${packClass("OverheadBars", "track")}`}>
                <View
                  class={`absolute start-0 top-0 h-full ${packClass("OverheadBars", "trail")} ${packClass("Bar", "ghost")} ${packClass("Bar", "trail")}`}
                  style={{ width: `${share() * 100}%` }}
                />
                <View
                  class={`absolute start-0 top-0 h-full ${packClass("OverheadBars", "health")} ${packClass("Bar", "fill")}`}
                  data-ally={b().side === "ally"}
                  data-enemy={b().side === "enemy"}
                  data-neutral={b().side === "neutral"}
                  style={{ width: `${share() * 100}%` }}
                />
                <View class={`absolute top-0 bottom-0 start-1/4 ${packClass("Bar", "tick")}`} />
                <View class={`absolute top-0 bottom-0 start-1/2 ${packClass("Bar", "tick")}`} />
                <View class={`absolute top-0 bottom-0 start-3/4 ${packClass("Bar", "tick")}`} />
              </View>
              <Show when={(b().resourceMax ?? 0) > 0}>
                <View class={`relative h-meter-lg w-4xl max-w-full overflow-hidden ${packClass("OverheadBars", "track")}`}>
                  <View
                    class={`absolute start-0 top-0 h-full ${packClass("OverheadBars", "resource")} ${packClass("Bar", "fill")}`}
                    style={{ width: `${resourceShare() * 100}%` }}
                  />
                </View>
              </Show>
            </View>
          );
        }}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<OverheadBarsProps>> = {
  default: {"height":2,"bars":[{"id":"a","entity":0,"at":"-1 0 0","value":90,"max":100,"side":"own","resource":70,"resourceMax":100},{"id":"b","entity":0,"at":"1 0 0","value":24,"max":100,"side":"ally","resource":35,"resourceMax":100}]},
  sides: {"height":2,"bars":[{"id":"o","entity":0,"at":"-3 0 0","value":100,"max":100,"side":"own","resource":0,"resourceMax":0},{"id":"a","entity":0,"at":"-1 0 0","value":70,"max":100,"side":"ally","resource":0,"resourceMax":0},{"id":"e","entity":0,"at":"1 0 0","value":45,"max":100,"side":"enemy","resource":0,"resourceMax":0},{"id":"n","entity":0,"at":"3 0 0","value":88,"max":100,"side":"neutral","resource":0,"resourceMax":0}]},
  low: {"height":2,"bars":[{"id":"l","entity":0,"at":"0 0 0","value":12,"max":100,"side":"enemy","resource":0,"resourceMax":0}]},
};
