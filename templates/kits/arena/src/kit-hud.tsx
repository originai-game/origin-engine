import type { UiReadable, World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { Pips } from "@origingame/engine/ui/components";
import { HudHint, HudMeter, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { arenaHud, type ArenaPresentation } from "./hud-state.ts";

export function ArenaHud(props: { state: () => ArenaPresentation }) {
  return <>
    <View class="absolute top-4 left-4 p-3 gap-y-3 bg-surface rounded-panel">
      <Pips label="Health" icon="heart" items={Array.from({ length: props.state().healthMax }, (_, i) => ({ id: String(i), value: i < props.state().health ? 1 : 0 }))} />
      <HudMeter label={props.state().cooldown > 0 ? `Strike in ${props.state().cooldown.toFixed(1)}s` : "RADIAL STRIKE READY"} value={props.state().cooldownTotal - props.state().cooldown} max={props.state().cooldownTotal} />
    </View>
    <View class="absolute top-4 right-4 p-3 items-end bg-surface rounded-panel" label="Wave progress">
      <Text class="text-title font-bold tabular-nums">{props.state().foes - props.state().kills} FOES LEFT</Text>
      <Text class="text-caption">Defeated {props.state().kills} / {props.state().foes}</Text>
    </View>
    <HudHint>WASD evade · Space radial strike · Strike within 1.8m; recharge takes 0.65s.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "Arena cleared!" : props.state().ended === 2 ? "Defeated" : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, arenaHud(world), (state) => <ArenaHud state={state} />);
}
