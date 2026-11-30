import { View, t } from "@origingame/engine/ui";
import "./spinner.en.strings.ts";

export interface SpinnerProps {
  class?: string;
  /** Its width and height, CSS px. Default 28. */
  size?: number;
  /** What a screen reader calls it; empty is Loading. */
  name: string;
}

/**
 * A ring that is always there and an arc that runs round it. `size` is
 * its width. A portrait or slot may override that size through `class`;
 * caller classes come after the explicit size and win.
 */
export function Spinner(props: SpinnerProps) {
  return (
    <View class={`@Layout.content size-[${props.size ?? 28}px] ${props.class ?? ""}`} role="progressbar" busy={true} label={props.name || t("component.spinner.name")}>
      <View class="size-full rounded-full border-heavy border-border border-t-accent animate-spin"/>
    </View>
  );
}

export const fixtures: Record<string, Partial<SpinnerProps>> = {
  default: {"size":28,"name":""},
};
