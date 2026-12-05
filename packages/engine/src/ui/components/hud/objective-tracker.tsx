import { ObjectiveList } from "./objective-list";

export interface ObjectiveTrackerProps {
  /** The quest or chapter, as the heading; kept even when compact. */
  title: string;
  /** The objectives in order, each { id, label, progress, done, steps }: id a stable key, label its words, progress 0–1 on a bar (hidden once done), steps above one divides the track into that many cells. The first not done is current. */
  objectives: ReadonlyArray<{ id: string; label: string; progress: number; done: boolean; steps: number }>;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * The player's objectives for a quest or chapter, each with its progress
 * bar, the first unfinished one current. Compact slots show the current
 * step and the final step once it is completed.
 *
 * Also known as: mission tracker, goal tracker, task tracker, objectives hud, progress tracker, mission objectives.
 */
export function ObjectiveTracker(props: ObjectiveTrackerProps) {
  const firstUndone = () => props.objectives.findIndex((o) => !o.done);
  return (
    <ObjectiveList
      appearance="progress" heading={props.title} keepHeading
      items={props.objectives.map((o, i) => ({
        id: o.id, text: o.label, progress: o.progress, done: o.done, steps: o.steps,
        current: i === firstUndone(), closing: i === props.objectives.length - 1 && o.done,
      }))}
      class={props.class}
    />
  );
}

export const fixtures: Record<string, Partial<ObjectiveTrackerProps>> = {
  default: {"title":"The Lighthouse","objectives":[{"id":"a","label":"Find the keeper","progress":1,"done":true,"steps":0},{"id":"b","label":"Light the lamps 2/5","progress":0.4,"done":false,"steps":5}]},
};
