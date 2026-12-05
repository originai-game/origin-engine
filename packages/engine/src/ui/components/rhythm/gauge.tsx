import { For, Icon, Show, Text, View, formatNumber, t, packClass } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface RhythmGaugeProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** What it measures: life (the run fails at empty) or fever (a charge the player spends when full), on data-kind; any other word reads as life. Default "life". */
  kind?: string;
  /** How full as a 0..1 fraction, clamped, and shown as a percentage on its cap. */
  value: number;
  /** The screen edge it stands at, start or end (any other word reads as start): it leans toward the play field. Default "start". */
  side?: string;
  /** The game says life is low: the gauge turns to danger, its rim pulses and Danger shows under it. */
  danger: boolean;
  /** The game says the run is failed (life gone): Failed shows under it in place of Danger. */
  failed: boolean;
  /** The game says the charge is ready to spend: the gauge glows and Ready shows. */
  ready: boolean;
  /** The input that spends it as the game names it (Space, RB), on a key cap under it whatever the kind; empty hides the key cap. */
  key: string;
}

/**
 * The player's life in a run, or the fever charge they can spend, from
 * `value`, with the game's danger, failed and ready verdicts. A tall gauge
 * at a screen edge: its fill in figures on a cap at the top,
 * a bevelled housing cut into ten cells with a glowing line riding the
 * fill's edge, and an octagon emblem with the gauge's name at its foot:
 * the run's life (green; danger red with a glowing rim, Danger pulsing and
 * Failed in words) or its fever charge (pink; Ready and the key that spends
 * it). Its height is the space the page gives it. The game owns the value
 * and every verdict; read only.
 *
 * Also known as: life gauge, health bar, groove gauge, fever meter, clear gauge, power meter, overdrive meter.
 */
export function RhythmGauge(props: RhythmGaugeProps) {
  const slot = useDockedHudSlot();
  const full = () => (props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value);
  const fever = () => (props.kind ?? "life") === "fever";
  return (
    <View
      class={`@Layout.pane group/gauge flex-col items-center gap-2 h-full ${packClass("RhythmGauge", "frame")} ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      data-kind-fever={fever()}
      data-side-end={(props.side ?? "start") === "end"}
      data-danger={props.danger}
      data-ready={props.ready}
    >
      <Text class={`whitespace-nowrap px-2 ${packClass("RhythmGauge", "value")}`}>{`${formatNumber(full() * 100, { decimals: 0 })}%`}</Text>
      <View class={`relative @Layout.fill w-lg group-data-compact/gauge:w-md p-1 ${packClass("RhythmGauge", "housing")}`} data-danger={props.danger} data-ready={props.ready}>
        <View
          class={`relative size-full overflow-hidden ${packClass("RhythmGauge", "body")}`}
          role="meter"
          label={fever() ? t("rhythm.gauge.fever") : t("rhythm.gauge.life")}
          valueMin={0}
          valueMax={100}
          valueNow={full() * 100}
        >
          <View class={`absolute bottom-0 inset-x-0 ${packClass("RhythmGauge", "fill")}`} style={{ height: `${full() * 100}%` }} />
          <For each={Array.from({ length: 9 }, (_, i) => i)}>
            {(i) => <View class={`absolute inset-x-0 h-indicator -translate-y-1/2 ${packClass("RhythmGauge", "cell")}`} style={{ top: `${(i() + 1) * 10}%` }} />}
          </For>
          <Show when={full() > 0 && full() < 1}>
            <View class={`absolute inset-x-0 h-indicator translate-y-1/2 ${packClass("RhythmGauge", "edge")}`} style={{ bottom: `${full() * 100}%` }} />
          </Show>
        </View>
      </View>
      <View class={`size-xl group-data-compact/gauge:size-lg flex-row items-center justify-center ${packClass("RhythmGauge", "emblem")}`}>
        <Icon class="size-icon-xl group-data-compact/gauge:size-icon-lg" name={fever() ? "bolt" : "heart"} />
      </View>
      <Text class={`whitespace-nowrap ${packClass("Hud", "label")} ${packClass("RhythmGauge", "label")}`}>
        {fever() ? t("rhythm.gauge.fever") : t("rhythm.gauge.life")}
      </Text>
      <Show when={props.failed} fallback={
        <Show when={props.danger}>
          <Text role="status" class={`${packClass("RhythmGauge", "danger")} whitespace-nowrap ${packClass("Hud", "text")}`}>
            {t("rhythm.gauge.danger")}
          </Text>
        </Show>
      }>
        <Text role="status" class={`${packClass("RhythmGauge", "danger")} whitespace-nowrap ${packClass("Hud", "text")}`}>
          {t("rhythm.gauge.failed")}
        </Text>
      </Show>
      <Show when={props.ready}>
        <Text role="status" class={`${packClass("RhythmGauge", "ready")} whitespace-nowrap ${packClass("Hud", "text")}`}>
          {t("rhythm.gauge.ready")}
        </Text>
      </Show>
      <Show when={props.key !== ""}>
        <Text
          class={`max-w-pane-xs px-2 py-0.5 text-center ${packClass("RhythmGauge", "key")}`}
          data-ready={props.ready}
        >
          {props.key}
        </Text>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmGaugeProps>> = {
  default: {"kind":"life","value":0.78,"side":"start","danger":false,"failed":false,"ready":false,"key":""},
  fever: {"kind":"fever","value":0.92,"side":"end","danger":false,"failed":false,"ready":false,"key":"Space"},
  ready: {"kind":"fever","value":1,"side":"end","danger":false,"failed":false,"ready":true,"key":"Space"},
  danger: {"kind":"life","value":0.14,"side":"start","danger":true,"failed":false,"ready":false,"key":""},
  failed: {"kind":"life","value":0,"side":"start","danger":true,"failed":true,"ready":false,"key":""},
  overflow: {"kind":"fever","value":1.4,"side":"end","danger":false,"failed":false,"ready":true,"key":"Left Shoulder + Right Shoulder"},
};
