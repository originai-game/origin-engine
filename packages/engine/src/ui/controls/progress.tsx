import { View, packClass } from "@origingame/engine/ui";

export type ProgressSize = "sm" | "md" | "lg";

const TRACK_SIZE: Record<ProgressSize, string> = {
  sm: "h-meter-thin",
  md: "h-meter",
  lg: "h-meter-lg",
};

export interface ProgressProps {
  /** How far the work is, as a percentage from 0 to 100 (clamped): NSH base's and gpui-base's range. */
  value: number;
  /** The extent is unknown (connecting, preparing): screen readers hear no value, and an animated sliding bar sweeps across the track. */
  indeterminate?: boolean | undefined;
  /** Track height step: `"sm"`, `"md"` (default), or `"lg"`. */
  size?: ProgressSize | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** What screen readers say is in progress. */
  label?: string | undefined;
}

/**
 * A linear progress bar (`Progress`): supports `sm`/`md`/`lg` thickness and a
 * smooth sliding shimmer sweep while `indeterminate`.
 */
export function Progress(props: ProgressProps) {
  const size = () => props.size ?? "md";
  const percent = () => (Number.isFinite(props.value) ? Math.min(Math.max(props.value, 0), 100) : 0);
  return (
    <View
      role="progressbar"
      label={props.label}
      valueMin={props.indeterminate ? undefined : 0}
      valueMax={props.indeterminate ? undefined : 100}
      valueNow={props.indeterminate ? undefined : percent()}
      busy={props.indeterminate}
      class={`relative overflow-hidden ${packClass("Progress", "track", size())} ${TRACK_SIZE[size()]} ${props.class ?? ""}`}
    >
      <View
        class={`h-full min-w-dot-lg ${packClass("Progress", "fill")} ${packClass("Bar", "fill")} data-empty:hidden ${props.indeterminate ? `w-1/3 bg-linear-to-r from-accent/60 via-accent to-accent/60 animate-shimmer ${packClass("Progress", "indeterminate")}` : ""}`}
        data-empty={!props.indeterminate && percent() <= 0}
        style={props.indeterminate ? undefined : { width: `${percent()}%` }}
      />
    </View>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ProgressProps>> = {
  empty: { value: 0 },
  third: { value: 33 },
  full: { value: 100 },
  large: { value: 68, size: "lg" },
  indeterminate: { value: 0, indeterminate: true, label: "Connecting" },
};
