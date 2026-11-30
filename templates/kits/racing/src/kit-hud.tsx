import type { UiReadable, World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { Pips } from "@origingame/engine/ui/components";
import { HudHint, HudMeter, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { racingHud, type RacingPresentation } from "./hud-state.ts";

// This race models speed and chassis hits, not gears, fuel or engine RPM.
export function RacingHud(props: { state: () => RacingPresentation }) {
  return <>
    <View class="absolute top-4 left-4 p-3 gap-y-2 bg-surface rounded-panel">
      <HudMeter label={`${Math.floor(props.state().distance)} / ${props.state().finish} m`} value={props.state().distance} max={props.state().finish} />
      <Pips label="Chassis" icon="shield" tone="info" items={Array.from({ length: props.state().damageMax }, (_, i) => ({ id: String(i), value: i < props.state().damageMax - props.state().damage ? 1 : 0 }))} />
      <Text class="text-caption">Hits {props.state().damage} / {props.state().damageMax}</Text>
    </View>
    <View class="absolute bottom-20 right-4 p-4 items-end bg-surface rounded-panel" label="Speedometer">
      <Text class="text-6xl font-bold italic tabular-nums">{Math.floor(props.state().speed * 3.6)}</Text>
      <Text class="text-caption font-bold">km/h</Text>
      <HudMeter label="Road speed" value={props.state().speed} max={45} />
    </View>
    <HudHint>W accelerate · S brake · A/D steer around red barriers. Three hits wreck the chassis.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "Finish line!" : props.state().ended === 2 ? "Chassis wrecked" : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, racingHud(world), (state) => <RacingHud state={state} />);
}
