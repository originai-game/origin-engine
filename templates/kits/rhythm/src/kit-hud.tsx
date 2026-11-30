import type { UiReadable, World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { RhythmLaneKeys, RhythmScoreHud, RhythmSongProgress } from "@origingame/engine/ui/components";
import { HudHint, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { rhythmHud, type RhythmPresentation } from "./hud-state.ts";

export function RhythmHud(props: { state: () => RhythmPresentation }) {
  return <>
    <View class="absolute top-0 left-0 right-0">
      <RhythmSongProgress value={props.state().elapsed / props.state().duration} elapsed={`${props.state().elapsed.toFixed(1)}s`} length={`${props.state().duration.toFixed(1)}s`} />
    </View>
    <View class="absolute top-16 right-4">
      <RhythmScoreHud score={props.state().hits} accuracy="" grade="" />
      <Text class="text-caption">Hits {props.state().hits} / {props.state().total} · Misses {props.state().misses}</Text>
      <Text class="font-semibold">12 hits to clear</Text>
    </View>
    <View class="absolute bottom-20 left-1/4 right-1/4 gap-y-2" label="Timing and lane keys">
      <Text class="text-center font-bold">{props.state().nextKey ? `Next · ${props.state().nextKey} in ${Math.max(0, props.state().untilNext).toFixed(1)}s` : "Chart complete"}</Text>
      <RhythmLaneKeys lanes={props.state().lanes} />
    </View>
    <HudHint>A / S / W / D match the four lanes · Press at the gold line · Timing window ±0.16s.</HudHint>
    <HudOutcome text={props.state().ended ? `${props.state().ended === 1 ? "Chart cleared!" : "Try again"} · ${props.state().hits} / ${props.state().total} notes hit` : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, rhythmHud(world), (state) => <RhythmHud state={state} />);
}
