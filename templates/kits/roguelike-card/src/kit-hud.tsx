import type { World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { CardFace } from "@origingame/engine/ui/components";
import { HudHint, HudOutcome, playingHud } from "./kit-hud-layout.tsx";
import { cardHud, type CardPresentation } from "./hud-state.ts";

export function CardHud(props: { state: () => CardPresentation; class?: string }) {
  return <View class={`@container text-fg ${props.class ?? ""}`}>
    <HudDock slot="hand" fallbackZone="top-end" class="w-full max-w-pane-sm"><View class="@container/hand w-full p-3 gap-y-3 bg-surface rounded-panel" label="Hand totals">
      <Text class="text-title font-bold">CARD DUEL · Closest to 21</Text>
      <View class="@Layout.grid grid-cols-2 gap-3">
        <View class="w-full max-w-card h-tile">
          <CardFace name={`You · ${props.state().total}`} cost="" icon="person" art={0} type="skill" typeLabel="Hand total" rarity="common" size="small" text={props.state().total > 21 ? "BUST · Over 21" : `${props.state().draws} cards drawn · E to draw`} />
        </View>
        <View class="w-full max-w-card h-tile">
          <CardFace name={`Dealer · ${props.state().dealer}`} cost="" icon="crown" art={0} type="power" typeLabel="Hand total" rarity="common" size="small" text={props.state().ended ? "Final dealer total" : "Draws to 17 when you stand"} />
        </View>
      </View>
    </View></HudDock>
    <HudHint>E draw · Space stand · Over 21 busts; the dealer draws to 17.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "You win!" : props.state().ended === 2 ? "House wins" : props.state().ended === 3 ? "Tie" : ""} />
  </View>;
}

export function renderKitHud(world: World) {
  return playingHud(cardHud(world), (state) => <CardHud state={state} />);
}
