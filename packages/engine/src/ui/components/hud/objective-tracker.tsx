import { ObjectiveList } from "./objective-list";

export interface ObjectiveTrackerProps {
  /** The quest or chapter. */
  title: string;
  /** Progress is 0–1; steps above one divides the track into that many cells. */
  objectives: ReadonlyArray<{ id: string; label: string; progress: number; done: boolean; steps: number }>;
  class?: string | undefined;
}

/** Progress objectives; compact slots show the current step and the final completed step. */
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
