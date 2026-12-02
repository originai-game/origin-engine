import { For, Text, View, t, packClass } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface RhythmLaneKeysProps {
  class?: string;
  /** The lanes left to right, keyed rows of { id, key, held }: key the input that plays the lane as the game names it (S, LB); held the player holds it now (the cap lights). */
  lanes: ReadonlyArray<{ id: string; key: string; held: boolean }>;
}

/**
 * The lanes' key caps under the judgement line, spread across the field's
 * width, one per lane, each lit while the player holds it. The game reads
 * input and names the keys; read only.
 */
export function RhythmLaneKeys(props: RhythmLaneKeysProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/lane-keys-body group/lane-keys @Layout.content flex-row items-center gap-1 w-full max-w-full ${props.class ?? ""}`} role="list" label={t("rhythm.lanes.name")} data-compact={slot?.().compact}>
      <For each={props.lanes ?? []} key={(l) => l.id}>
        {(l) => (
          <View class={`@Layout.fill flex-row items-center justify-center`} role="listitem">
            <View
              role="text"
              label={l().held ? t("rhythm.lanes.held", { key: l().key }) : l().key}
              class={`@Layout.text max-w-full min-w-control-sm min-h-control-sm px-1.5 flex-row items-center justify-center ${packClass("RhythmLaneKeys", "key")}`}
              data-held={l().held}
            >
              <Text class={`${packClass("RhythmLaneKeys", "glyph")} text-center`} data-held={l().held}>{l().key}</Text>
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
