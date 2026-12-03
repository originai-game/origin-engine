import { Icon, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import { HudBar } from "./bar";
import { HudPlate } from "./hud-plate";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./stat-bar.en.strings.ts";

export interface StatBarProps {
  value: number;
  max?: number;
  kind?: string;
  /** Value per block; zero leaves one continuous track. */
  segment?: number;
  shield?: number;
  shieldMax?: number;
  /** Additional healing, previewed past the fill. */
  heal?: number;
  /** Absolute recoverable value, behind the fill. */
  recoverable?: number;
  ghost?: number;
  label?: string;
  icon?: string;
  showValue?: boolean;
  valueInside?: boolean;
  valueText?: string;
  /** Health warning threshold. Default 0.3. */
  low?: number;
  /** Health critical threshold. Default 0.15. */
  critical?: number;
  bare?: boolean;
  name?: string;
  /** Extra classes, last on the root. */
  class?: string | undefined;
}

/**
 * A labelled stat on a tactical HUD plate (bare: none), as wide as its
 * contents: its icon, short name, a segmented bar of a readable width with
 * the trailing chunk of a hit, and its figure large after it, popping as it
 * changes. All track geometry is HudBar's.
 */
export function StatBar(props: StatBarProps) {
  const slot = useDockedHudSlot();
  const max = () => props.max ?? 1;
  const fraction = () => max() > 0 ? Math.min(Math.max(props.value / max(), 0), 1) : 0;
  const critical = () => (props.kind ?? "health") === "health" && fraction() <= (props.critical ?? 0.15);
  const low = () => (props.kind ?? "health") === "health" && fraction() <= (props.low ?? 0.3) && !critical();
  const text = () => props.valueText || t("component.stat-bar.value", { value: props.value, max: max() });
  const body = () => (
    <>
      <Show when={props.icon}><Icon class="size-icon-lg @Layout.content text-shadow-tag" name={props.icon} /></Show>
      <Show when={props.label}>
        <Text class={`@Layout.text ${packClass("StatBar", "label-type")} ${packClass("StatBar", "label")}`}>{props.label}</Text>
      </Show>
      <HudBar
        class="w-6xl max-w-full shrink" value={props.value} max={max()} kind={props.kind}
        ghost={props.ghost} segment={props.segment} heal={props.heal} recoverable={props.recoverable}
        shield={props.shield} shieldMax={props.shieldMax} low={critical()} tone={low() ? "warn" : undefined}
        name={props.name || props.label || t("component.stat-bar.health")}
        thick showValue={props.showValue && props.valueInside} valueAtEnd valueText={text()}
      />
      <Show when={props.showValue && !props.valueInside}>
        <Text class={`@Layout.content whitespace-nowrap ${packClass("StatBar", "value-type")} ${packClass("StatBar", "value")}`} cue="pop" cueKey={props.value}>{text()}</Text>
      </Show>
    </>
  );
  return (
    <View class={`@container/stat-bar group/stat @Layout.text ${packClass("StatBar", "root")} ${packClass("StatBar", "frame")} ${props.class ?? ""}`} data-compact={slot?.().compact} data-low={low()} data-critical={critical()} data-bare={props.bare}>
      <Show
        when={props.bare}
        fallback={
          <HudPlate variant="tactical" row class={`gap-1.5 ${packClass("StatBar", "body")}`}>
            {body()}
          </HudPlate>
        }
      >
        <View class={`flex-row items-center gap-1.5 ${packClass("StatBar", "body")}`}>{body()}</View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<StatBarProps>> = {
  default: {"value":72,"max":100,"kind":"health","segment":25,"shield":60,"shieldMax":100,"heal":12,"recoverable":0,"label":"HP","icon":"heart","showValue":true,"valueInside":false,"valueText":"","low":0.3,"critical":0.15,"bare":false,"name":""},
  stamina: {"value":64,"max":100,"kind":"stamina","segment":20,"ghost":80,"label":"Stamina","icon":"bolt","showValue":true,"valueInside":false},
  low: {"value":26,"max":100,"kind":"health","segment":25,"ghost":41,"label":"HP","icon":"heart","showValue":true,"valueInside":false},
  bare: {"value":18,"max":100,"kind":"health","segment":0,"label":"HP","icon":"heart","showValue":true,"valueInside":true,"low":0.3,"critical":0.15,"bare":true},
};
