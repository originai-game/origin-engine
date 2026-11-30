import type { World } from "@origingame/engine";
import { useStore, View, Text, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Combo,
  DamageNumbers,
  StatBar,
} from "@origingame/engine/ui/components";
import { platformerHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(platformerHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HudDock
        slot="vitals"
        fallbackZone="top-start"
        class="w-full max-w-pane-xs"
      >
        <View class="@container w-full gap-2">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
          />
          <View class="flex-row items-center gap-2 px-3 py-1.5 bg-surface rounded-panel">
            <Text class="text-sm font-semibold text-fg">
              {t("kit.platformer.gems", {
                gems: state().gems,
                goal: state().gemGoal,
              })}
            </Text>
            <Text class="text-xs text-fg-muted">
              {state().gateOpen
                ? t("kit.platformer.gate.open")
                : t("kit.platformer.gate.locked")}
            </Text>
          </View>
        </View>
      </HudDock>
      <HudDock slot="combo" fallbackZone="top-end" class="max-w-pane-xs">
        <Combo
          count={state().comboCount}
          multiplier={state().comboCount >= 2 ? 2 : 1}
          remaining={state().comboRemaining}
          state={state().comboState}
          label={t("kit.platformer.combo")}
          hideWhenIdle={true}
        />
      </HudDock>
      <DamageNumbers hits={state().hits} />
    </View>
  );
}

export function renderKitTouch(_world: World) {
  return (
    <RigTouchControls
      actions={[
        {
          id: "jump",
          action: "kit.jump",
          label: t("kit.touch.jump"),
          primary: true,
        },
        {
          id: "attack",
          action: "kit.attack",
          label: t("kit.touch.attack"),
          icon: "sword",
        },
        {
          id: "dash",
          action: "kit.dash",
          label: t("kit.touch.dash"),
          icon: "bolt",
        },
      ]}
    />
  );
}
