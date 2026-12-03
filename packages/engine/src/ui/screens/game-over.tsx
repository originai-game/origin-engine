import { For, Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { ProgressRing } from "../components/hud/progress-ring";
import { Button } from "../controls/button";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./game-over.en.strings.ts";

export interface GameOverStat {
  id: string;
  label: string;
  /** The figure, game-formatted. */
  value: string;
  icon?: string;
}

export interface GameOverScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The defeat's line. */
  title: string;
  /** The run's score. */
  score: number;
  /** The best score. */
  best: number;
  /** A revive is offered. */
  offer?: boolean;
  /** The revive's price, as text (50 gems, Watch an ad). */
  price: string;
  /** Seconds the offer stays. */
  left: number;
  /** Total duration of the revive countdown in seconds (defaults to `Math.max(10, left)`). */
  maxLeft?: number | undefined;
  /** A checkpoint exists. */
  checkpoint?: boolean;
  /** Content the caller supplies (was the offerArt snippet). */
  offerArt?: (() => JSX.Element) | undefined;
  /** The run's figures as tiles under the score (Time, Kills, Wave), each game-formatted. */
  stats?: ReadonlyArray<GameOverStat> | undefined;
  /** The checkpoint event, with the row's key where it comes from a row. */
  onCheckpoint?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The decline event, with the row's key where it comes from a row. */
  onDecline?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The quit event, with the row's key where it comes from a row. */
  onQuit?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The retry event, with the row's key where it comes from a row. */
  onRetry?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The revive event, with the row's key where it comes from a row. */
  onRevive?: ((e: UiEvent, key?: string) => void) | undefined;
}

/**
 * A defeat screen: the title huge in the defeat colour between red rules,
 * stamped in with a sound; the run's score rolling up with the best beside
 * it; the run's stats as tiles rising one after another; then a revive
 * offer with its countdown ring when the game makes one, and Retry as the
 * gold main action with Checkpoint and Quit beneath.
 */
export function GameOverScreen(props: GameOverScreenProps) {
  const secondsLeft = () => Math.max(0, Math.ceil(props.left));
  const maxSeconds = () => (props.maxLeft !== undefined && props.maxLeft > 0 ? props.maxLeft : Math.max(10, props.left));
  const ringShare = () => (maxSeconds() > 0 ? Math.min(1, Math.max(0, props.left / maxSeconds())) : 0);
  const newBest = () => props.score > 0 && props.score >= props.best;

  return (
    <ScreenStage
      stageClass="@container/game-over-stage"
      screen="game-over"
      measure="xl"
      veil="full"
      mood="defeat"
      class={props.class}
      mainClass="@container/game-over-body items-center justify-center-safe gap-lg overflow-y-auto phone-landscape:gap-sm"
      footer={() => <ScreenFooter align="center" hints={[{ action: "confirm", label: t("screen.common.select") }]} />}
    >
      <View class="flex-col items-center gap-md max-w-full">
        <View class={`w-6xl max-w-full h-line-thick ${packClass("GameOver", "rule")}`} />
        <Text
          sound="error"
          class={`max-w-full text-center ${packClass("GameOver", "title")} animate-stamp @max-reflow/game-over-body:text-display-xl phone-landscape:text-display-lg`}
        >
          {props.title}
        </Text>
        <View class={`w-6xl max-w-full h-line-thick ${packClass("GameOver", "rule")}`} />
      </View>

      <View class="flex-row flex-wrap items-end justify-center gap-xxl animate-[pop_260ms_180ms] phone-landscape:gap-lg">
        <View class="items-center gap-xxs">
          <Text class="text-lg font-semibold text-stage-muted text-shadow-bg">{t("screen.game-over.score")}</Text>
          <Text class={`${packClass("Screen", "figure")} ${packClass("Count", "roll")} @max-reflow/game-over-body:text-display-xl`}>
            {t("screen.game-over.Value", { value: props.score })}
          </Text>
        </View>
        <View class={`flex-row items-center gap-sm px-lg py-sm corner-cut ${packClass("GameOver", "best")}`} data-new={newBest()}>
          <Icon class="size-icon-lg" name="crown" />
          <Text class="font-display text-2xl font-bold tabular-nums">
            {newBest() ? t("screen.game-over.newBest") : t("screen.game-over.Best", { best: props.best })}
          </Text>
        </View>
      </View>

      <Show when={(props.stats ?? []).length > 0}>
        <View class={`flex-row flex-wrap justify-center gap-md max-w-full ${packClass("List", "cascade")}`}>
          <For each={props.stats ?? []} key={(s) => s.id}>
            {(s) => (
              <View class={`w-action items-center gap-xxs px-md py-md corner-cut ${packClass("GameOver", "stat")} ${packClass("List", "item")}`} label={`${s().label} ${s().value}`}>
                <Show when={s().icon}>
                  <Icon class="size-icon-lg text-fg-muted" name={s().icon!} />
                </Show>
                <Text class="font-display text-3xl font-bold tabular-nums text-fg leading-flat">{s().value}</Text>
                <Text class="text-sm font-semibold text-fg-muted text-center">{s().label}</Text>
              </View>
            )}
          </For>
        </View>
      </Show>

      <View class="flex-row flex-wrap items-stretch justify-center gap-lg w-pane-xl max-w-full @max-md/game-over-body:flex-col">
        <Show when={props.offer}>
          <View class={`@Layout.fill min-w-0 flex-row items-center gap-md p-md corner-cut ${packClass("GameOver", "offer")}`}>
            <ProgressRing
              class="@Layout.content"
              value={ringShare()}
              label={t("screen.game-over.Left", { value: `${secondsLeft()}s` })}
              tone="danger"
            />
            <View class="@Layout.fill min-w-0 gap-sm">
              <Text class="font-display text-xl font-bold text-fg">{t("screen.game-over.revive")}</Text>
              <Show when={props.offerArt}>
                <View class="self-stretch">{props.offerArt?.()}</View>
              </Show>
              <Show when={props.onRevive}>
                <Button variant="primary" size="lg" onPress={(e) => props.onRevive?.(e)} autofocus>
                  <Text>{t("screen.game-over.Revive", { price: props.price })}</Text>
                </Button>
              </Show>
              <Show when={props.onDecline}>
                <Button variant="ghost-muted" size="sm" onPress={(e) => props.onDecline?.(e)}>
                  <Text>{t("screen.game-over.decline")}</Text>
                </Button>
              </Show>
            </View>
          </View>
        </Show>

        <View class="@Layout.fill min-w-0 flex-col justify-center gap-sm">
        <Show when={props.onRetry}>
          <Button
            variant={props.offer ? "neutral" : "primary"}
            size="lg"
            action={props.offer ? undefined : "confirm"}
            leadingIcon="refresh"
            onPress={(e) => props.onRetry?.(e)}
            autofocus={!props.offer}
          >
            <Text>{t("screen.game-over.retry")}</Text>
          </Button>
        </Show>
        <View class="flex-row gap-sm">
          <Show when={props.checkpoint && props.onCheckpoint}>
            <Button class="@Layout.fill" size="md" leadingIcon="flag" onPress={(e) => props.onCheckpoint?.(e)}>
              <Text>{t("screen.game-over.checkpoint")}</Text>
            </Button>
          </Show>
          <Show when={props.onQuit}>
            <Button class="@Layout.fill" size="md" leadingIcon="home" onPress={(e) => props.onQuit?.(e)}>
              <Text>{t("screen.game-over.quit")}</Text>
            </Button>
          </Show>
        </View>
        </View>
      </View>
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<GameOverScreenProps>> = {
  default: {
    best: 24100,
    checkpoint: true,
    left: 5,
    maxLeft: 10,
    offer: true,
    price: "50 gems",
    score: 18420,
    title: "You died",
    stats: [
      { id: "time", label: "Survived", value: "12:48", icon: "clock" },
      { id: "kills", label: "Enemies felled", value: "214", icon: "sword" },
      { id: "wave", label: "Wave reached", value: "17", icon: "flag" },
      { id: "gold", label: "Gold earned", value: "3,920", icon: "coin" },
    ],
    onRetry: press,
    onCheckpoint: press,
    onQuit: press,
    onRevive: press,
    onDecline: press,
  },
  retry: {
    best: 24100,
    checkpoint: true,
    left: 0,
    offer: false,
    price: "",
    score: 18420,
    title: "You died",
    stats: [
      { id: "time", label: "Survived", value: "12:48", icon: "clock" },
      { id: "kills", label: "Enemies felled", value: "214", icon: "sword" },
      { id: "wave", label: "Wave reached", value: "17", icon: "flag" },
      { id: "gold", label: "Gold earned", value: "3,920", icon: "coin" },
    ],
    onRetry: press,
    onCheckpoint: press,
    onQuit: press,
  },
  newBest: {
    best: 24100,
    score: 26850,
    left: 0,
    price: "",
    title: "Defeated",
    stats: [
      { id: "time", label: "Survived", value: "18:02", icon: "clock" },
      { id: "kills", label: "Enemies felled", value: "388", icon: "sword" },
    ],
    onRetry: press,
    onQuit: press,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Retry" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "game-over", layer: "modal", focus: "Panel/Actions/Retry", under: "dim", input: "menu", pause: true, capture: true, remember: true, back: "none" } as const;
