import { View, t } from "@origingame/engine/ui";
import "./spinner.en.strings.ts";

export interface SpinnerProps {
  class?: string;
  /** Its width and height, CSS px. Default the theme's `md` size. */
  size?: number;
  /** What a screen reader calls it; empty is Loading. */
  name: string;
}

/**
 * A ring that is always there and an arc that runs round it. `size` is
 * its width. A portrait or slot may override the default size through
 * `class`; an explicit `size` is a style and wins over classes.
 */
export function Spinner(props: SpinnerProps) {
  return (
    <View class={`@Layout.content ${props.size === undefined ? "size-md" : ""} ${props.class ?? ""}`} style={props.size === undefined ? undefined : { width: `${props.size}px`, height: `${props.size}px` }} role="progressbar" busy={true} label={props.name || t("component.spinner.name")}>
      <View class="size-full rounded-full border-heavy border-border border-t-accent animate-spin"/>
    </View>
  );
}

export const fixtures: Record<string, Partial<SpinnerProps>> = {
  default: {"size":28,"name":""},
};
