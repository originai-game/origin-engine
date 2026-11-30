import type { World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { Pips } from "@origingame/engine/ui/components";
import { HudHint, HudMeter, HudOutcome, playingHud } from "./kit-hud-layout.tsx";
import { arenaHud, type ArenaPresentation } from "./hud-state.ts";

export function ArenaHud(props: { state: () => ArenaPresentation; class?: string }) {
  return <View class={`@container text-fg ${props.class ?? ""}`}>
    <HudDock slot="vitals" class="w-full max-w-pane-xs"><View class="@container w-full p-3 gap-y-3 bg-surface rounded-panel">
      <Pips label="Health" icon="heart" items={Array.from({ length: props.state().healthMax }, (_, i) => ({ id: String(i), value: i < props.state().health ? 1 : 0 }))} />
      <HudMeter label={props.state().cooldown > 0 ? `Strike in ${props.state().cooldown.toFixed(1)}s` : "RADIAL STRIKE READY"} value={props.state().cooldownTotal - props.state().cooldown} max={props.state().cooldownTotal} />
    </View></HudDock>
    <HudDock slot="wave" fallbackZone="top-end" class="max-w-pane-xs"><View class="@container p-3 items-end bg-surface rounded-panel" label="Wave progress">
      <Text class="text-title font-bold tabular-nums">{props.state().foes - props.state().kills} FOES LEFT</Text>
      <Text class="text-caption">Defeated {props.state().kills} / {props.state().foes}</Text>
    </View></HudDock>
    <HudHint>WASD evade · Space radial strike · Strike within 1.8m; recharge takes 0.65s.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "Arena cleared!" : props.state().ended === 2 ? "Defeated" : ""} />
  </View>;
}

export function renderKitHud(world: World) {
  return playingHud(arenaHud(world), (state) => <ArenaHud state={state} />);
}
