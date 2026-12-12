import { Show, Text, View, useViewport } from "@origingame/engine/ui";
import { Gauge } from "@origingame/engine/ui/controls";

export interface HudProps {
  /** The car's speed, whole km/h. */
  kmh: number;
  /** The gear a car with a gearbox is in (`"R"`, `"N"`, `"3"`); empty for a car without one. */
  gear?: string;
  /** Its revs as a share of the limit, 0 to 1. */
  revs?: number;
  /** The rev dial's name (`Gear`). */
  gearLabel?: string;
}

/** Stack the dials along the edge on small displays, clear of the chase camera's centre. */
export function Hud(props: HudProps) {
  const viewport = useViewport();
  const small = () => viewport().width < 860 || viewport().height < 500;
  return (
    <View class={`absolute inset-0 justify-end items-end pointer-events-none ${small() ? "pr-hud-3 pb-hud-3" : "pr-hud-6 pb-hud-6"}`}>
      <View class={small() ? "flex-col items-center gap-y-1" : "flex-row items-end gap-x-3"}>
        <Show when={props.gear}>
          <Gauge class={small() ? "size-16" : "size-24"} value={props.revs ?? 0} max={1} redline={0.9} thickness={small() ? 3 : 5} label={props.gearLabel} valueText={props.gear} fillClass="border-accent-ink">
            <View class="flex-col items-center gap-y-1.5">
              <Text class={`font-mono font-bold tabular-nums text-trim text-fg-strong text-shadow-sm ${small() ? "text-xl" : "text-3xl"}`}>{props.gear}</Text>
              <Text class="text-[10px] font-semibold tracking-[0.2em] uppercase text-trim text-fg-muted">{props.gearLabel}</Text>
            </View>
          </Gauge>
        </Show>
        <Gauge class={small() ? "size-24" : ""} fillClass="border-accent-ink" valueClass={small() ? "text-3xl font-bold" : undefined} thickness={small() ? 4 : 6} value={props.kmh} max={240} unit="km/h" />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudProps>> = {
  default: { kmh: 42 },
  geared: { kmh: 128, gear: "3", revs: 0.72, gearLabel: "Gear" },
  redline: { kmh: 196, gear: "4", revs: 0.96, gearLabel: "Gear" },
};
