import type { World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { RhythmLaneKeys, RhythmScoreHud, RhythmSongProgress } from "@origingame/engine/ui/components";
import { HudHint, HudOutcome, playingHud } from "./kit-hud-layout.tsx";
import { rhythmHud, type RhythmPresentation } from "./hud-state.ts";

export function RhythmHud(props: { state: () => RhythmPresentation; class?: string }) {
  return <View class={`@container text-fg ${props.class ?? ""}`}>
    <HudDock slot="progress" fallbackZone="top-center" class="w-full max-w-pane-lg"><View class="@container w-full">
      <RhythmSongProgress value={props.state().elapsed / props.state().duration} elapsed={`${props.state().elapsed.toFixed(1)}s`} length={`${props.state().duration.toFixed(1)}s`} />
    </View></HudDock>
    <HudDock slot="score" fallbackZone="top-end" class="max-w-pane-xs"><View class="@container">
      <RhythmScoreHud score={props.state().hits} accuracy="" grade="" />
      <Text class="text-caption">Hits {props.state().hits} / {props.state().total} · Misses {props.state().misses}</Text>
      <Text class="font-semibold">12 hits to clear</Text>
    </View></HudDock>
    <HudDock slot="lanes" fallbackZone="bottom-center" class="w-full max-w-pane-sm"><View class="@container w-full gap-y-2" label="Timing and lane keys">
      <Text class="text-center font-bold">{props.state().nextKey ? `Next · ${props.state().nextKey} in ${Math.max(0, props.state().untilNext).toFixed(1)}s` : "Chart complete"}</Text>
      <RhythmLaneKeys lanes={props.state().lanes} />
    </View></HudDock>
    <HudHint>A / S / W / D match the four lanes · Press at the gold line · Timing window ±0.16s.</HudHint>
    <HudOutcome text={props.state().ended ? `${props.state().ended === 1 ? "Chart cleared!" : "Try again"} · ${props.state().hits} / ${props.state().total} notes hit` : ""} />
  </View>;
}

export function renderKitHud(world: World) {
  return playingHud(rhythmHud(world), (state) => <RhythmHud state={state} />);
}
