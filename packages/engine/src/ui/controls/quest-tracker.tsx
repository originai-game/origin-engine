import { For, Icon, Show, Text, View, type UiChild } from "@origingame/engine/ui";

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
  /** A small heading over the title (`t("hud.objectives")`); none without it. */
  heading?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element (where it stands; its width is the theme's `hud-objectives`). */
  class?: string | undefined;
  /** Classes for the title, in place of its look (`text-base font-semibold text-fg-strong`). */
  titleClass?: string | undefined;
  /** Drawn in a row under the objectives, on the tracker's ground: what the quest gathers, its reward. */
  children?: UiChild;
}

/**
 * The tracked quest on the HUD: its title and the objectives of its current
 * stage, each ticked off as it is done, on a ground of shade that thins
 * toward the scene so the lines read over sky and grass. It draws what `og.story` already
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
      <View role="group" label={props.heading ?? props.quest?.title} class={`relative w-hud-objectives flex-col gap-y-2 ps-4 py-3 pointer-events-none ${props.class ?? ""}`}>
        {/* Its ground: the scrim's shade under the lines, thinning to nothing past them toward the scene, and the accent's rule at its edge. */}
        <View class="absolute inset-0 bg-gradient-to-r rtl:bg-gradient-to-l from-shade/65 to-shade/25" />
        <View class="absolute inset-y-0 start-full w-16 bg-gradient-to-r rtl:bg-gradient-to-l from-shade/25 to-transparent" />
        <View class="absolute inset-y-0 start-0 w-0.5 bg-accent" />
        <Show when={props.heading}>
          <Text class="relative text-xs font-semibold uppercase tracking-[0.2em] text-accent-ink text-start">{props.heading}</Text>
        </Show>
        <Text class={`relative text-start ${props.titleClass ?? "text-base font-semibold text-fg-strong"}`}>{props.quest?.title ?? ""}</Text>
        <View role="list" class="relative flex-col gap-y-1.5">
          <For each={shown()} key={(o) => o.id}>
            {(o) => (
              <View role="listitem" class="flex-row items-start gap-x-2" data-done={o().done === true} data-failed={o().failed === true}>
                <View class="size-icon-sm flex-none items-center justify-center">
                  <Show
                    when={o().done}
                    fallback={<View class={`size-dot-lg rotate-45 ${o().failed ? "bg-danger" : o().optional ? "border border-accent-ink" : "bg-accent-ink"}`} />}
                  >
                    <Icon name="check" class="size-icon-sm text-success" />
                  </Show>
                </View>
                <Text
                  class={`flex-1 min-w-0 text-sm text-start ${
                    o().failed ? "text-danger" : o().done ? "text-fg-muted line-through" : o().optional ? "text-fg-muted" : "text-fg"
                  }`}
                >
                  {o().text}
                </Text>
                <Show when={o().count}>
                  <Text class={`flex-none font-mono text-sm font-semibold tabular-nums ${o().done ? "text-fg-muted" : "text-accent-ink"}`}>{o().count}</Text>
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
