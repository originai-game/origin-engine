import { View, packClass, t } from "@origingame/engine/ui";
import "./spinner.en.strings.ts";

export type SpinnerSize = "xs" | "sm" | "md" | "lg";

const SIZE: Record<SpinnerSize, string> = {
  xs: "size-icon-sm",
  sm: "size-icon-lg",
  md: "size-lg",
  lg: "size-xxl",
};

export interface SpinnerProps {
  /** Named density-scaled size: `xs`, `sm`, `md` (default) or `lg`. */
  size?: SpinnerSize | undefined;
  /** Surface context: `"default"` (default) on a panel; `"stage"` straight over the scene or a dark veil. */
  tone?: "default" | "stage" | undefined;
  /** What a screen reader calls it; empty defaults to Loading. */
  name?: string | undefined;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * Tells the player something is loading or being waited on, with an optional
 * name a screen reader announces. A game loader, not a web ring: a sunk
 * track, a gold arc running round it, a counter-turning inner arc and the
 * motif's diamond breathing at its core (`Spinner.track`, `Spinner.arc`,
 * `Spinner.inner`, `Spinner.core`).
 *
 * Also known as: loader, loading indicator, busy indicator, throbber, wait icon, loading ring.
 */
export function Spinner(props: SpinnerProps) {
  const size = () => props.size ?? "md";
  const stage = () => (props.tone === "stage" ? "stage" : undefined);
  return (
    <View
      class={`@Layout.content relative items-center justify-center ${SIZE[size()]} ${props.class ?? ""}`}
      role="progressbar"
      busy={true}
      label={props.name || t("component.spinner.name")}
    >
      <View class={`absolute inset-0 ${packClass("Spinner", "track", stage())}`} />
      <View class={`absolute inset-0 ${packClass("Spinner", "arc")}`} />
      <View class={`absolute inset-1/5 ${packClass("Spinner", "inner")}`} />
      <View class={`size-1/4 ${packClass("Spinner", "core")}`} />
    </View>
  );
}

export const fixtures: Record<string, Partial<SpinnerProps>> = {
  default: { size: "lg", name: "Loading the season" },
  xs: { size: "xs", name: "" },
  sm: { size: "sm", name: "" },
  md: { size: "md", name: "" },
  stage: { size: "lg", tone: "stage", name: "" },
};
