import type { Texture } from "@origingame/engine";
import { For, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Backdrop } from "../controls/backdrop";
import { Counter } from "../controls/counter";
import "./splash.en.strings.ts";
import { InputGlyph } from "../controls/input-glyph";
import { Progress } from "../controls/progress";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";

export interface SplashScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The marks in order: { id, name, texture } (texture: an og.load.texture handle; 0 sets the name as a wordmark); more than one adds a dot per mark. */
  marks: ReadonlyArray<{ id: string; name: string; texture: Texture | 0 }>;
  /** The `id` of the mark shown now; no match shows none. */
  mark: string;
  /** Boot progress, a 0..1 fraction shown as a bar and a percentage (below 0: no bar; above 1: full). */
  progress: number;
  /** What is loading, small beside the bar's figure (empty: nothing). */
  status: string;
  /** Content drawn under the mark and its dots; absent: none. */
  custom?: (() => JSX.Element) | undefined;
  /** Fires on a press anywhere on the screen or the `confirm` action. The Skip hint shows either way. */
  onSkip?: (e: UiEvent) => void;
}

/**
 * Shows the studio and engine logos while the game boots and lets the player
 * skip them: given the marks, which one is showing, boot progress and status.
 * The boot splash: the studio marks one after another (a texture, or the
 * name set as type), each revealed with a zoom, a glow behind it, a sheen
 * across it and a ruled diamond drawn under it; boot progress on a framed
 * track and what is loading;
 * and Skip, on the
 * pack's designed ground: nothing is behind a game that is still starting.
 * The game moves through the marks.
 *
 * Also known as: boot screen, logo screen, studio logos, intro logos, startup screen, publisher splash.
 */
export function SplashScreen(props: SplashScreenProps) {
  return (
    <ScreenStage
      stageClass="@container/splash-stage"
      screen="splash"
      measure="lg"
      class={props.class}
      mainClass="@container/splash-body items-center gap-xl"
      background={() => <Backdrop art={0} />}
      onPress={(e) => props.onSkip?.(e)}
      onAction={{ confirm: (e) => props.onSkip?.(e) }}
      footer={() => (
        <ScreenFooter
          actions={() => (
            <View class="flex-row items-center justify-end gap-sm">
              <InputGlyph class="pointer-coarse:hidden" keyLabel={t("screen.splash.skipKey")} size="sm" />
              <Text class={`pointer-coarse:hidden ${packClass("Screen", "hint")}`}>{t("screen.splash.skip")}</Text>
              <Text class={`hidden pointer-coarse:flex ${packClass("Screen", "hint")}`}>{t("screen.splash.tap")}</Text>
            </View>
          )}
        />
      )}
    >
      <View class="items-center gap-y-6 w-full my-auto">
        <For each={props.marks}>
          {(m) => (
            <Show when={m().id === props.mark}>
              <View class="relative items-center justify-center w-full py-xxl" label={m().name}>
                <View class={`absolute inset-x-0 inset-y-0 pointer-events-none animate-[pop_600ms] ${packClass("Splash", "glow")}`} />
                <View class="relative items-center overflow-hidden px-xl animate-[zoom_700ms_150ms]">
                  <Show
                    when={m().texture !== 0}
                    fallback={
                      <Text class={`max-w-full text-center text-display-2xl ${packClass("Title", "wordmark")} @max-md/splash-body:text-display-md`}>
                        {m().name}
                      </Text>
                    }
                  >
                    <Art class="aspect-2/1 h-auto object-contain @max-md/splash-body:w-4/5" kind="logo" src={m().texture} />
                  </Show>
                  <View class={`absolute inset-y-0 start-0 w-1/4 pointer-events-none animate-[shimmer_1400ms_850ms] ${packClass("Splash", "sheen")}`} />
                </View>
                <View class="flex-row items-center gap-sm mt-lg animate-[rise_500ms_700ms]">
                  <View class={`w-4xl ${packClass("Screen", "rule")}`} />
                  <View class={packClass("Screen", "mark")} />
                  <View class={`w-4xl ${packClass("Screen", "rule", "end")}`} />
                </View>
              </View>
            </Show>
          )}
        </For>
        <Show when={props.marks.length > 1}>
          <View class="flex-row items-center gap-x-1.5">
            <For each={props.marks}>
              {(m) => (
                <View
                  class={`w-xs h-meter-thin transition duration-control ${packClass("Splash", "dot")}`}
                  data-on={m().id === props.mark || undefined}
                />
              )}
            </For>
          </View>
        </Show>
        <Show when={props.custom}>
          <View>{props.custom?.()}</View>
        </Show>
      </View>
      <Show when={props.progress >= 0}>
        <View class="gap-y-sm w-full max-w-pane-sm">
          <View class="flex-row items-baseline justify-between gap-x-3">
            <Text class={`@Layout.viewport whitespace-nowrap truncate ${packClass("Screen", "note")}`}>
              {props.status}
            </Text>
            <Counter class={`text-xl ${packClass("Splash", "figure")}`} value={props.progress > 1 ? 1 : props.progress} format="percent" decimals={0} />
          </View>
          <Progress size="md" value={100 * (props.progress > 1 ? 1 : props.progress)} label={props.status} />
        </View>
      </Show>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<SplashScreenProps>> = {
  default: {"mark":"item-0","marks":[{"id":"item-0","name":"Ember Hollow Studio","texture":0},{"id":"item-1","name":"Origin Engine","texture":0}],"progress":0.4,"status":"Loading shaders"},
  second: {"mark":"item-1","marks":[{"id":"item-0","name":"Ember Hollow Studio","texture":0},{"id":"item-1","name":"Origin Engine","texture":0}],"progress":0.86,"status":"Warming up the world"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Skip"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"splash","layer":"modal","focus":"","under":"hide","input":"menu","pause":false,"capture":true,"remember":true,"back":"none"} as const;
