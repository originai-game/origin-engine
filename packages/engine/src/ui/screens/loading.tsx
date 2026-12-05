import type { Texture } from "@origingame/engine";
import { Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Spinner } from "../components/base/spinner";
import { Button } from "../controls/button";
import { InputGlyph } from "../controls/input-glyph";
import { Progress } from "../controls/progress";
import { ScreenStage } from "../layout/screen-stage";
import "./loading.en.strings.ts";

export interface LoadingScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** What it stands on: the key art's texture (og.load.texture), 0 for the pack's designed ground, or "scene" for the running scene (a level streaming in behind it). */
  keyArt: Texture | 0 | "scene";
  /** Where the player is going, the heading under an "entering" eyebrow. */
  place: string;
  /** A tip or a line of lore, on the plate. */
  tip: string;
  /** Load progress, a 0..1 fraction (clamped) shown as a bar and a percentage. */
  progress: number;
  /** Loading is done: the spinner and status go; default false. */
  ready?: boolean;
  /** The game waits for a press once ready: Continue replaces the percentage; default false. */
  waits?: boolean;
  /** What the wait is for, beside the figure while it is not ready (Waiting for the server); empty: none. */
  status?: string;
  /** Content under the tip, small (hidden on a landscape phone); absent: none. */
  lore?: (() => JSX.Element) | undefined;
  /** Fires on Continue or the `confirm` action, only once `ready` and `waits`; the key is never given. */
  onContinue?: (e: UiEvent, key?: string) => void;
  /** Fires on a press on the tip plate, Next tip or the `tabNext` action; the key is never given. Absent: no Next tip. */
  onNextTip?: (e: UiEvent, key?: string) => void;
}

/**
 * Covers a level load and tells the player where they are going: given the
 * place, a tip, progress, and whether to wait for a press once ready.
 * The key art fills the screen. At its foot, over a shade that grows with
 * the words: where the player is going (an eyebrow and the place), the tip
 * on a plate, and the progress bar with a spinner and the figure; once
 * ready, Continue (or nothing, when the game does not wait). Pressing the
 * tip area, Next tip, or the `tabNext` (`Tab`) action advances to the next tip.
 *
 * Also known as: load screen, loading tips, level loading, transition screen, progress screen, travel screen.
 */
export function LoadingScreen(props: LoadingScreenProps) {
  const percent = () => (props.progress <= 0 ? 0 : props.progress >= 1 ? 1 : props.progress) * 100;
  return (
    <ScreenStage
      stageClass="@container/loading-stage"
      screen="loading"
      keyArt={props.keyArt}
      veil="foot"
      class={props.class}
      mainClass="@container/loading-body gap-xl"
      onAction={{
        tabNext: (e) => props.onNextTip?.(e),
        ...(props.ready && props.waits ? { confirm: (e) => props.onContinue?.(e) } : {}),
      }}
    >
      <View class="flex-row items-end gap-10 @max-reflow/loading-body:flex-col @max-reflow/loading-body:items-stretch @max-reflow/loading-body:gap-lg">
        <View class="flex-col gap-xs @Layout.fill transition duration-90 ease-out starting:opacity-0 starting:translate-y-sm @max-reflow/loading-body:@Layout.pane">
          <Text class={`${packClass("Screen", "note")} text-sm font-bold text-stage-muted`}>
            {t("screen.loading.entering")}
          </Text>
          <Text class={`${packClass("Screen", "heading")} text-display-xl @max-reflow/loading-body:text-display-md`}>
            {props.place}
          </Text>
        </View>
        <View
          class={`flex-col gap-sm w-pane-lg max-w-full transition duration-90 ease-out starting:opacity-0 starting:translate-y-sm @max-reflow/loading-body:w-full ${packClass("Plate", "frame")}`}
          onPress={props.onNextTip ? (e) => props.onNextTip?.(e) : undefined}
        >
          <View class="flex-row items-center gap-md">
            <Text class={`@Layout.viewport ${packClass("Screen", "note")} text-sm font-bold text-hud-accent-ink`}>
              {t("screen.loading.tip")}
            </Text>
            <Show when={props.onNextTip}>
              <Button
                variant="ghost"
                size="sm"
                class="text-caption font-semibold"
                onPress={(e) => props.onNextTip?.(e)}
                onAction={{ tabNext: (e) => props.onNextTip?.(e) }}
              >
                <InputGlyph class="pointer-coarse:hidden" action="tabNext" keyLabel={t("screen.loading.nextKey")} size="sm" />
                <Text>{t("screen.loading.next")}</Text>
              </Button>
            </Show>
          </View>
          <Text class="text-xl leading-snug font-semibold text-fg">{props.tip}</Text>
          <Show when={props.lore}>
            <View class="text-caption text-fg-muted phone-landscape:hidden">{props.lore?.()}</View>
          </Show>
        </View>
      </View>

      <View class="flex-row items-center gap-panel">
        <Show when={!props.ready}>
          <Spinner size="md" tone="stage" name={t("screen.loading.busy")} />
        </Show>
        <Progress class="@Layout.viewport" value={percent()} label={props.place} />
        <Show when={!props.ready && props.status}>
          <Text class={`${packClass("Screen", "note")} text-sm font-semibold`}>
            {props.status}
          </Text>
        </Show>
        <Show when={!(props.ready && props.waits)}>
          <Text class={`min-w-xl text-end tabular-nums whitespace-nowrap ${packClass("Screen", "heading")} text-display-sm @max-reflow/loading-body:text-title`}>
            {t("screen.loading.Percent", { progress: `${formatNumber(percent(), { decimals: 0 })}%` })}
          </Text>
        </Show>
        <Show when={props.ready && props.waits}>
          <Button
            variant="primary"
            size="lg"
            class="gap-x-sm min-w-4xl animate-pop"
            sound="unlock"
            onPress={(e) => props.onContinue?.(e)}
            onAction={{ confirm: (e) => props.onContinue?.(e) }}
            autofocus
          >
            <InputGlyph class="pointer-coarse:hidden" action="confirm" size="md" />
            <Text class="pointer-coarse:hidden">{t("screen.loading.continue")}</Text>
            <Text class="hidden pointer-coarse:flex">{t("screen.loading.tapContinue")}</Text>
          </Button>
        </Show>
      </View>
    </ScreenStage>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<LoadingScreenProps>> = {
  default: { keyArt: 0, place: "The Sunken Archive", progress: 0.62, ready: false, tip: "Dodging through an attack at the last moment slows time for a breath.", waits: true, onNextTip: press },
  ready: { keyArt: 0, place: "The Sunken Archive", progress: 1, ready: true, tip: "Dodging through an attack at the last moment slows time for a breath.", waits: true, onContinue: press, onNextTip: press },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Continue", tabNext: "Next tip" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "loading", layer: "modal", focus: "", under: "hide", input: "menu", pause: false, capture: true, remember: true, back: "none" } as const;
