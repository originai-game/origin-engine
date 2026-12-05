import { t } from "@origingame/engine/ui";
import { ObjectiveList } from "./objective-list";
import "./quest-tracker.en.strings.ts";

export interface RpgQuestTrackerProps {
  /** The heading over the quest (Side quest), also its accessible name; empty uses Main quest. */
  label: string;
  /** The quest's name under the heading; empty hides the tracker. */
  name: string;
  /** The quest's steps in order, each { id, text, done, tag? }: id a stable key, text its words, done once finished, tag a short badge after it (1 / 3; empty is none). The first not done is current and stays shown when compact. */
  steps: ReadonlyArray<{ id: string; text: string; done: boolean; tag?: string }>;
  /** How far to the quest's goal as the game words it (312 m), on a badge beside its name; empty is none. */
  distance: string;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * The quest the player is tracking: its name, how far to go and its
 * steps, the first unfinished step current. Read only.
 *
 * Also known as: quest log, quest objectives, mission tracker, journal tracker, quest hud, task list.
 */
export function RpgQuestTracker(props: RpgQuestTrackerProps) {
  const firstUndone = () => props.steps.findIndex((s) => !s.done);
  return (
    <ObjectiveList
      appearance="quest" heading={props.label || t("rpg.quests.main")} title={props.name}
      distance={props.distance} hidden={!props.name}
      items={props.steps.map((step, i) => ({ ...step, current: i === firstUndone() }))}
      class={props.class}
    />
  );
}

export const fixtures: Record<string, Partial<RpgQuestTrackerProps>> = {
  default: {"label":"","name":"The Ninefold Gate","steps":[{"id":"a","text":"Reach the highland ruins","done":true,"tag":""},{"id":"b","text":"Break the Colossus’s guard","done":false,"tag":"1 / 3"},{"id":"c","text":"Light the three rune pillars","done":false,"tag":""}],"distance":"312 m"},
  done: {"label":"Side quest","name":"The Sunken Bell","steps":[{"id":"a","text":"Speak with the oarsman","done":true,"tag":""},{"id":"b","text":"Find the sunken belfry","done":true,"tag":""}],"distance":""},
  overflow: {"label":"Main quest of the second act of the long campaign","name":"The Ninefold Gate beneath the Ashen Vale and the Drowned Abbey","steps":[{"id":"a","text":"Break the guard of the Ashen Colossus before the ninth bell tolls over the vale","done":false,"tag":"12,345 / 99,999"},{"id":"b","text":"Light the three rune pillars","done":false,"tag":""}],"distance":"12,345 km"},
};
