import { For, Icon, Show, Text, View, usePart, type UiChild } from "@origingame/engine/ui";

/** One objective of a tracked quest: the fields of an `ObjectiveView` the tracker draws. */
export interface TrackedObjective {
  /** Its id. */
  id: string;
  /** Its text, in the player's language. */
  text: string;
  /** How far it is, drawn after the text in tabular figures (`"1 / 3"`); none without it. */
  count?: string | undefined;
  /** Count reached target: drawn ticked and struck through. */
  done?: boolean | undefined;
  /** Left undone when the quest failed: drawn in the theme's `danger` colour. */
  failed?: boolean | undefined;
  /** Not needed to finish the stage: drawn paler, its marker hollow. */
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
  /** Track the next required objective, then optional ones. Completed quests leave the HUD. */
  currentOnly?: boolean;
  /** A small heading over the title (`t("hud.objectives")`); none without it. */
  heading?: string | undefined;
  /** The skin's part it is drawn with (default `quest`): its class and frame are its ground; its pieces are `heading`, `title`, and for each objective `mark`, `check`, `text` and `count`, by its state (`group-data-done/part:`, `group-data-failed/part:`, `group-data-optional/part:`). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element (where it stands; its width is the theme's `hud-objectives`). */
  class?: string | undefined;
  /** Drawn in a row under the objectives, on the tracker's ground: what the quest gathers, its reward. */
  children?: UiChild;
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
  const look = usePart("quest", () => props.part);
  const shown = () => {
    const visible = (props.quest?.objectives ?? []).filter((o) => !o.hidden);
    if (!props.currentOnly) return visible;
    const active = visible.filter((o) => !o.done && !o.failed);
    const next = active.find((o) => !o.optional) ?? active[0];
    return next ? [next] : [];
  };
  return (
    <Show when={props.quest && (!props.currentOnly || shown().length > 0)}>
      <View role="group" frame={look().frame} feedback={look().feedback} label={props.heading ?? props.quest?.title} class={`relative w-hud-objectives max-w-full flex-col gap-y-2 pointer-events-none ${look().class} ${props.class ?? ""}`}>
        <Show when={props.heading}>
          <Text class={`relative text-start ${look().piece("heading")}`}>{props.heading}</Text>
        </Show>
        <Text class={`relative text-start ${look().piece("title")}`}>{props.quest?.title ?? ""}</Text>
        <View role="list" class="relative flex-col gap-y-1.5">
          <For each={shown()} key={(o) => o.id}>
            {(o) => (
              <View role="listitem" class="group/part flex-row items-start gap-x-2" data-done={o().done === true || undefined} data-failed={o().failed === true || undefined} data-optional={o().optional === true || undefined}>
                <View class="size-icon-sm flex-none items-center justify-center">
                  <Show
                    when={o().done}
                    fallback={<View class={look().piece("mark")} />}
                  >
                    <Icon name="check" class={look().piece("check")} />
                  </Show>
                </View>
                <Text
                  class={`flex-1 min-w-0 text-start ${look().piece("text")}`}
                >
                  {o().text}
                </Text>
                <Show when={o().count}>
                  <Text class={`flex-none ${look().piece("count")}`}>{o().count}</Text>
                </Show>
              </View>
            )}
          </For>
        </View>
        <Show when={props.children}>
          <View class="relative flex-row items-end gap-x-6 pt-1">{props.children}</View>
        </Show>
      </View>
    </Show>
  );
}
