import type { UiReadable, World } from "@origingame/engine";
import { For, Text, View } from "@origingame/engine/ui";
import { StrategyResources } from "@origingame/engine/ui/components";
import { HudHint, HudMeter, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { strategyHud, type StrategyPresentation } from "./hud-state.ts";

export function StrategyHud(props: { state: () => StrategyPresentation }) {
  return <>
    <View class="absolute top-4 left-4">
      <StrategyResources tier={`Turn ${props.state().turn}`} resources={[{ id: "gold", name: "Gold", icon: 0, glyph: "coin", amount: String(props.state().gold), cap: "", rate: "+3 / turn", trend: "gain", note: "", warn: props.state().gold < 2 }]} />
    </View>
    <View class="absolute top-4 right-4 p-3 gap-y-3 bg-surface rounded-panel" label="Battlefronts">
      <For each={props.state().lanes} key={(lane) => lane.id}>{(lane, i) =>
        <View class="p-2 gap-y-1 rounded-control bg-well data-selected:bg-tile-pressed" data-selected={i() === props.state().lane}>
          <Text class="font-bold">{i() === props.state().lane ? "▶ " : ""}{lane().id} · Reserves {lane().reserves}</Text>
          <HudMeter label={`Front ${lane().front} / 6`} value={lane().front} max={6} />
        </View>
      }</For>
      <Text class="text-caption">{props.state().gold >= 2 ? "E · Recruit for 2 gold" : "Need 2 gold to recruit"}</Text>
    </View>
    <HudHint>W/S select lane · E recruit · Space advance (+3 gold). Reach front 6; no front may reach 0.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "Enemy fortress captured!" : props.state().ended === 2 ? "A lane fell" : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, strategyHud(world), (state) => <StrategyHud state={state} />);
}
