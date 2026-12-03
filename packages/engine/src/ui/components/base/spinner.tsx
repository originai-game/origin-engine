import { View, packClass, t } from "@origingame/engine/ui";
import "./spinner.en.strings.ts";

export type SpinnerSize = "xs" | "sm" | "md" | "lg";

const SIZE: Record<SpinnerSize, string> = {
  xs: "size-icon-sm",
  sm: "size-icon",
  md: "size-md",
  lg: "size-lg",
};

export interface SpinnerProps {
  /** Named density-scaled size: `xs`, `sm`, `md` (default) or `lg`. */
  size?: SpinnerSize | undefined;
  /** Surface context: `"default"` uses theme accent on surfaces; `"stage"` uses stage-safe bright ring over dark veils. */
  tone?: "default" | "stage" | undefined;
  /** What a screen reader calls it; empty defaults to Loading. */
  name?: string | undefined;
  class?: string | undefined;
}

/**
 * A spinning progress ring sized by theme tokens and styled by the active pack
 * (`Spinner.ring` and `Spinner.ring.<size>`).
 */
export function Spinner(props: SpinnerProps) {
  const size = () => props.size ?? "md";
  return (
    <View
      class={`@Layout.content flex items-center justify-center ${SIZE[size()]} ${props.class ?? ""}`}
      role="progressbar"
      busy={true}
      label={props.name || t("component.spinner.name")}
    >
      <View
        class={`size-full ${packClass("Spinner", "arc")} ${packClass("Spinner", "ring", size())} ${props.tone === "stage" ? "border-stage-border border-t-stage-fg" : ""}`}
      />
    </View>
  );
}

export const fixtures: Record<string, Partial<SpinnerProps>> = {
  default: { size: "md", name: "" },
  xs: { size: "xs", name: "" },
  sm: { size: "sm", name: "" },
  lg: { size: "lg", name: "" },
};
