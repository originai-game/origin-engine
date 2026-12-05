import { For, Text, View, t, packClass } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface RhythmLaneKeysProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The lanes left to right, keyed rows of { id, key, held }: key the input that plays the lane as the game names it (S, LB); held the player holds it now (the cap sinks and lights, with a beat cue each time it changes). Empty draws no caps. */
  lanes: ReadonlyArray<{ id: string; key: string; held: boolean }>;
}

/**
 * Which key plays each lane and which lanes the player is holding now,
 * from `lanes`. The lanes' keycaps under the judgement line: one big bevelled cap per
 * lane spread across the field's width, each sinking and glowing in the
 * HUD's accent while the player holds it, with a lit beam rising from it.
 * The game reads input and names the keys; read only.
 *
 * Also known as: key display, input display, keycaps, receptors, note lanes, key overlay.
 */
export function RhythmLaneKeys(props: RhythmLaneKeysProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/lane-keys-body group/lane-keys @Layout.content flex-row items-end gap-2 w-full max-w-full ${props.class ?? ""}`} role="list" label={t("rhythm.lanes.name")} data-compact={slot?.().compact}>
      <For each={props.lanes ?? []} key={(l) => l.id}>
        {(l) => (
          <View class="group/lane relative @Layout.fill flex-col items-center justify-end" role="listitem" data-held={l().held}>
            <View class={`absolute inset-x-1/4 bottom-full h-4xl pointer-events-none ${packClass("RhythmLaneKeys", "beam")}`} />
            <View
              role="text"
              label={l().held ? t("rhythm.lanes.held", { key: l().key }) : l().key}
              class={`@Layout.text w-full max-w-art h-xxl @max-reflow/lane-keys-body:h-xl group-data-compact/lane-keys:h-xl px-2 flex-row items-center justify-center ${packClass("RhythmLaneKeys", "key")}`}
              data-held={l().held}
              cue="beat"
              cueKey={l().held ? 1 : 0}
            >
              <Text class={`max-w-full text-center whitespace-nowrap overflow-hidden text-ellipsis ${packClass("RhythmLaneKeys", "glyph")}`} data-held={l().held}>{l().key}</Text>
            </View>
          </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmLaneKeysProps>> = {
  default: {"lanes":[{"id":"l1","key":"S","held":true},{"id":"l2","key":"D","held":false},{"id":"l3","key":"F","held":false},{"id":"l4","key":"J","held":true},{"id":"l5","key":"K","held":false},{"id":"l6","key":"L","held":false}]},
  four: {"lanes":[{"id":"a","key":"D","held":false},{"id":"b","key":"F","held":false},{"id":"c","key":"J","held":false},{"id":"d","key":"K","held":false}]},
  overflow: {"lanes":[{"id":"p1","key":"Left Shoulder","held":true},{"id":"p2","key":"Left Trigger","held":false},{"id":"p3","key":"Dpad Up","held":false},{"id":"p4","key":"Y","held":false},{"id":"p5","key":"Right Trigger","held":false},{"id":"p6","key":"Right Shoulder","held":true},{"id":"p7","key":"Space","held":false},{"id":"p8","key":"Enter","held":false}]},
};
