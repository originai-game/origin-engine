import { Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import "./states.en.strings.ts";

export interface EmptyStateProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty uses Nothing here yet. */
  title?: string;
  /** Why this area is empty; empty omits it. */
  body?: string;
  /** An optional next step, in quieter text; empty omits it. */
  hint?: string;
  /** The emblem's icon; empty hides it. Default "bag". */
  icon?: string;
  /** The optional action's words; empty hides the button. */
  actionLabel?: string;
  /** The action button is shown but cannot be pressed. Default false. */
  disabled?: boolean;
  /** Fires when the player presses the action button, with the press event; a caller that needs a key closes over its own. */
  onActivate?: (e: UiEvent) => void;
}

/**
 * Tells the player a list or area has nothing in it yet and why, from `title`
 * and `body`, with an optional hint and one action that fills it.
 * Where content would be: a large emblem on an octagon medallion over a
 * soft glow, the heading in the display face, why the area is empty, and
 * the one gold action that fills it.
 *
 * Also known as: empty list, no results, placeholder, zero state, blank slate, nothing found.
 */
export function EmptyState(props: EmptyStateProps) {
  return (
    <View
      class={`@Layout.content items-center text-center p-xl gap-lg ${packClass("EmptyState", "frame")} ${packClass("EmptyState", "root")} ${props.class ?? ""}`}
      role="status"
      label={props.title || t("base.empty.title")}
    >
      <Show when={props.icon ?? "bag"}>
        <View class="relative items-center justify-center size-3xl">
          <View class={`absolute inset-0 ${packClass("EmptyState", "glow")}`} />
          <View class={`items-center justify-center size-xxl ${packClass("EmptyState", "icon-well")}`}>
            <Icon class={`size-icon-display ${packClass("EmptyState", "icon")}`} name={props.icon ?? "bag"} />
          </View>
        </View>
      </Show>
      <View class="items-center max-w-pane-sm gap-xs">
        <Text class={packClass("EmptyState", "title")}>{props.title || t("base.empty.title")}</Text>
        <Show when={props.body}>
          <Text class={`text-center ${packClass("EmptyState", "body")}`}>{props.body}</Text>
        </Show>
        <Show when={props.hint}>
          <Text class={`text-center ${packClass("EmptyState", "hint")}`}>{props.hint}</Text>
        </Show>
      </View>
      <Show when={props.actionLabel}>
        <Button variant="primary" size="lg" class="max-w-full min-w-action" disabled={props.disabled ?? false} onPress={(e) => props.onActivate?.(e)}>
          <Text class="whitespace-normal">{props.actionLabel}</Text>
        </Button>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<EmptyStateProps>> = {
  default: { title: "No saved builds", body: "Save your equipment to switch builds between matches.", hint: "Your current equipment will not change.", icon: "inventory", actionLabel: "Save this build", disabled: false },
  minimal: {},
  disabled: { title: "No saved builds", body: "Finish the tutorial before saving a build.", icon: "lock", actionLabel: "Save build", disabled: true },
  overflow: { title: "No discoveries in the northern reaches of the Sunken Kingdom", body: "Explore the coast and investigate the old watchtowers to add discoveries to this collection.", hint: "Progress is shared across every character on your account.", icon: "map", actionLabel: "Return to the world map and choose a destination" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { activate: "Take the suggested action" } as const;
