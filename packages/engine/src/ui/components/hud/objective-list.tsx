import { For, Show, Text, View, packClass } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudBar } from "./bar";
import { HudLabel, HudPlate } from "./hud-plate";

export interface TrackedObjective {
  id: string;
  text: string;
  current?: boolean | undefined;
  done?: boolean | undefined;
  closing?: boolean | undefined;
  tag?: string | undefined;
  progress?: number | undefined;
  steps?: number | undefined;
}

export interface ObjectiveListProps {
  heading: string;
  title?: string | undefined;
  distance?: string | undefined;
  items: ReadonlyArray<TrackedObjective>;
  appearance: "quest" | "shooter" | "progress";
  /** A quest with no name hides even if its steps are still present. */
  hidden?: boolean | undefined;
  /** Progress trackers keep their heading when compact. */
  keepHeading?: boolean | undefined;
  class?: string | undefined;
}

/**
 * One objective/quest renderer on a tactical HUD plate lit down its start
 * edge (gold for a quest), including compact filtering and optional
 * segmented progress.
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
