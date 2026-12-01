import { View, packClass } from "@origingame/engine/ui";

export type MeterRegion = "optimum" | "suboptimum" | "poor";
export type MeterSize = "sm" | "md" | "lg";

const TRACK_SIZE: Record<MeterSize, string> = {
  sm: "h-meter-thin",
  md: "h-meter",
  lg: "h-meter-lg",
};

export interface MeterProps {
  value: number;
  /** The range; default 0 to 1. */
  min?: number | undefined;
  max?: number | undefined;
  /** Where the value lies against the meter's optimum: dressed via `Meter.fill.<region>`. */
  region?: MeterRegion | undefined;
  /** Track height step: `"sm"`, `"md"` (default), or `"lg"`. */
  size?: MeterSize | undefined;
  class?: string | undefined;
  label?: string | undefined;
}

/**
 * A track whose fill wears its region's pack slot (`Meter.track` and
 * `Meter.fill.{optimum,suboptimum,poor}`).
 */
export function Meter(props: MeterProps) {
  const size = () => props.size ?? "md";
  const region = () => props.region ?? "optimum";
  const min = () => (Number.isFinite(props.min) ? props.min! : 0);
  const max = () => (Number.isFinite(props.max) ? props.max! : 1);
  const value = () => (Number.isFinite(props.value) ? props.value : min());
  const fraction = () => (max() > min() ? Math.min(Math.max((value() - min()) / (max() - min()), 0), 1) : 0);
  return (
    <View
      role="meter"
      label={props.label}
      valueMin={min()}
      valueMax={max()}
      valueNow={value()}
      class={`relative overflow-hidden ${packClass("Meter", "track")} ${TRACK_SIZE[size()]} ${props.class ?? ""}`}
      data-region={region()}
    >
      <View
        class={`h-full min-w-dot-lg ${packClass("Meter", "fill", region())} ${packClass("Bar", "fill")} data-empty:hidden`}
        data-empty={fraction() <= 0}
        style={{ width: `${fraction() * 100}%` }}
      />
    </View>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<MeterProps>> = {
  optimum: { value: 0.8 },
  suboptimum: { value: 0.5, region: "suboptimum" },
  poor: { value: 0.2, region: "poor" },
};
