import type { World, UiReadable } from "@origingame/engine";
import { mount, useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { Combo, DamageNumbers, StatBar } from "@origingame/engine/ui/components";
import { platformerHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mount(world, () => {
    const view = useStore(shellView);
    const state = useStore(platformerHud(world));
    return (
      <Show when={view() === "playing"}>
        <View class="absolute inset-0 pointer-events-none">
          <View class="absolute top-hud-4 left-hud-4 flex-col gap-2 w-60">
            <StatBar value={state().health} max={state().healthMax} kind="health" icon="heart" showValue={true} />
            <View class="flex-row items-center gap-2 px-3 py-1.5 bg-surface rounded-panel">
              <Text class="text-sm font-semibold text-fg">
                {t("kit.platformer.gems", { gems: state().gems, goal: state().gemGoal })}
              </Text>
              <Text class="text-xs text-fg-muted">
                {state().gateOpen ? t("kit.platformer.gate.open") : t("kit.platformer.gate.locked")}
              </Text>
            </View>
          </View>
          <View class="absolute top-hud-4 right-hud-4 mt-14">
            <Combo
              count={state().comboCount}
              multiplier={state().comboCount >= 2 ? 2 : 1}
              remaining={state().comboRemaining}
              state={state().comboState}
              label={t("kit.platformer.combo")}
              hideWhenIdle={true}
            />
          </View>
          <DamageNumbers hits={state().hits} />
          <View class="absolute inset-x-0 bottom-0 pointer-events-auto">
            <RigTouchControls
              actions={[
                { id: "jump", action: "kit.jump", label: t("kit.touch.jump"), icon: "arrow-up", primary: true },
                { id: "attack", action: "kit.attack", label: t("kit.touch.attack"), icon: "sword" },
                { id: "dash", action: "kit.dash", label: t("kit.touch.dash"), icon: "bolt" },
              ]}
            />
          </View>
        </View>
      </Show>
    );
  }, {}, { layer: "hud" });
}
