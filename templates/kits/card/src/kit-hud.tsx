import type { UiReadable, World } from "@origingame/engine";
import { Text, View } from "@origingame/engine/ui";
import { CardFace } from "@origingame/engine/ui/components";
import { HudHint, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { cardHud, type CardPresentation } from "./hud-state.ts";

export function CardHud(props: { state: () => CardPresentation }) {
  return <>
    <View class="absolute top-4 right-4 p-3 gap-y-3 bg-surface rounded-panel" label="Hand totals">
      <Text class="text-title font-bold">CARD DUEL · Closest to 21</Text>
      <View class="flex-row gap-x-3">
        <View class="w-40 h-52">
          <CardFace name={`You · ${props.state().total}`} cost="" icon="person" art={0} type="skill" typeLabel="Hand total" rarity="common" size="small" text={props.state().total > 21 ? "BUST · Over 21" : `${props.state().draws} cards drawn · E to draw`} />
        </View>
        <View class="w-40 h-52">
          <CardFace name={`Dealer · ${props.state().dealer}`} cost="" icon="crown" art={0} type="power" typeLabel="Hand total" rarity="common" size="small" text={props.state().ended ? "Final dealer total" : "Draws to 17 when you stand"} />
        </View>
      </View>
    </View>
    <HudHint>E draw · Space stand · Over 21 busts; the dealer draws to 17.</HudHint>
    <HudOutcome text={props.state().ended === 1 ? "You win!" : props.state().ended === 2 ? "House wins" : props.state().ended === 3 ? "Tie" : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, cardHud(world), (state) => <CardHud state={state} />);
}
