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
  /** The marks in order: { name, texture } (texture: an og.load.texture handle; 0 sets the name as a wordmark). */
  marks: ReadonlyArray<{ id: string; name: string; texture: Texture | 0 }>;
  /** The stable collection key selected now. */
  mark: string;
  /** Boot progress, 0 to 1 (below 0: no bar). */
  progress: number;
  /** What is loading, small beside the bar's figure (empty: nothing). */
  status: string;
  /** Content the caller supplies (was the custom snippet). */
  custom?: (() => JSX.Element) | undefined;
  /** The skip event, with the row's key where it comes from a row. */
  onSkip?: (e: UiEvent, key?: string) => void;
}

/**
 * The boot splash: the studio marks one after another (a texture, or the
 * name set as type), boot progress and what is loading, and Skip, on the
 * pack's designed ground: nothing is behind a game that is still starting.
 * The game moves through the marks.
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
            <View class="flex-row items-center justify-end gap-sm px-sm py-xs rounded-control bg-surface/92 border border-border-muted text-caption text-fg">
              <InputGlyph class="pointer-coarse:hidden" keyLabel={t("screen.splash.skipKey")} size="sm" />
              <Text class="pointer-coarse:hidden text-fg">{t("screen.splash.skip")}</Text>
              <Text class="hidden pointer-coarse:flex text-fg">{t("screen.splash.tap")}</Text>
            </View>
          )}
        />
      )}
    >
      <View class="items-center gap-y-6 w-full my-auto">
        <For each={props.marks}>
          {(m) => (
            <Show when={m().id === props.mark}>
              <View
                class="items-center gap-y-3 w-full transition duration-90 ease-out starting:opacity-0 starting:scale-95"
                label={m().name}
              >
                <Show
                  when={m().texture !== 0}
                  fallback={
                    <Text class={`max-w-full text-center text-stage-fg text-shadow-lift ${packClass("Title", "wordmark")} text-display-xl @max-md/splash-body:text-3xl`}>
                      {m().name}
                    </Text>
                  }
                >
                  <Art class="aspect-2/1 h-auto object-contain @max-md/splash-body:w-4/5" kind="logo" src={m().texture} />
                </Show>
              </View>
            </Show>
          )}
        </For>
        <Show when={props.marks.length > 1}>
          <View class="flex-row items-center gap-x-1.5">
            <For each={props.marks}>
              {(m) => (
                <View
                  class="bg-stage-border w-xs h-line-thick transition duration-control rounded-capsule data-on:w-md data-on:bg-accent"
                  data-on={m().id === props.mark}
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
        <View class="gap-y-2 w-full max-w-lg px-md py-sm rounded-card bg-surface/92 border border-border-muted text-fg">
          <View class="flex-row items-baseline justify-between gap-x-3">
            <Text class="@Layout.viewport text-xs font-semibold tracking-label uppercase text-fg whitespace-nowrap truncate">
              {props.status}
            </Text>
            <Counter class="text-caption font-bold tabular-nums text-fg" value={props.progress > 1 ? 1 : props.progress} format="percent" decimals={0} />
          </View>
          <Progress size="md" value={100 * (props.progress > 1 ? 1 : props.progress)} label={props.status} />
        </View>
      </Show>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<SplashScreenProps>> = {
  default: {"mark":"item-0","marks":[{"id":"item-0","name":"Studio","texture":0},{"id":"item-1","name":"Engine","texture":0}],"progress":0.4,"status":"Loading shaders"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Skip"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"splash","layer":"modal","focus":"","under":"hide","input":"menu","pause":false,"capture":true,"remember":true,"back":"none"} as const;
