import { Show, Text, View } from "@origingame/engine/ui";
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

/** The dials, bottom right, 24 px inside the HUD insets: the revs with the gear in them, for a car with a gearbox, and the speed. */
export function Hud(props: HudProps) {
  return (
    <View class="absolute inset-0 justify-end items-end pr-hud-6 pb-hud-6 pointer-events-none">
      <View class="flex-row items-end gap-x-3">
        <Show when={props.gear}>
          <Gauge class="size-24" value={props.revs ?? 0} max={1} redline={0.9} thickness={5} label={props.gearLabel}>
            <View class="flex-col items-center gap-y-1.5">
              <Text class="font-mono text-3xl font-bold tabular-nums text-trim text-fg-strong text-shadow-sm">{props.gear}</Text>
              <Text class="text-[10px] font-semibold tracking-[0.2em] uppercase text-trim text-fg-muted">{props.gearLabel}</Text>
            </View>
          </Gauge>
        </Show>
        <Gauge value={props.kmh} max={240} unit="km/h" />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudProps>> = {
  default: { kmh: 42 },
  geared: { kmh: 128, gear: "3", revs: 0.72, gearLabel: "Gear" },
  redline: { kmh: 196, gear: "4", revs: 0.96, gearLabel: "Gear" },
};
