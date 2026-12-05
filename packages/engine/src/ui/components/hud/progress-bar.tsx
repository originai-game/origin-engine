import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./progress-bar.en.strings.ts";

export interface ProgressBarProps {
  /** Classes merged after its own: a bar inside another surface takes the next layer (`bg-layer-3`). */
  class?: string | undefined;
  /** Done, 0 to 1; the fill and the percent hold it to that range. */
  value: number;
  /** A paler fill ahead of value (downloaded ahead of installed), 0 to 1; 0 or unset is none; hidden while indeterminate. */
  buffer?: number;
  /** A caption over it at the start, also its accessible name; empty is none (a screen reader then calls it Progress). */
  label?: string;
  /** The value in words at the end; empty is the percent. */
  valueText?: string;
  /** Show the value at the end (never while indeterminate). Default false. */
  showValue?: boolean;
  /** Working with no known value: a band sweeps along the track. */
  indeterminate?: boolean;
  /** The fill's tone: primary (empty), success, warn, danger or info. */
  tone?: string;
}

/**
 * How far along a task is (a download, an install, a craft or a load): a
 * bar filled to `value`, 0 to 1, with an optional caption and percent.
 * The bar fills the width its container gives it: a caption over it at the
 * start and its value in words at the end, a paler buffer ahead of the
 * fill in a dark well with one lit rim, thinner than a vital's; with no
 * known value a band sweeps the track instead. It sits on a HUD plate,
 * so its words read over any scene. The style's lean (skewX) and the
 * fill's sheen have no TSX surface: the lean is dropped and the sweeping
 * band carries the shimmer.
 *
 * Also known as: loading bar, progress meter, download bar, completion bar, install progress, percent bar.
 */
export function ProgressBar(props: ProgressBarProps) {
  const percent = () => `${formatNumber(Math.min(Math.max(props.value, 0), 1) * 100, { decimals: 0 })}%`;
  return (
    <View
      class={`group/progress flex-col w-full @Layout.text gap-y-1 ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tight")} ${props.class ?? ""}`}
      role="progressbar"
      label={(props.label ?? "") !== "" ? props.label : t("component.progress-bar.name")}
      valueMin={0}
      valueMax={100}
      valueNow={props.value * 100}
      valueText={(props.valueText ?? "") !== "" ? props.valueText : percent()}
      busy={props.indeterminate}
      data-indeterminate={props.indeterminate}
      data-tone-success={(props.tone ?? "") === "success"}
      data-tone-warn={(props.tone ?? "") === "warn"}
      data-tone-danger={(props.tone ?? "") === "danger"}
      data-tone-info={(props.tone ?? "") === "info"}
    >
      <Show when={(props.label ?? "") !== "" || props.showValue}>
        <View class="flex-row items-end">
          <Show when={(props.label ?? "") !== ""}>
            <Text class={`@Layout.fill ${packClass("ProgressBar", "label")} whitespace-nowrap truncate`}>{props.label}</Text>
          </Show>
          <Show when={props.showValue && !props.indeterminate}>
            <Text class={`@Layout.content ${packClass("ProgressBar", "value")} whitespace-nowrap`}>{(props.valueText ?? "") !== "" ? props.valueText : percent()}</Text>
          </Show>
        </View>
      </Show>
      <View class={`relative w-full h-meter ${packClass("ProgressBar", "track")} overflow-hidden`}>
        <Show when={!props.indeterminate}>
          <View
            class={`absolute start-0 top-0 h-full ${packClass("ProgressBar", "ghost")}`}
            style={{ width: `${Math.min(Math.max(props.buffer ?? 0, 0), 1) * 100}%` }}
          />
        </Show>
        <View
          class={`absolute start-0 top-0 h-full ${packClass("ProgressBar", "fill")} ${packClass("Bar", "fill")} ${packClass("ProgressBar", "fill-tone")}`}
          style={{ width: `${(props.indeterminate ? 0.36 : Math.min(Math.max(props.value, 0), 1)) * 100}%` }}
        />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ProgressBarProps>> = {
  default: {"value":0.42,"buffer":0.6,"label":"Downloading","valueText":"","showValue":true,"indeterminate":false,"tone":""},
  indeterminate: {"value":0,"buffer":0,"label":"Working","valueText":"","showValue":false,"indeterminate":true,"tone":""},
  success: {"value":1,"buffer":1,"label":"Installed","valueText":"","showValue":true,"indeterminate":false,"tone":"success"},
  danger: {"value":0.3,"buffer":0.3,"label":"Failed","valueText":"","showValue":true,"indeterminate":false,"tone":"danger"},
};
