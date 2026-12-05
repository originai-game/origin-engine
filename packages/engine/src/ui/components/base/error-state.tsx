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
  /** Offer the retry action; false hides the retry button. Default true. */
  canRetry?: boolean;
  /** Retry is in progress; both actions are disabled and a wait is announced. Default false. */
  busy?: boolean;
  /** Words of the optional secondary (dismiss) button; empty hides it. */
  dismissLabel?: string;
  /** Fires when the player presses the dismiss button, with the press event (no key is passed). */
  onDismiss?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses the retry button, with the press event (no key is passed). */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * Tells the player something failed and lets them retry or back out: the
 * game's `title`, advice and support code, with Try again and an optional
 * dismiss. A failure the player can act on: a crimson warning medallion that
 * shakes in over a red glow, the heading in the display face, the game's
 * advice and support code, then a gold Try again (busy while it runs)
 * beside a steel secondary action.
 *
 * Also known as: error message, error screen, failure state, retry prompt, connection error, load failure.
 */
export function ErrorState(props: ErrorStateProps) {
  return (
    <View
      class={`@Layout.content items-center text-center p-xl gap-lg ${packClass("EmptyState", "frame")} ${packClass("ErrorState", "root")} ${props.class ?? ""}`}
      role="alert"
      sound="error"
      busy={props.busy ?? false}
      label={props.title || t("base.error.title")}
    >
      <View class="relative items-center justify-center size-3xl">
        <View class={`absolute inset-0 ${packClass("ErrorState", "glow")}`} />
        <View class={`items-center justify-center size-xxl ${packClass("ErrorState", "icon-well")}`} cue="shake">
          <Icon class={`size-icon-display ${packClass("ErrorState", "icon")}`} name="alert" />
        </View>
      </View>
      <View class="items-center max-w-pane-sm gap-xs">
        <Text class={packClass("ErrorState", "title")}>{props.title || t("base.error.title")}</Text>
        <Show when={props.body}>
          <Text class={`text-center ${packClass("ErrorState", "body")}`}>{props.body}</Text>
        </Show>
        <Show when={props.code}>
          <View class={`mt-xs px-sm py-xxs ${packClass("ErrorState", "code")}`}>
            <Text class="tabular-nums">{props.code}</Text>
          </View>
        </Show>
      </View>
      <Show when={(props.canRetry ?? true) || props.dismissLabel}>
        <View class="flex-row flex-wrap items-center justify-center gap-md">
          <Show when={props.dismissLabel}>
            <Button size="lg" class="max-w-full" disabled={props.busy ?? false} onPress={(e) => props.onDismiss?.(e)}>
              <Text class="whitespace-normal">{props.dismissLabel}</Text>
            </Button>
          </Show>
          <Show when={props.canRetry ?? true}>
            <Button variant="primary" size="lg" class="max-w-full min-w-action" disabled={props.busy ?? false} busy={props.busy ?? false} onPress={(e) => props.onRetry?.(e)}>
              <Text class="whitespace-normal">{(props.busy ?? false) ? t("base.error.busy") : props.retryLabel || t("base.error.retry")}</Text>
            </Button>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<ErrorStateProps>> = {
  default: { title: "Could not load your builds", body: "Your saved builds are safe. Check your connection and try again.", code: "NET-204", canRetry: true, busy: false, dismissLabel: "Go back" },
  busy: { body: "Connecting to the server…", busy: true, dismissLabel: "Go back" },
  terminal: { title: "This replay is no longer available", body: "It was recorded on an older game version.", canRetry: false, dismissLabel: "Return to replays" },
  overflow: { title: "We could not retrieve the shared expedition report", body: "The host may have left the session. Your completed objectives are saved, and you can return to the lobby without losing rewards.", code: "EXPEDITION-REPORT-UNAVAILABLE", dismissLabel: "Return to the expedition lobby" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { retry: "Retry the failed operation", dismiss: "Leave the error state" } as const;
