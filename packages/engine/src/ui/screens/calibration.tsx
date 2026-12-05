import { Icon, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../controls/badge";
import { Button } from "../controls/button";
import { Panel } from "../controls/panel";
import { Slider } from "../controls/slider";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./calibration.en.strings.ts";

export interface CalibrationScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The step shown: brightness, offset or controller (its primary button reads Done instead of Next). */
  step: string;
  /** The gamma's adjustment, a 0..1 fraction shown as a percentage (two-way). */
  brightness: number;
  /** The audio offset in milliseconds, -200 to 200 in steps of 1 (two-way). */
  offset: number;
  /** Taps measured so far, a count on a badge; each change pulses the beat. */
  taps: number;
  /** The sticks' dead zone, a 0..0.5 fraction of the stick's travel shown as a percentage (two-way). */
  deadZone: number;
  /** The brightness slider stepped (onBrightness), the value clamped to 0 to 1. */
  onBrightness?: (e: UiEvent, value: number) => void;
  /** The offset slider stepped (onOffset), the value clamped to -200 to 200 ms. */
  onOffset?: (e: UiEvent, value: number) => void;
  /** The dead-zone slider stepped (onDeadZone), the value clamped to 0 to 0.5. */
  onDeadZone?: (e: UiEvent, value: number) => void;
  /** Content in the test area, replacing the step's built-in test pattern; absent: that pattern. */
  test?: (() => JSX.Element) | undefined;
  /** Fires on Back or the `back` action; the key is never given. */
  onBack?: (e: UiEvent, key?: string) => void;
  /** Fires on Done, shown on the controller step; the key is never given. */
  onDone?: (e: UiEvent, key?: string) => void;
  /** Fires on the offset step's Start the beat button; the key is never given. */
  onMeasure?: (e: UiEvent, key?: string) => void;
  /** Fires on Next, shown on every step but controller; the key is never given. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** Fires on the offset step's Tap button, each tap in time with the beat; the key is never given. */
  onTap?: (e: UiEvent, key?: string) => void;
}

function StepPill(props: { index: number; label: string; active: boolean; done: boolean }) {
  return (
    <View
      class="group/step flex-row items-center gap-x-sm font-display text-xl font-bold text-fg-muted @max-md/calibration-body:tracking-md data-on:text-fg @max-md/calibration-body:data-on:@Layout.text"
      data-on={props.active}
      data-done={props.done}
    >
      <View class="items-center justify-center inset-ring-hairline inset-ring-border text-lg size-lg clip-hex transition duration-control bg-well group-data-on/step:bg-accent group-data-on/step:text-accent-fg group-data-on/step:shadow-glow-sm group-data-done/step:bg-success group-data-done/step:text-success-fg">
        <Show when={!props.done} fallback={<Icon class="size-icon-sm" name="check" />}>
          <Text class="tabular-nums font-bold whitespace-nowrap">{props.index}</Text>
        </Show>
      </View>
      <Text class="whitespace-nowrap @max-md/calibration-body:hidden @max-md/calibration-body:group-data-on/step:flex @max-md/calibration-body:group-data-on/step:@Layout.text @max-md/calibration-body:group-data-on/step:truncate">
        {props.label}
      </Text>
    </View>
  );
}

/**
 * Walks the player through setting brightness, audio offset and stick dead
 * zone: given the step, the three values and the taps measured so far.
 * Calibration in three steps: brightness (gamma), the audio offset measured
 * from taps, and the controller's dead zone, each with its themed Slider,
 * visual test pattern fallback, and step progress. The game owns the values
 * and writes them back from the events.
 *
 * Also known as: brightness calibration, gamma setup, audio latency, input lag test, dead zone setup, first run setup, display calibration.
 */
export function CalibrationScreen(props: CalibrationScreenProps) {
  return (
    <ScreenStage
      stageClass="@container/calibration-stage"
      screen="calibration"
      glass
      measure="lg"
      class={props.class}
      mainClass="@container/calibration-body items-center justify-center"
      onAction={{ back: (e) => props.onBack?.(e) }}
      footer={() => (
        <ScreenFooter
          hints={[
            { action: "confirm", label: props.step === "controller" ? t("screen.calibration.done") : t("screen.calibration.next") },
            { action: "back", label: t("screen.common.back") },
          ]}
        />
      )}
    >
      <Panel
        class="w-full disabled:text-fg-subtle"
        bodyClass="gap-y-4"
        footer={() => (
          <View class="flex-row flex-wrap items-center justify-between w-full gap-2">
            <Button size="lg" class="min-w-4xl @max-md/calibration-body:@Layout.action" onPress={(e) => props.onBack?.(e)}>
              <Text>{t("screen.common.back")}</Text>
            </Button>
            <Show
              when={props.step === "controller"}
              fallback={
                <Button variant="primary" size="lg" class="min-w-4xl @max-md/calibration-body:@Layout.action" onPress={(e) => props.onNext?.(e)}>
                  <Text>{t("screen.calibration.next")}</Text>
                </Button>
              }
            >
              <Button variant="primary" size="lg" class="min-w-4xl @max-md/calibration-body:@Layout.action" onPress={(e) => props.onDone?.(e)}>
                <Text>{t("screen.calibration.done")}</Text>
              </Button>
            </Show>
          </View>
        )}
      >
        <View class="flex-row items-center gap-x-sm">
          <StepPill index={1} label={t("screen.calibration.brightness")} active={props.step === "brightness"} done={props.step !== "brightness"} />
          <View class="@Layout.fill h-line bg-border" role="separator" />
          <StepPill index={2} label={t("screen.calibration.offset")} active={props.step === "offset"} done={props.step === "controller"} />
          <View class="@Layout.fill h-line bg-border" role="separator" />
          <StepPill index={3} label={t("screen.calibration.controller")} active={props.step === "controller"} done={false} />
        </View>
        <View class={`min-h-5xl p-lg items-center justify-center ${packClass("Calibration", "test")}`}>
          <Show
            when={props.test}
            fallback={
              <Show
                when={props.step === "brightness"}
                fallback={
                  <Show
                    when={props.step === "offset"}
                    fallback={
                      <View class="items-center justify-center gap-y-2">
                        <View class="size-4xl rounded-full bg-surface inset-ring-regular inset-ring-border-strong items-center justify-center">
                          <View class="size-xl rounded-full bg-accent-surface inset-ring-regular inset-ring-accent items-center justify-center">
                            <View class="size-dot-lg rounded-full bg-accent shadow-glow-sm" />
                          </View>
                        </View>
                        <Text class={packClass("Calibration", "figure")}>{`${formatNumber(Math.round(props.deadZone * 100))}%`}</Text>
                      </View>
                    }
                  >
                    <View class="items-center justify-center gap-y-2">
                      <View class={`size-4xl rounded-full items-center justify-center ${packClass("Calibration", "beat")}`} cue="beat" cueKey={props.taps}>
                        <Icon class="size-icon-display" name="bolt" />
                      </View>
                      <Text class={packClass("Calibration", "figure")} cue="pop" cueKey={props.offset}>{t("screen.calibration.Ms", { offset: props.offset })}</Text>
                    </View>
                  </Show>
                }
              >
                <View class="w-full flex-row items-center justify-center gap-x-xl p-xl rounded-card bg-stage">
                  <View class="size-4xl rounded-card bg-stage-surface items-center justify-center inset-ring-hairline inset-ring-stage-border">
                    <Icon class="size-icon-display text-stage-border" name="star" />
                  </View>
                  <View class="size-4xl rounded-card bg-stage-raised items-center justify-center inset-ring-hairline inset-ring-stage-border">
                    <Icon class="size-icon-display text-stage-muted" name="star" />
                  </View>
                  <View class="size-4xl rounded-card bg-stage-raised items-center justify-center inset-ring-hairline inset-ring-stage-border">
                    <Icon class="size-icon-display text-stage-fg" name="star" />
                  </View>
                </View>
              </Show>
            }
          >
            {props.test?.()}
          </Show>
        </View>
        <Show
          when={props.step === "brightness"}
          fallback={
            <Show
              when={props.step === "offset"}
              fallback={
                <Show when={props.step === "controller"}>
                  <View class="gap-y-3">
                    <Text class="text-lg leading-normal text-fg-muted line-clamp-3">
                      {t("screen.calibration.controllerHint")}
                    </Text>
                    <View class="flex-row flex-wrap items-center gap-y-2 gap-x-4">
                      <Text class="text-fg font-semibold text-base leading-normal">
                        {t("screen.calibration.deadZone")}
                      </Text>
                      <Slider
                        class="@Layout.fill min-w-xxl"
                        label={t("screen.calibration.deadZone")}
                        value={props.deadZone}
                        min={0}
                        max={0.5}
                        step={0.01}
                        valueText={`${formatNumber(Math.round(props.deadZone * 100))}%`}
                        onValueChange={(v, d) => { if (d.event) props.onDeadZone?.(d.event, v); }}
                      />
                    </View>
                  </View>
                </Show>
              }
            >
              <View class="gap-y-3">
                <Text class="text-lg leading-normal text-fg-muted line-clamp-3">
                  {t("screen.calibration.offsetHint")}
                </Text>
                <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                  <Button class="min-w-action @max-md/calibration-body:@Layout.action.intrinsic @max-md/calibration-body:@Layout.break" onPress={(e) => props.onMeasure?.(e)}>
                    <Text>{t("screen.calibration.start")}</Text>
                  </Button>
                  <Button variant="primary" size="lg" class="min-w-4xl @max-md/calibration-body:@Layout.action" onPress={(e) => props.onTap?.(e)}>
                    <Text>{t("screen.calibration.tap")}</Text>
                  </Button>
                  <Badge tone="neutral" variant="soft" class="tabular-nums">
                    {t("screen.calibration.Taps", { taps: props.taps })}
                  </Badge>
                </View>
                <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                  <Slider
                    class="@Layout.fill min-w-xxl"
                    readout="none"
                    label={t("screen.calibration.offset")}
                    value={props.offset}
                    min={-200}
                    max={200}
                    step={1}
                    valueText={t("screen.calibration.Ms", { offset: props.offset })}
                    onValueChange={(v, d) => { if (d.event) props.onOffset?.(d.event, v); }}
                  />
                  <Text class="min-w-lg text-end text-lg font-bold tabular-nums text-fg">
                    {t("screen.calibration.Ms", { offset: props.offset })}
                  </Text>
                </View>
              </View>
            </Show>
          }
        >
          <View class="gap-y-3">
            <Text class="text-lg leading-normal text-fg-muted line-clamp-3">
              {t("screen.calibration.brightnessHint")}
            </Text>
            <Slider
              label={t("screen.calibration.brightness")}
              value={props.brightness}
              min={0}
              max={1}
              step={0.01}
              valueText={`${formatNumber(Math.round(props.brightness * 100))}%`}
              onValueChange={(v, d) => { if (d.event) props.onBrightness?.(d.event, v); }}
            />
          </View>
        </Show>
      </Panel>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<CalibrationScreenProps>> = {
  default: {"brightness":0.5,"deadZone":0.12,"offset":24,"step":"offset","taps":6},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Next","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"calibration","layer":"menu","focus":"Panel/Foot/Next","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
