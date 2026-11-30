import type { World, UiReadable } from "@origingame/engine";
import { mount, useStore, Show, View, Text } from "@origingame/engine/ui";
import { AmmoCounter, Crosshair, ShooterRadar, StatBar } from "@origingame/engine/ui/components";
import { hud } from "./kit-support.ts";
import { shooterHud } from "./hud-state.ts";

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mount(world, () => {
    const view = useStore(shellView), state = useStore(shooterHud(world)), status = useStore(hud(world));
    return <Show when={view() === "playing"}>
      <View class="absolute inset-0 pointer-events-none">
        <View class="absolute bottom-4 left-4 p-3 w-70 bg-surface rounded-panel">
          <StatBar value={state().combat.health ?? 0} max={state().combat.healthMax ?? 3} kind="health" icon="heart" showValue={true} />
        </View>
        <View class="absolute bottom-4 right-4 p-3 bg-surface rounded-panel">
          <AmmoCounter weapon={state().combat.weapon ?? ""} mode="auto" magazine={state().combat.magazine ?? 0}
            capacity={state().combat.capacity ?? 24} reserve={state().combat.reserve ?? 0} reloading={state().combat.reloading ?? -1} />
        </View>
        <Show when={state().reticle.visible}>
          <View class="absolute -translate-x-1/2 -translate-y-1/2" style={{ left: `${state().reticle.x}px`, top: `${state().reticle.y}px` }}>
            <Crosshair spread={state().combat.spread ?? 0} aimed={state().combat.aimed ?? false} hit={state().combat.hit ?? "none"} hitAt={state().combat.hitAt ?? 0} />
          </View>
        </Show>
        <View class="absolute top-4 left-4"><ShooterRadar {...state().radar} /></View>
        <View class="absolute top-4 left-1/2 -translate-x-1/2 p-3 bg-surface rounded-panel"><Text>{status()}</Text></View>
      </View>
    </Show>;
  }, {}, { layer: "hud" });
}
