import type { World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { IdleResources } from "@origingame/engine/ui/components";
import { HudHint, HudMeter, HudOutcome, playingHud } from "./kit-hud-layout.tsx";
import { idleHud, type IdlePresentation } from "./hud-state.ts";

export function IdleHud(props: { state: () => IdlePresentation; class?: string }) {
  return <View class={`@container text-fg ${props.class ?? ""}`}>
    <HudDock slot="resources" fallbackZone="top-start" class="w-full max-w-pane-xs"><View class="@container w-full p-3 gap-y-3 bg-surface rounded-panel">
      <IdleResources currencies={[{ id: "coins", icon: "coin", name: "Coins", amount: props.state().coins, value: String(Math.floor(props.state().coins)), rate: "", perSecond: props.state().generators, full: false }]} />
      <HudMeter label={`Bank ${props.state().goal} coins`} value={props.state().coins} max={props.state().goal} />
    </View></HudDock>
    <HudDock slot="purchase" fallbackZone="top-end" class="w-full max-w-pane-xs"><View class="@container w-full p-3 gap-y-2 bg-surface rounded-panel" label="Generator purchase">
      <Text class="text-title font-bold">AUTOMATION · {props.state().generators}</Text>
      <Text class="text-caption">Each generator produces 1 coin / second</Text>
      <HudMeter label={`Next generator · ${props.state().nextCost} coins`} value={props.state().coins} max={props.state().nextCost} />
      <Text class="font-semibold">{props.state().coins >= props.state().nextCost ? "Space · Buy generator" : `Need ${Math.ceil(props.state().nextCost - props.state().coins)} more coins`}</Text>
      <Text class="text-caption text-fg-muted">Manual earnings · {props.state().clicks}</Text>
    </View></HudDock>
    <HudHint>E earn one coin · Space buy generator · Bank 100 coins. Production pauses and saves with the world.</HudHint>
    <HudOutcome text={props.state().won ? "Workshop complete: 100 coins banked!" : ""} />
  </View>;
}

export function renderKitHud(world: World) {
  return playingHud(idleHud(world), (state) => <IdleHud state={state} />);
}
