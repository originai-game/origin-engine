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
  /** brightness, offset or controller. */
  step: string;
  /** The gamma's adjustment, 0 to 1 (two-way). */
  brightness: number;
  /** The audio offset in ms, -200 to 200 (two-way). */
  offset: number;
  /** Taps measured so far. */
  taps: number;
  /** The sticks' dead zone, 0 to 0.5 (two-way). */
  deadZone: number;
  /** The brightness slider stepped (onBrightness), the value clamped to 0 to 1. */
  onBrightness?: (e: UiEvent, value: number) => void;
  /** The offset slider stepped (onOffset), the value clamped to -200 to 200 ms. */
  onOffset?: (e: UiEvent, value: number) => void;
  /** The dead-zone slider stepped (onDeadZone), the value clamped to 0 to 0.5. */
  onDeadZone?: (e: UiEvent, value: number) => void;
  /** Content the caller supplies (was the test snippet). */
  test?: (() => JSX.Element) | undefined;
  /** The back event, with the row's key where it comes from a row. */
  onBack?: (e: UiEvent, key?: string) => void;
  /** The done event, with the row's key where it comes from a row. */
  onDone?: (e: UiEvent, key?: string) => void;
  /** The measure event, with the row's key where it comes from a row. */
  onMeasure?: (e: UiEvent, key?: string) => void;
  /** The next event, with the row's key where it comes from a row. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** The tap event, with the row's key where it comes from a row. */
  onTap?: (e: UiEvent, key?: string) => void;
}

function StepPill(props: { index: number; label: string; active: boolean; done: boolean }) {
  return (
    <View
      class="group/step flex-row items-center gap-x-sm text-caption font-semibold tracking-label uppercase text-fg-muted @max-md/calibration-body:tracking-md data-on:text-fg @max-md/calibration-body:data-on:@Layout.text"
      data-on={props.active}
      data-done={props.done}
    >
      <View class="@Layout.grid items-center justify-items-center inset-ring-hairline inset-ring-border text-caption size-icon-lg rounded-full transition duration-control bg-well group-data-on/step:bg-accent group-data-on/step:text-accent-fg group-data-on/step:shadow-glow-sm group-data-done/step:bg-success group-data-done/step:text-success-fg">
        <Show when={!props.done} fallback={<Icon class="size-icon-xs" name="check" />}>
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
 * Calibration in three steps: brightness (gamma), the audio offset measured
 * from taps, and the controller's dead zone, each with its themed Slider,
 * visual test pattern fallback, and step progress. The game owns the values
 * and writes them back from the events.
 */
export function CalibrationScreen(props: CalibrationScreenProps) {
  return (
    <ScreenStage
      stageClass="@container/calibration-stage"
      screen="calibration"
      glass
      measure="md"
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
            <Button class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onBack?.(e)}>
              <Text>{t("screen.common.back")}</Text>
            </Button>
            <Show
              when={props.step === "controller"}
              fallback={
                <Button variant="primary" class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onNext?.(e)}>
                  <Text>{t("screen.calibration.next")}</Text>
                </Button>
              }
            >
              <Button variant="primary" class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onDone?.(e)}>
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
        <View class={`min-h-art p-4 items-center justify-center ${packClass("Well", "frame")}`}>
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
                        <View class="size-xxl rounded-full bg-surface inset-ring-regular inset-ring-border-strong items-center justify-center">
                          <View class="size-md rounded-full bg-accent-surface inset-ring-hairline inset-ring-accent items-center justify-center">
                            <View class="size-dot-lg rounded-full bg-accent shadow-glow-sm" />
                          </View>
                        </View>
                        <Badge tone="accent" variant="soft" class="tabular-nums">
                          {`${formatNumber(Math.round(props.deadZone * 100))}%`}
                        </Badge>
                      </View>
                    }
                  >
                    <View class="items-center justify-center gap-y-2">
                      <View class="size-xl rounded-full bg-accent-surface inset-ring-regular inset-ring-accent shadow-glow-sm items-center justify-center">
                        <Icon class="size-icon-xl text-accent-ink" name="bolt" />
                      </View>
                      <Badge tone="accent" variant="soft" class="tabular-nums">
                        {t("screen.calibration.Ms", { offset: props.offset })}
                      </Badge>
                    </View>
                  </Show>
                }
              >
                <View class="scheme-dark w-full flex-row items-center justify-center gap-x-4 p-4 rounded-card bg-stage">
                  <View class="size-xl rounded-card bg-stage-surface items-center justify-center inset-ring-hairline inset-ring-stage-border">
                    <Icon class="size-icon-lg text-stage-border" name="star" />
                  </View>
                  <View class="size-xl rounded-card bg-stage-raised items-center justify-center inset-ring-hairline inset-ring-stage-border">
                    <Icon class="size-icon-lg text-stage-muted" name="star" />
                  </View>
                  <View class="size-xl rounded-card bg-stage-raised items-center justify-center inset-ring-hairline inset-ring-stage-border">
                    <Icon class="size-icon-lg text-stage-fg" name="star" />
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
                    <Text class="text-base leading-normal text-fg-muted line-clamp-3">
                      {t("screen.calibration.controllerHint")}
                    </Text>
                    <View class="flex-row flex-wrap items-center gap-y-2 gap-x-4">
                      <Text class="tracking-xs text-fg font-semibold text-base leading-normal">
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
                <Text class="text-base leading-normal text-fg-muted line-clamp-3">
                  {t("screen.calibration.offsetHint")}
                </Text>
                <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                  <Button class="min-w-action @max-md/calibration-body:@Layout.action.intrinsic @max-md/calibration-body:@Layout.break" onPress={(e) => props.onMeasure?.(e)}>
                    <Text>{t("screen.calibration.start")}</Text>
                  </Button>
                  <Button variant="primary" class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onTap?.(e)}>
                    <Text>{t("screen.calibration.tap")}</Text>
                  </Button>
                  <Badge tone="neutral" variant="soft" class="tabular-nums">
                    {t("screen.calibration.Taps", { taps: props.taps })}
                  </Badge>
                </View>
                <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                  <Slider
                    class="@Layout.fill min-w-xxl"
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
            <Text class="text-base leading-normal text-fg-muted line-clamp-3">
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
