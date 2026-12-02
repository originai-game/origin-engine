import { Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import "./states.en.strings.ts";

export interface EmptyStateProps {
  class?: string;
  /** Heading; empty uses Nothing here yet. */
  title?: string;
  /** Why this area is empty. */
  body?: string;
  /** An optional next step, in quieter text. */
  hint?: string;
  /** An icon above the heading; empty hides it. Default "bag". */
  icon?: string;
  /** The optional action's words; empty hides the button. */
  actionLabel?: string;
  /** The action is unavailable. Default false. */
  disabled?: boolean;
  /** The activate event, with the row's key where it comes from a row. */
  onActivate?: (e: UiEvent, key?: string) => void;
}

/**
 * Where content would be, dressed via `EmptyState.frame`: a mark on a disc,
 * why the area is empty, and the one thing to do about it.
 */
export function EmptyState(props: EmptyStateProps) {
  return (
    <View
      class={`@Layout.content ${packClass("EmptyState", "root")} items-center text-center p-6 gap-4 ${packClass("EmptyState", "frame")} ${props.class ?? ""}`}
      role="status"
      label={props.title || t("base.empty.title")}
    >
      <Show when={props.icon ?? "bag"}>
        <View class={`${packClass("Well", "frame")} p-0 justify-center items-center gap-4 size-xl ${packClass("EmptyState", "icon-well")}`}>
          <Icon class={`${packClass("EmptyState", "icon")} size-icon-xl`} name={props.icon ?? "bag"} />
        </View>
      </Show>
      <View class="items-center max-w-md gap-1">
        <Text class={packClass("EmptyState", "title")}>
          {props.title || t("base.empty.title")}
        </Text>
        <Show when={props.body}>
          <Text class={`${packClass("EmptyState", "body")} text-center`}>{props.body}</Text>
        </Show>
        <Show when={props.hint}>
          <Text class={`${packClass("EmptyState", "hint")} text-center`}>
            {props.hint}
          </Text>
        </Show>
      </View>
      <Show when={props.actionLabel}>
        <Button variant="primary" class="max-w-full" disabled={props.disabled ?? false} onPress={(e) => props.onActivate?.(e)}>
          <Text class="whitespace-normal">{props.actionLabel}</Text>
        </Button>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<EmptyStateProps>> = {
  default: { title: "No saved builds", body: "Save your equipment to switch builds between matches.", hint: "Your current equipment will not change.", icon: "bag", actionLabel: "Save this build", disabled: false },
  minimal: {},
  disabled: { title: "No saved builds", body: "Finish the tutorial before saving a build.", actionLabel: "Save build", disabled: true },
  overflow: { title: "No discoveries in the northern reaches of the Sunken Kingdom", body: "Explore the coast and investigate the old watchtowers to add discoveries to this collection.", hint: "Progress is shared across every character on your account.", actionLabel: "Return to the world map and choose a destination" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { activate: "Take the suggested action" } as const;
