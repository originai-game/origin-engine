import type { World, UiReadable } from "@origingame/engine";
import { mount, useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { AmmoCounter, Crosshair, DamageNumbers, ShooterAbilities, ShooterRadar, StatBar } from "@origingame/engine/ui/components";
import { shooterHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mount(world, () => {
    const view = useStore(shellView);
    const state = useStore(shooterHud(world));
    return (
      <Show when={view() === "playing"}>
        <View class="absolute inset-0 pointer-events-none">
          <View class="absolute top-hud-4 left-hud-4">
            <ShooterRadar {...state().radar} />
          </View>
          <View class="absolute top-hud-4 left-1/2 -translate-x-1/2 px-4 py-2 bg-surface rounded-panel">
            <Text class="text-sm font-semibold text-fg">
              {t("kit.shooter.status", { wave: state().wave, kills: state().kills, total: state().total })}
            </Text>
          </View>
          <Show when={state().reticle.centered}>
            <View class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2">
              <Crosshair spread={state().spread} aimed={state().aimed} hit={state().hit} hitAt={state().hitAt} />
            </View>
          </Show>
          <Show when={!state().reticle.centered && state().reticle.visible}>
            <View
              class="absolute -translate-x-1/2 -translate-y-1/2"
              style={{ left: `${state().reticle.x}px`, top: `${state().reticle.y}px` }}
            >
              <Crosshair spread={state().spread} aimed={state().aimed} hit={state().hit} hitAt={state().hitAt} />
            </View>
          </Show>
          <DamageNumbers hits={state().hits} />
          <View class="absolute bottom-hud-4 left-hud-4 p-3 w-64 bg-surface rounded-panel">
            <StatBar value={state().health} max={state().healthMax} kind="health" icon="heart" showValue={true} />
          </View>
          <View class="absolute bottom-hud-4 left-1/2 -translate-x-1/2">
            <ShooterAbilities slots={state().abilities} />
          </View>
          <View class="absolute bottom-hud-4 right-hud-4 p-3 bg-surface rounded-panel">
            <AmmoCounter
              weapon={t(state().weaponKey)}
              mode={state().mode}
              magazine={state().magazine}
              capacity={state().capacity}
              reserve={state().reserve}
              reloading={state().reloading}
            />
          </View>
          <View class="absolute inset-x-0 bottom-0 pointer-events-auto">
            <RigTouchControls
              actions={[
                { id: "fire", action: "kit.fire", label: t("kit.touch.fire"), icon: "target", primary: true },
                { id: "dash", action: "kit.dash", label: t("kit.touch.dash"), icon: "bolt" },
                { id: "reload", action: "kit.reload", label: t("kit.touch.reload"), icon: "refresh" },
                { id: "weapon", action: "kit.weapon", label: t("kit.touch.weapon"), icon: "chevronRight" },
              ]}
            />
          </View>
        </View>
      </Show>
    );
  }, {}, { layer: "hud" });
}
