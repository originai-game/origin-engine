import { Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { ProgressRing } from "../components/hud/progress-ring";
import { Button } from "../controls/button";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./game-over.en.strings.ts";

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
  /** Content the caller supplies (was the stats snippet). */
  stats?: (() => JSX.Element) | undefined;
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
 * Commercial defeat screen: dramatic crimson defeat banner ("YOU DIED"),
 * run score & personal best plate, configurable revive countdown (`maxLeft`),
 * and Retry / Checkpoint / Quit kept accessible even while a revive offer is active.
 */
export function GameOverScreen(props: GameOverScreenProps) {
  const secondsLeft = () => Math.max(0, Math.ceil(props.left));
  const maxSeconds = () => (props.maxLeft !== undefined && props.maxLeft > 0 ? props.maxLeft : Math.max(10, props.left));
  const ringShare = () => (maxSeconds() > 0 ? Math.min(1, Math.max(0, props.left / maxSeconds())) : 0);

  return (
    <ScreenStage
      stageClass="@container/game-over-stage"
      screen="game-over"
      veil="full"
      mood="defeat"
      class={props.class}
      mainClass="@container/game-over-body items-center justify-center gap-xl phone-landscape:flex-row phone-landscape:gap-xxl"
      footer={() => (
        <ScreenFooter
          align="center"
          hints={[{ action: "confirm", label: t("screen.common.select") }]}
        />
      )}
    >
      <View class="flex-col items-center gap-lg max-w-full transition duration-pulse ease-out starting:opacity-0 starting:scale-lift phone-landscape:@Layout.fill">
        <View class="flex-col items-center gap-sm max-w-full">
          <View class="w-5xl max-w-full h-line bg-linear-to-r from-transparent via-stage-danger to-transparent opacity-80" />
          <Text
            sound="error"
            class={`max-w-full text-center ${packClass("Screen", "heading")} text-stage-danger text-shadow-lift uppercase text-display-3xl tracking-display-3xl @max-reflow/game-over-body:text-display-xl phone-landscape:text-display-lg`}
          >
            {props.title}
          </Text>
          <View class="w-5xl max-w-full h-line bg-linear-to-r from-transparent via-stage-danger to-transparent opacity-80" />
        </View>

        <View class={`flex-col items-center gap-xs px-xl py-lg ${packClass("Plate", "frame")}`}>
          <Text class={`${packClass("Screen", "note")} text-xs font-bold uppercase tracking-kicker text-fg-muted`}>
            {t("screen.game-over.score")}
          </Text>
          <Text class={`${packClass("Screen", "figure")} ${packClass("Count", "roll")} @max-reflow/game-over-body:text-display-xl`}>
            {t("screen.game-over.Value", { value: props.score })}
          </Text>
          <Text class={`${packClass("Screen", "note")} text-base font-bold tabular-nums text-gold`}>
            {t("screen.game-over.Best", { best: props.best })}
          </Text>
        </View>
        <Show when={props.stats}>
          <View class="self-stretch">{props.stats?.()}</View>
        </Show>
      </View>

      <View class="flex-col items-stretch gap-md w-pane-sm max-w-full @max-reflow/game-over-body:w-4/5 transition duration-pulse delay-spring ease-out starting:opacity-0 starting:translate-y-lg">
        <Show when={props.offer}>
          <View class={`flex-col items-stretch gap-sm p-md border border-danger-border ${packClass("Plate", "frame", "tight")}`}>
            <View class="flex-row items-center justify-center gap-md">
              <ProgressRing
                class="@Layout.content"
                value={ringShare()}
                label={t("screen.game-over.Left", { value: `${secondsLeft()}s` })}
                tone="danger"
              />
              <Text class={`${packClass("Screen", "note")} text-lg font-bold text-fg whitespace-normal`}>
                {t("screen.game-over.revive")}
              </Text>
            </View>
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
        </Show>

        <View class="flex-col items-stretch gap-sm">
          <Show when={props.onRetry}>
            <Button
              variant={props.offer ? "neutral" : "primary"}
              size={props.offer ? "md" : "lg"}
              onPress={(e) => props.onRetry?.(e)}
              autofocus={!props.offer}
            >
              <Text>{t("screen.game-over.retry")}</Text>
            </Button>
          </Show>
          <Show when={props.checkpoint && props.onCheckpoint}>
            <Button size="md" onPress={(e) => props.onCheckpoint?.(e)}>
              <Text>{t("screen.game-over.checkpoint")}</Text>
            </Button>
          </Show>
          <Show when={props.onQuit}>
            <Button variant="neutral" size="md" onPress={(e) => props.onQuit?.(e)}>
              <Text>{t("screen.game-over.quit")}</Text>
            </Button>
          </Show>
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
    onRetry: press,
    onCheckpoint: press,
    onQuit: press,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Retry" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "game-over", layer: "modal", focus: "Panel/Actions/Retry", under: "dim", input: "menu", pause: true, capture: true, remember: true, back: "none" } as const;
