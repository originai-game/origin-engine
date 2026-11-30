import { Show, Text, View, apiEvent, createRange, definePrimitive, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { ScreenStage } from "../layout/screen-stage";
import "./calibration.en.strings.ts";

/**
 * The calibration's own slider, composed from `createRange`: a press or
 * drag sets the value from the pointer on the track, the arrows and the
 * d-pad step it. Its thin track is the calibration's look, not the pack's
 * `Slider`.
 */
const CalibrationSlider = definePrimitive({
  name: "CalibrationSlider",
  options: { value: "number", min: "number", max: "number", step: "number", onValue: "callback" },
  state: (o: { value: number; min: number; max: number; step: number; onValue?: ((e: UiEvent, value: number) => void) | undefined }) => ({ value: o.value }),
  sync: ["value"],
  api: (ctx) =>
    createRange({
      value: () => ctx.store().value,
      min: () => ctx.options().min,
      max: () => ctx.options().max,
      step: () => ctx.options().step,
      setValue: (v, why) => {
        ctx.options().onValue?.(why.event ?? apiEvent(ctx.world, "set"), v);
        return true;
      },
    }),
  slots: (slot) => ({
    root: slot({ class: "@Layout.viewport w-4xl flex-row items-center", use: (api) => [api.track] }),
    track: slot({ class: "relative @Layout.fill h-meter-thin rounded-capsule bg-track inset-shadow-lit ring ring-rim" }),
    range: slot({ class: "absolute start-0 top-0 h-full rounded-capsule bg-accent", attrs: (_s, p) => ({ style: { width: `${p.api.share() * 100}%` } }) }),
    thumb: slot({ class: "absolute top-0 size-dot-lg -translate-x-1/2 rtl:translate-x-1/2 -translate-y-xxs rounded-capsule bg-accent shadow-panel", attrs: (_s, p) => ({ style: { start: `${p.api.share() * 100}%` } }) }),
  }),
  agent: { actions: ["set", "increment", "decrement"], args: { set: "number" } },
});

function Slider(props: { value: number; min: number; max: number; step: number; label: string; onChange?: (e: UiEvent, value: number) => void }) {
  return (
    <CalibrationSlider.Root value={props.value} min={props.min} max={props.max} step={props.step} onValue={props.onChange} label={props.label}>
      <CalibrationSlider.Track>
        <CalibrationSlider.Range />
        <CalibrationSlider.Thumb />
      </CalibrationSlider.Track>
    </CalibrationSlider.Root>
  );
}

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

/**
 * Calibration in three steps: brightness (gamma), the audio offset measured
 * from taps, and the controller's dead zone, each with its slider and test.
 * The game owns the values and writes them back from the events.
 */
export function CalibrationScreen(props: CalibrationScreenProps) {
  return (
    <ScreenStage
      screen="calibration"
      class={props.class}
      mainClass="@container/calibration-body items-center justify-center"
      onAction={{ back: (e) => props.onBack?.(e) }}
    >
      <View class={`gap-y-4 w-full disabled:text-fg-subtle ${packClass("Panel", "frame")}`}>
        <View class="flex-row items-center gap-x-sm p-0">
          <View class="group/brightness flex-row items-center gap-x-sm text-caption font-semibold tracking-label uppercase text-fg-muted @max-md/calibration-body:tracking-md data-done:text-fg-muted data-on:text-fg @max-md/calibration-body:data-on:@Layout.text" data-on={props.step === "brightness"} data-done={props.step !== "brightness"}>
            <View class="@Layout.grid items-center justify-items-center inset-ring-hairline inset-ring-border text-caption size-icon-lg rounded-full group-data-on/brightness:shadow-glow group-data-on/brightness:bg-none group-data-on/brightness:bg-hud-accent group-data-on/brightness:text-hud-accent-fg group-data-done/brightness:bg-none group-data-done/brightness:bg-raised-hi">
              <Text class="tabular-nums whitespace-nowrap">{1}</Text>
            </View>
            <Text class="whitespace-nowrap @max-md/calibration-body:hidden @max-md/calibration-body:group-data-on/brightness:flex @max-md/calibration-body:group-data-on/brightness:@Layout.text @max-md/calibration-body:group-data-on/brightness:text-ellipsis @max-md/calibration-body:group-data-on/brightness:overflow-hidden">
              {t("screen.calibration.brightness")}
            </Text>
          </View>
          <View class="@Layout.fill h-line bg-rim" role="separator" />
          <View class="group/offset flex-row items-center gap-x-sm text-caption font-semibold tracking-label uppercase text-fg-muted @max-md/calibration-body:tracking-md data-done:text-fg-muted data-on:text-fg @max-md/calibration-body:data-on:@Layout.text" data-on={props.step === "offset"} data-done={props.step === "controller"}>
            <View class="@Layout.grid items-center justify-items-center inset-ring-hairline inset-ring-border text-caption size-icon-lg rounded-full group-data-on/offset:shadow-glow group-data-on/offset:bg-none group-data-on/offset:bg-hud-accent group-data-on/offset:text-hud-accent-fg group-data-done/offset:bg-none group-data-done/offset:bg-raised-hi">
              <Text class="tabular-nums whitespace-nowrap">{2}</Text>
            </View>
            <Text class="whitespace-nowrap @max-md/calibration-body:hidden @max-md/calibration-body:group-data-on/offset:flex @max-md/calibration-body:group-data-on/offset:@Layout.text @max-md/calibration-body:group-data-on/offset:text-ellipsis @max-md/calibration-body:group-data-on/offset:overflow-hidden">
              {t("screen.calibration.offset")}
            </Text>
          </View>
          <View class="@Layout.fill h-line bg-rim" role="separator" />
          <View class="group/controller flex-row items-center gap-x-sm text-caption font-semibold tracking-label uppercase text-fg-muted @max-md/calibration-body:tracking-md data-on:text-fg @max-md/calibration-body:data-on:@Layout.text" data-on={props.step === "controller"}>
            <View class="@Layout.grid items-center justify-items-center inset-ring-hairline inset-ring-border text-caption size-icon-lg rounded-full group-data-on/controller:shadow-glow group-data-on/controller:bg-none group-data-on/controller:bg-hud-accent group-data-on/controller:text-hud-accent-fg">
              <Text class="tabular-nums whitespace-nowrap">{3}</Text>
            </View>
            <Text class="whitespace-nowrap @max-md/calibration-body:hidden @max-md/calibration-body:group-data-on/controller:flex @max-md/calibration-body:group-data-on/controller:@Layout.text @max-md/calibration-body:group-data-on/controller:text-ellipsis @max-md/calibration-body:group-data-on/controller:overflow-hidden">
              {t("screen.calibration.controller")}
            </Text>
          </View>
        </View>
        <View class="min-h-art inset-ring-hairline inset-ring-border">
          {props.test?.()}
        </View>
        <Show when={props.step === "brightness"} fallback={
            <Show when={props.step === "offset"} fallback={
                <Show when={props.step === "controller"}>
                  <View class="gap-y-3">
                    <Text class="text-base leading-normal text-fg-muted line-clamp-3">
                      {t("screen.calibration.controllerHint")}
                    </Text>
                    <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                      <Text class="tracking-xs text-fg-muted text-base leading-normal line-clamp-3 font-semibold">
                        {t("screen.calibration.deadZone")}
                      </Text>
                      <Slider label={t("screen.calibration.deadZone")} value={props.deadZone} min={0} max={0.5} step={0.01} onChange={(e, v) => props.onDeadZone?.(e, v)} />
                    </View>
                  </View>
                </Show>
            }>
              <View class="gap-y-3">
                <Text class="text-base leading-normal text-fg-muted line-clamp-3">
                  {t("screen.calibration.offsetHint")}
                </Text>
                <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                  <Button class="min-w-action @max-md/calibration-body:@Layout.action.intrinsic @max-md/calibration-body:@Layout.break" onPress={(e) => props.onMeasure?.(e)}>
                    <Text>{t("screen.calibration.start")}</Text>
                  </Button>
                  <Button class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onTap?.(e)}>
                    <Text>{t("screen.calibration.tap")}</Text>
                  </Button>
                  <Text class="text-base leading-normal text-fg-muted line-clamp-3 tabular-nums">
                    {t("screen.calibration.Taps", { taps: props.taps })}
                  </Text>
                </View>
                <View class="flex-row flex-wrap items-center gap-y-2 gap-x-3">
                  <Slider label={t("screen.calibration.offset")} value={props.offset} min={-200} max={200} step={1} onChange={(e, v) => props.onOffset?.(e, v)} />
                  <Text class="min-w-lg text-end text-lg font-semibold tabular-nums ">
                    {t("screen.calibration.Ms", { offset: props.offset })}
                  </Text>
                </View>
              </View>
            </Show>
        }>
          <View class="gap-y-3">
            <Text class="text-base leading-normal text-fg-muted line-clamp-3">
              {t("screen.calibration.brightnessHint")}
            </Text>
            <Slider label={t("screen.calibration.brightness")} value={props.brightness} min={0} max={1} step={0.01} onChange={(e, v) => props.onBrightness?.(e, v)} />
          </View>
        </Show>
        <View class="flex-row flex-wrap items-center justify-between gap-2">
          <Button class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onBack?.(e)}>
            <Text>{t("screen.common.back")}</Text>
          </Button>
          <Show when={props.step === "controller"} fallback={
              <Button variant="primary" class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onNext?.(e)}>
                <Text>{t("screen.calibration.next")}</Text>
              </Button>
          }>
            <Button variant="primary" class="min-w-action @max-md/calibration-body:@Layout.action" onPress={(e) => props.onDone?.(e)}>
              <Text>{t("screen.calibration.done")}</Text>
            </Button>
          </Show>
        </View>
      </View>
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
