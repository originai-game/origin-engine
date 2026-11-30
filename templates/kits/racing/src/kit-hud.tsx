import type { World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { Pips } from "@origingame/engine/ui/components";
import { HudHint, HudMeter, HudOutcome, playingHud } from "./kit-hud-layout.tsx";
import { racingHud, type RacingPresentation } from "./hud-state.ts";

// This race models speed and chassis hits, not gears, fuel or engine RPM.
export function RacingHud(props: { state: () => RacingPresentation; class?: string }) {
  return <View class={`@container text-fg ${props.class ?? ""}`}>
    <HudDock slot="progress" fallbackZone="top-start" class="w-full max-w-pane-xs"><View class="@container w-full p-3 gap-y-2 bg-surface rounded-panel">
      <HudMeter label={`${Math.floor(props.state().distance)} / ${props.state().finish} m`} value={props.state().distance} max={props.state().finish} />
      <Pips label="Chassis" icon="shield" tone="info" items={Array.from({ length: props.state().damageMax }, (_, i) => ({ id: String(i), value: i < props.state().damageMax - props.state().damage ? 1 : 0 }))} />
      <Text class="text-caption">Hits {props.state().damage} / {props.state().damageMax}</Text>
    </View></HudDock>
    <HudDock slot="speed" fallbackZone="bottom-end" class="w-full max-w-pane-xs"><View class="@container w-full p-4 items-end bg-surface rounded-panel" label="Speedometer">
      <Text class="text-6xl font-bold italic tabular-nums">{Math.floor(props.state().speed * 3.6)}</Text>
      <Text class="text-caption font-bold">km/h</Text>
      <HudMeter label="Road speed" value={props.state().speed} max={45} />
    </View></HudDock>
    <HudHint>W accelerate · S brake · A/D steer around red barriers. Three hits wreck the chassis.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "Finish line!" : props.state().ended === 2 ? "Chassis wrecked" : ""} />
  </View>;
}

export function renderKitHud(world: World) {
  return playingHud(racingHud(world), (state) => <RacingHud state={state} />);
}
