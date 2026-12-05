import { For, Show, Text, View, packClass } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudBar } from "./bar";
import { HudLabel, HudPlate } from "./hud-plate";

export interface TrackedObjective {
  /** A stable key for the row. */
  id: string;
  /** The objective's words (Light the lamps); also its progress bar's accessible name. */
  text: string;
  /** The step being worked on (on data-current): it stays shown when the list is compact or narrow. */
  current?: boolean | undefined;
  /** Completed (on data-done): its progress bar is hidden. */
  done?: boolean | undefined;
  /** The final step, just completed (on data-closing): it stays shown when the list is compact or narrow. */
  closing?: boolean | undefined;
  /** A short badge after the words (1 / 3); empty is none. */
  tag?: string | undefined;
  /** Its progress, 0 to 1, on a bar under the words; unset draws no bar. */
  progress?: number | undefined;
  /** Cells the progress bar is split into; 1 or fewer leaves one continuous track. */
  steps?: number | undefined;
}

export interface ObjectiveListProps {
  /** The caption over the list (Main quest), also its accessible name; hidden when compact or narrow unless keepHeading is set. */
  heading: string;
  /** A name under the heading (the quest's); empty is none. */
  title?: string | undefined;
  /** How far to go as the game words it (312 m), on a badge beside the title; shown only with a title; empty is none. */
  distance?: string | undefined;
  /** The objectives, in order. */
  items: ReadonlyArray<TrackedObjective>;
  /** quest (a gold edge and heading, a status region), shooter (a group, hidden entirely with no items) or progress (an accent edge, a status region). */
  appearance: "quest" | "shooter" | "progress";
  /** Hide the whole list: a quest with no name hides even if its steps are still present. */
  hidden?: boolean | undefined;
  /** Keep the heading shown when compact or narrow; progress trackers do. */
  keepHeading?: boolean | undefined;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * A list of objectives or quest steps, the current one marked, each with
 * an optional badge and progress bar; the shared body of the quest and
 * objective trackers. On a tactical HUD plate lit down its start edge
 * (gold for a quest); when compact or narrow only the current and closing
 * steps show, and optional progress is segmented.
 *
 * Also known as: quest log, mission list, task list, quest steps, goals list.
 */
export function ObjectiveList(props: ObjectiveListProps) {
  const slot = useDockedHudSlot();
  return (
    <View
      class={`@container/objectives group/objectives w-full @Layout.text ${packClass("ObjectiveList", "root")} data-empty:hidden ${packClass("Objectives", "frame")} ${packClass("Objectives", "frame", props.appearance)} ${props.class ?? ""}`}
      role={props.appearance === "shooter" ? "group" : "status"} label={props.heading}
      data-empty={props.hidden} data-compact={slot?.().compact}
    >
      <Show when={!props.hidden && (props.items.length > 0 || props.appearance !== "shooter")}>
        <HudPlate variant="tactical" accent="start" tone={props.appearance === "quest" ? "gold" : "accent"} class="w-full gap-1.5 ps-4">
          <View class={`gap-0.5 ${props.keepHeading ? "" : "@max-sm/objectives:hidden group-data-compact/objectives:hidden"}`}>
            <HudLabel class={`@Layout.text whitespace-normal ${props.appearance === "quest" ? packClass("ObjectiveList", "heading", "quest") : packClass("ObjectiveList", "heading", "accent")}`}>{props.heading}</HudLabel>
            <Show when={props.title}>
              <View class="flex-row items-baseline gap-1.5">
                <Text class={`@Layout.text ${packClass("ObjectiveList", "title")}`}>{props.title}</Text>
                <Show when={props.distance}>
                  <Badge tone="neutral" variant="soft" class={`@Layout.content ${packClass("ObjectiveList", "distance")}`}>{props.distance}</Badge>
                </Show>
              </View>
            </Show>
          </View>
          <For each={props.items} key={(item) => item.id}>
            {(item) => (
              <View
                class={`group/objective @Layout.content gap-1 ${packClass("ObjectiveList", "item")} @max-sm/objectives:hidden @max-sm/objectives:data-current:flex @max-sm/objectives:data-closing:flex group-data-compact/objectives:hidden group-data-compact/objectives:data-current:flex group-data-compact/objectives:data-closing:flex ${packClass("Objectives", "row")}`}
                data-current={item().current} data-done={item().done} data-closing={item().closing}
              >
                <View class="flex-row items-center gap-1.5">
                  <View class={`@Layout.content ${packClass("ObjectiveList", "mark")} ${packClass("Objectives", "marker")}`} />
                  <Text class={`@Layout.text ${packClass("ObjectiveList", "text")} ${packClass("Objectives", "text")}`}>{item().text}</Text>
                  <Show when={item().tag}>
                    <Badge tone="neutral" variant="soft" class={`@Layout.content ${packClass("ObjectiveList", "tag")}`}>{item().tag}</Badge>
                  </Show>
                </View>
                <Show when={item().progress !== undefined && !item().done}>
                  <HudBar value={item().progress ?? 0} max={1} segment={(item().steps ?? 0) > 1 ? 1 / (item().steps ?? 1) : 0} tone="objective" name={item().text} class={packClass("Objectives", "progress")} />
                </Show>
              </View>
            )}
          </For>
        </HudPlate>
      </Show>
    </View>
  );
}
