import type { UiReadable, World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { Pips } from "@origingame/engine/ui/components";
import { HudHint, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { platformerHud, type PlatformerPresentation } from "./hud-state.ts";

export function PlatformerHud(props: { state: () => PlatformerPresentation }) {
  return <>
    <View class="absolute top-4 left-4 p-3 gap-y-2 bg-surface rounded-panel" label="Course progress">
      <Pips label="Coins" icon="coin" tone="primary" items={Array.from({ length: props.state().coinGoal }, (_, i) => ({ id: String(i), value: i < props.state().coins ? 1 : 0 }))} />
      <Text class="text-caption tabular-nums">Jumps {props.state().jumps}</Text>
    </View>
    <View class="absolute top-4 right-4 p-3 bg-surface rounded-panel">
      <Text class="font-semibold">{props.state().coins === props.state().coinGoal ? "EXIT OPEN · Reach the green marker" : "EXIT LOCKED · Collect every coin"}</Text>
    </View>
    <HudHint>A/D move · Space jump · Collect three coins, then reach the green exit.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "Course cleared!" : props.state().ended === 2 ? "Fell into the gap" : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, platformerHud(world), (state) => <PlatformerHud state={state} />);
}
