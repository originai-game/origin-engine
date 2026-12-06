import { Show, Text, View, packClass } from "@origingame/engine/ui";
import { MenuEntry, MenuList, ScreenStage } from "@origingame/engine/ui/controls";
import { BossBar, CardFace, MinimapView, VitalsPanel, Wordmark } from "@origingame/engine/ui/game";
import { fixtures as vitals, type VitalsPanelProps } from "@origingame/engine/ui/components/hud/vitals-panel.tsx";
import { fixtures as minimap, type MinimapViewProps } from "@origingame/engine/ui/components/world/minimap-view.tsx";
import type { Texture, UiMaterial } from "@origingame/engine";

export interface ReelCard {
  readonly id: string;
  readonly name: string;
  readonly cost: string;
  readonly type: string;
  readonly typeLabel: string;
  readonly rarity: string;
  readonly text: string;
  readonly art: Texture | 0;
  readonly material: { shader: UiMaterial; params: Record<string, number | readonly number[]> } | undefined;
  readonly lift: number;
}

export interface ReelProps {
  mode: string;
  cards: ReadonlyArray<ReelCard>;
  burn: number;
  portrait: Texture | 0;
  keyArt: Texture | 0;
}

const press = () => {};

/** A card's UI material; the burning card's progress follows the clock. */
const finish = (c: ReelCard, burn: number) =>
  c.material && (c.id === "burn" ? { ...c.material, params: { ...c.material.params, progress: burn } } : c.material);

/** The page's UI reel over the wanderer's walk: a hand of cards, an RPG HUD, the pause screen or the main menu. */
export function Reel(props: ReelProps) {
  return (
    <View class="absolute inset-0">
      <Show when={props.mode === "cards" || props.mode === "plain"}>
        <View class="absolute inset-x-0 bottom-0 flex-row justify-center items-end gap-5 pb-24">
          {props.cards.map((c) => (
            <View class={`w-4xl h-6xl ${c.lift > 0 ? "mb-6" : ""}`} material={props.mode === "plain" ? undefined : finish(c, props.burn)}>
              <CardFace name={c.name} cost={c.cost} icon="fire" art={c.art} type={c.type} typeLabel={c.typeLabel} rarity={c.rarity} text={c.text} />
            </View>
          ))}
        </View>
      </Show>
      <Show when={props.mode === "rpg"}>
        <View class="absolute top-lg start-lg w-7xl">
          <VitalsPanel {...(vitals.default as VitalsPanelProps)} name="Wanderer" portrait={props.portrait} health={612} />
        </View>
        <View class="absolute bottom-0 inset-x-0 items-center pb-24">
          <View class="w-pane-sm"><BossBar name="The Drowned Keeper" epithet="Warden of the Reef" value={72} max={100} /></View>
        </View>
        <View class="absolute top-0 end-0 pt-44 pe-4">
          <View class="size-5xl">
            <MinimapView {...(minimap.default as MinimapViewProps)} zoom={0.5} zone="Lantern Coast" detail="17:54" />
          </View>
        </View>
      </Show>
      <Show when={props.mode === "pause"}>
        <ScreenStage stageClass="@container/stage" screen="paused" veil="side" mainClass="items-start justify-center gap-y-xl">
          <View class="gap-y-xs">
            <Text role="heading" level={1} class={`text-display-xl ${packClass("Screen", "heading")}`}>Paused</Text>
            <Text class={packClass("Screen", "note")}>Reach the lighthouse</Text>
          </View>
          <MenuList wrap label="Paused">
            <MenuEntry id="resume" label="Resume" size="md" autofocus onPress={press} />
            <MenuEntry id="settings" label="Settings" size="md" onPress={press} />
            <MenuEntry id="controls" label="Controls" size="md" onPress={press} />
            <MenuEntry id="save" label="Save Game" size="md" onPress={press} />
            <MenuEntry id="load" label="Load Game" size="md" onPress={press} />
            <MenuEntry id="quit-to-menu" label="Quit to menu" size="md" danger minor onPress={press} />
          </MenuList>
        </ScreenStage>
      </Show>
      <Show when={props.mode === "menu"}>
        <ScreenStage stageClass="@container/stage" screen="menu" keyArt={props.keyArt} veil="side" mainClass="items-start justify-center gap-y-2xl">
          <Wordmark name="The Last Light" tagline="The lighthouse is lit" align="start" size="menu" />
          <MenuList label="The Last Light">
            <MenuEntry id="continue" label="Continue" line="Chapter 1 · The cliff path" autofocus onPress={press} />
            <MenuEntry id="new" label="New Game" onPress={press} />
            <MenuEntry id="settings" label="Settings" onPress={press} />
            <MenuEntry id="credits" label="Credits" minor onPress={press} />
          </MenuList>
        </ScreenStage>
      </Show>
    </View>
  );
}
