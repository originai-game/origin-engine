import type { World, UiReadable } from "@origingame/engine";
import { mount, useStore, Show, View, Text } from "@origingame/engine/ui";
import { RpgSkills, RpgVitals } from "@origingame/engine/ui/components";
import { hud } from "./kit-support.ts";
import { rpgHud } from "./hud-state.ts";

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mount(world, () => {
    const view = useStore(shellView), state = useStore(rpgHud(world)), status = useStore(hud(world));
    return <Show when={view() === "playing"}>
      <View class="absolute inset-0 pointer-events-none">
        <View class="absolute bottom-4 left-4 p-3 bg-surface rounded-panel"><RpgVitals {...state().vitals} /></View>
        <View class="absolute bottom-4 right-4"><RpgSkills {...state().skills} /></View>
        <View class="absolute top-4 left-4 p-4 bg-surface rounded-panel"><Text>{status()}</Text></View>
      </View>
    </Show>;
  }, {}, { layer: "hud" });
}
