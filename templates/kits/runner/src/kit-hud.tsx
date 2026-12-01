import type { World } from "@origingame/engine";
import { Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  AbilityBar,
  DamageNumbers,
  HudEffect,
  ProgressBar,
  StatBar,
} from "@origingame/engine/ui/components";
import { runnerHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(runnerHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HudDock slot="vitals" fallbackZone="top-start" class="w-full max-w-pane-xs">
        <View class="@container w-full gap-2">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
          />
          <Show when={state().shieldRemaining >= 0}>
            <HudEffect
              name={t("kit.runner.shield")}
              glyph="shield"
              remaining={state().shieldRemaining}
              label={state().shieldLabel}
            />
          </Show>
        </View>
      </HudDock>

      <HudDock slot="banner" fallbackZone="top-center" class="w-full max-w-pane-sm">
        <ProgressBar
          value={state().progress}
          label={t("kit.runner.distance", {
            dist: state().distance,
            goal: state().finishDistance,
          })}
          valueText={t("kit.runner.speed", { speed: state().speed })}
          showValue={true}
          tone={state().boosting ? "info" : "success"}
        />
      </HudDock>

      <HudDock slot="combo" fallbackZone="top-end" class="max-w-pane-xs">
        <View class="@container px-3 py-1.5 bg-surface rounded-panel gap-0.5">
          <Text class="text-sm font-semibold tabular-nums text-fg">
            {t("kit.runner.score", { score: state().score })}
          </Text>
          <Text class="text-xs tabular-nums text-fg-muted">
            {t("kit.runner.coins", { coins: state().coins })}
          </Text>
        </View>
      </HudDock>

      <HudDock slot="abilities" fallbackZone="bottom-center" class="max-w-pane-xs">
        <AbilityBar
          slots={[
            {
              id: "boost",
              icon: "bolt",
              name: t("kit.runner.boost"),
              action: "kit.boost",
              hotkey: state().boostKey,
              cooldown: state().boostLeft,
              cooldownMax: state().boostTotal,
              cost: "",
              unaffordable: false,
              locked: false,
              active: state().boosting,
            },
          ]}
        />
      </HudDock>

      <DamageNumbers hits={state().hits} />
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(runnerHud(world));
  return (
    <RigTouchControls
      actions={[
        { id: "jump", action: "kit.jump", label: t("kit.touch.jump"), icon: "jump", role: "primary" },
        { id: "slide", action: "kit.slide", label: t("kit.runner.slide"), icon: "chevronDown" },
        {
          id: "boost",
          action: "kit.boost",
          label: t("kit.runner.boost"),
          icon: "bolt",
          role: "quick",
          cooldown: state().boostLeft,
          cooldownMax: state().boostTotal,
        },
      ]}
    />
  );
}
