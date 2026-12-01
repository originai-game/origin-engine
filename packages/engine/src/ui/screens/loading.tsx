import type { Texture } from "@origingame/engine";
import { Show, Text, packClass, type UiEvent, View, formatNumber, t } from "@origingame/engine/ui";
import { Spinner } from "../components/base/spinner";
import { Button } from "../controls/button";
import { InputGlyph } from "../controls/input-glyph";
import { Progress } from "../controls/progress";
import { ScreenStage } from "../layout/screen-stage";
import "./loading.en.strings.ts";

export interface LoadingScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The key art's texture (og.load.texture; 0: the style's placeholder). */
  keyArt: Texture | 0;
  /** Where the player is going. */
  place: string;
  /** A tip or a line of lore. */
  tip: string;
  /** 0 to 1. */
  progress: number;
  /** Loading is done. */
  ready?: boolean;
  /** The game waits for a press once ready. */
  waits?: boolean;
  /** What the wait is for, beside the figure while it is not ready (Waiting for the server); empty: none. */
  status?: string;
  /** Content the caller supplies (was the lore snippet). */
  lore?: (() => JSX.Element) | undefined;
  /** The continue event, with the row's key where it comes from a row. */
  onContinue?: (e: UiEvent, key?: string) => void;
  /** The nextTip event, with the row's key where it comes from a row. */
  onNextTip?: (e: UiEvent, key?: string) => void;
}

/**
 * The key art fills the screen. At its foot, over a shade that grows with
 * the words: where the player is going (an eyebrow and the place), the tip
 * on a plate, and the progress bar with a spinner and the figure; once
 * ready, Continue (or nothing, when the game does not wait). Pressing the
 * tip area or Next tip asks for the next tip once. It sits over a picture,
 * so it resolves in the dark scheme in both schemes.
 */
export function LoadingScreen(props: LoadingScreenProps) {
  const percent = () => (props.progress <= 0 ? 0 : props.progress >= 1 ? 1 : props.progress) * 100;
  return (
    <ScreenStage
      stageClass="@container/loading-stage"
      screen="loading"
      scheme="dark"
      keyArt={props.keyArt}
      veil="foot"
      class={props.class}
      mainClass="@container/loading-body gap-xl"
    >
      <View class="flex-row items-end gap-10 @max-reflow/loading-body:flex-col @max-reflow/loading-body:items-stretch @max-reflow/loading-body:gap-4">
        <View class="flex-col gap-1 @Layout.fill transition duration-base ease-out starting:opacity-0 starting:translate-y-sm @max-reflow/loading-body:@Layout.pane">
          <Text class={`${packClass("Screen", "note")} text-xs uppercase tracking-kicker font-bold text-fg-muted`}>{t("screen.loading.entering")}</Text>
          <Text class={`${packClass("Screen", "heading")} @max-reflow/loading-body:text-display-md`}>{props.place}</Text>
        </View>
        <View class={`flex-col gap-2 w-pane-lg max-w-full transition duration-base ease-out starting:opacity-0 starting:translate-y-sm @max-reflow/loading-body:w-full ${packClass("Plate", "frame")}`}>
          <View class="flex-row items-center gap-3">
            <Text class={`@Layout.viewport ${packClass("Screen", "note")} text-xs font-bold tracking-kicker uppercase text-hud-accent-ink`}>{t("screen.loading.tip")}</Text>
            <Show when={props.onNextTip}>
              <Button variant="ghost" size="sm" class="text-caption font-semibold" onPress={(e) => props.onNextTip?.(e)}>
                <InputGlyph class="pointer-coarse:hidden" keyLabel={t("screen.loading.nextKey")} size="sm" />
                <Text>{t("screen.loading.next")}</Text>
              </Button>
            </Show>
          </View>
          <Text class="text-lg leading-snug font-semibold text-fg">{props.tip}</Text>
          <Show when={props.lore}>
            <View class="text-caption text-fg-muted phone-landscape:hidden">{props.lore?.()}</View>
          </Show>
        </View>
      </View>
      <View class="flex-row items-center gap-panel">
        <Show when={!props.ready}>
          <Spinner size="md" name={t("screen.loading.busy")} />
        </Show>
        <Progress class="@Layout.viewport" value={percent()} label={props.place} />
        <Show when={!props.ready && props.status}>
          <Text class={`${packClass("Screen", "note")} text-caption uppercase tracking-label font-semibold`}>{props.status}</Text>
        </Show>
        <Show when={!(props.ready && props.waits)}>
          <Text class={`min-w-xl text-end tabular-nums whitespace-nowrap ${packClass("Screen", "heading")} text-display-sm @max-reflow/loading-body:text-title`}>
            {t("screen.loading.Percent", { progress: `${formatNumber(percent(), { decimals: 0 })}%` })}
          </Text>
        </Show>
        <Show when={props.ready && props.waits}>
          <Button variant="primary" class="gap-x-2 animate-pop" onPress={(e) => props.onContinue?.(e)} onAction={{ confirm: (e) => props.onContinue?.(e) }} autofocus>
            <InputGlyph class="pointer-coarse:hidden" action="confirm" size="md" />
            <Text class="pointer-coarse:hidden">{t("screen.loading.continue")}</Text>
            <Text class="hidden pointer-coarse:flex">{t("screen.loading.tapContinue")}</Text>
          </Button>
        </Show>
      </View>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<LoadingScreenProps>> = {
  default: {"keyArt":0,"place":"The Sunken Archive","progress":0.62,"ready":false,"tip":"Dodging through an attack at the last moment slows time for a breath.","waits":true},
  ready: {"keyArt":0,"place":"The Sunken Archive","progress":1,"ready":true,"tip":"Dodging through an attack at the last moment slows time for a breath.","waits":true},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Continue"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"loading","layer":"modal","focus":"","under":"hide","input":"menu","pause":false,"capture":true,"remember":true,"back":"none"} as const;
