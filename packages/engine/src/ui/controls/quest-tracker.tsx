import { For, Icon, Show, Text, View } from "@origingame/engine/ui";

/** One objective of a tracked quest: the fields of an `ObjectiveView` the tracker draws. */
export interface TrackedObjective {
  /** Its id. */
  id: string;
  /** Its text, in the player's language, its counts already in it. */
  text: string;
  /** Count reached target: drawn ticked and struck through. */
  done?: boolean | undefined;
  /** Left undone when the quest failed: drawn in the theme's `danger` colour. */
  failed?: boolean | undefined;
  /** Not needed to finish the stage: drawn paler. */
  optional?: boolean | undefined;
  /** Not revealed yet: left out. */
  hidden?: boolean | undefined;
}

/** The quest a `QuestTracker` shows: the fields of a `QuestView` it draws. */
export interface TrackedQuest {
  /** Its title, in the player's language. */
  title: string;
  /** The current stage's objectives. */
  objectives: readonly TrackedObjective[];
}

export interface QuestTrackerProps {
  /** The quest to show, as `og.story.quests` answers it; nothing draws without one. */
  quest: TrackedQuest | null | undefined;
  /** A small heading over the title (`t("hud.objectives")`); none without it. */
  heading?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element (where it stands; its width is the theme's `hud-objectives`). */
  class?: string | undefined;
  /** Classes for the title, in place of its look (`text-sm font-semibold text-fg`). */
  titleClass?: string | undefined;
}

/**
 * The tracked quest on the HUD: its title and the objectives of its current
 * stage, each ticked off as it is done. It draws what `og.story` already
 * knows, so the game keeps no count of its own:
 *
 * ```tsx
 * const quest = useRead((world) => og.story.quests(world).find((q) => q.tracked));
 * <QuestTracker class="absolute top-6 start-6" heading={t("hud.objectives")} quest={quest()} />
 * ```
 *
 * Also known as: quest tracker, objective tracker, objective list, objectives, mission list, quest hud, task list, to-do list
 */
export function QuestTracker(props: QuestTrackerProps) {
  const shown = () => (props.quest?.objectives ?? []).filter((o) => o.hidden !== true);
  return (
    <Show when={props.quest}>
      <View role="group" label={props.heading ?? props.quest?.title} class={`w-hud-objectives flex-col gap-y-1.5 pointer-events-none ${props.class ?? ""}`}>
        <Show when={props.heading}>
          <Text class="text-xs font-semibold uppercase tracking-wider text-fg-muted text-start">{props.heading}</Text>
        </Show>
        <Text class={`text-start ${props.titleClass ?? "text-sm font-semibold text-fg"}`}>{props.quest?.title ?? ""}</Text>
        <View role="list" class="flex-col gap-y-1">
          <For each={shown()} key={(o) => o.id}>
            {(o) => (
              <View role="listitem" class="flex-row items-start gap-x-2" data-done={o().done === true} data-failed={o().failed === true}>
                <View class="size-icon-sm flex-none items-center justify-center">
                  <Show
                    when={o().done}
                    fallback={<View class={`size-dot-lg rotate-45 ${o().failed ? "bg-danger" : "bg-accent"}`} />}
                  >
                    <Icon name="check" class="size-icon-sm text-success" />
                  </Show>
                </View>
                <Text
                  class={`flex-1 min-w-0 text-xs text-start ${
                    o().failed ? "text-danger" : o().done ? "text-fg-muted line-through" : o().optional ? "text-fg-soft" : "text-fg"
                  }`}
                >
                  {o().text}
                </Text>
              </View>
            )}
          </For>
        </View>
      </View>
    </Show>
  );
}
