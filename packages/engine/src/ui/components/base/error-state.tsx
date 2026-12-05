import { Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import "./states.en.strings.ts";

export interface ErrorStateProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty uses Something went wrong. */
  title?: string;
  /** The game's explanation and recovery advice; empty omits it. */
  body?: string;
  /** Optional support reference; never a raw exception or credential. Empty omits it. */
  code?: string;
  /** Retry wording; empty uses Try again. While busy the button reads Retrying… instead. */
  retryLabel?: string;
  /** Offer the retry action; false hides its hint. Default true. */
  canRetry?: boolean;
  /** Retry is in progress; both actions are disabled and a wait is announced. Default false. */
  busy?: boolean;
  /** Words of the optional secondary (dismiss) hint; empty hides it. */
  dismissLabel?: string;
  /** Fires when the player presses the dismiss hint: the event only. */
  onDismiss?: (e: UiEvent) => void;
  /** Fires when the player presses the retry hint: the event only. */
  onRetry?: (e: UiEvent) => void;
}

/**
 * Tells the player something failed and lets them retry or back out: the
 * game's `title`, advice and support code, with Try again and an optional
 * dismiss. A failure the player can act on, quietly: the warning in a sunk
 * diamond with a crimson rim that shakes in, one line in the display face,
 * the game's advice and support code, then Try again and the secondary
 * action as key hints (Try again busy while it runs).
 *
 * Also known as: error message, error screen, failure state, retry prompt, connection error, load failure.
 */
export function ErrorState(props: ErrorStateProps) {
  return (
    <View
      class={`@Layout.content items-center text-center p-lg gap-md ${packClass("EmptyState", "frame")} ${packClass("ErrorState", "root")} ${props.class ?? ""}`}
      role="alert"
      sound="error"
      busy={props.busy ?? false}
      label={props.title || t("base.error.title")}
    >
      <View class="relative items-center justify-center size-xl" cue="shake">
        <View class={`absolute inset-1/6 ${packClass("ErrorState", "icon-well")}`} />
        <Icon class={`relative size-1/2 ${packClass("ErrorState", "icon")}`} name="alert" />
      </View>
      <View class="items-center max-w-pane-sm gap-xs">
        <Text class={packClass("ErrorState", "title")}>{props.title || t("base.error.title")}</Text>
        <Show when={props.body}>
          <Text class={`text-center ${packClass("ErrorState", "body")}`}>{props.body}</Text>
        </Show>
        <Show when={props.code}>
          <Text class={`mt-xs ${packClass("ErrorState", "code")}`}>{props.code}</Text>
        </Show>
      </View>
      <Show when={(props.canRetry ?? true) || props.dismissLabel}>
        <View class="flex-row flex-wrap items-center justify-center gap-sm">
          <Show when={props.dismissLabel}>
            <Button variant="ghost" size="sm" action="back" class="max-w-full" disabled={props.busy ?? false} onPress={(e) => props.onDismiss?.(e)}>
              <Text class="whitespace-normal">{props.dismissLabel}</Text>
            </Button>
          </Show>
          <Show when={props.canRetry ?? true}>
            <Button variant="ghost" size="sm" action="confirm" class="max-w-full" disabled={props.busy ?? false} busy={props.busy ?? false} onPress={(e) => props.onRetry?.(e)}>
              <Text class="whitespace-normal">{(props.busy ?? false) ? t("base.error.busy") : props.retryLabel || t("base.error.retry")}</Text>
            </Button>
          </Show>
        </View>
      </Show>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<ErrorStateProps>> = {
  default: { title: "Could not load your builds", body: "Your saved builds are safe. Check your connection and try again.", code: "NET-204", canRetry: true, busy: false, dismissLabel: "Go back" },
  busy: { body: "Connecting to the server…", busy: true, dismissLabel: "Go back" },
  terminal: { title: "This replay is no longer available", body: "It was recorded on an older game version.", canRetry: false, dismissLabel: "Return to replays" },
  overflow: { title: "We could not retrieve the shared expedition report", body: "The host may have left the session. Your completed objectives are saved, and you can return to the lobby without losing rewards.", code: "EXPEDITION-REPORT-UNAVAILABLE", dismissLabel: "Return to the expedition lobby" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Try again" } as const;
