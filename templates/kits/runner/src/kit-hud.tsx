import type { World } from "@origingame/engine";
import { Show, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  AbilityBar,
  Combo,
  DamageNumbers,
  HitFeedback,
  HudCounter,
  HudEffect,
  HudLabel,
  HudPlate,
  ProgressBar,
  StatBar,
} from "@origingame/engine/ui/components";
import { runnerHud } from "./hud-state.ts";
import { sendRunnerUi } from "./kit.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(runnerHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HitFeedback flash={state().hitFlash} critical={state().health > 0 && state().health <= 1} />
      <DamageNumbers hits={state().hits} />

      <HudDock slot="vitals" fallbackZone="top-start" class="w-full max-w-pane-xs">
        <HudPlate variant="tactical" accent="start" class="w-full gap-y-1.5">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
            bare={true}
          />
          <Show when={state().shieldRemaining >= 0}>
            <HudEffect
              name={t("kit.runner.shield")}
              glyph="shield"
              remaining={state().shieldRemaining}
              label={state().shieldLabel}
            />
          </Show>
          <Show when={state().magnetRemaining >= 0}>
            <HudEffect
              name={t("kit.runner.magnet")}
              glyph="star"
              remaining={state().magnetRemaining}
              label={state().magnetLabel}
            />
          </Show>
        </HudPlate>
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

      <HudDock slot="combo" fallbackZone="top-end" class="max-w-pane-xs gap-1.5 items-end">
        <HudPlate variant="tactical" accent="end" class="items-end gap-y-0.5">
          <HudCounter class="text-2xl">
            {t("kit.runner.score", { score: state().score })}
          </HudCounter>
          <HudLabel class="text-gold">
            {t("kit.runner.coins", { coins: state().coins })}
          </HudLabel>
          <Show when={state().bestScore > 0}>
            <HudLabel>
              {t("kit.runner.best", { score: state().bestScore })}
            </HudLabel>
          </Show>
        </HudPlate>
        <Combo
          count={state().comboCount}
          multiplier={state().comboCount >= 3 ? 2 : 1}
          remaining={state().comboRemaining}
          state={state().comboState}
          label={t("kit.runner.combo")}
          hideWhenIdle={true}
        />
      </HudDock>

      <HudDock slot="abilities" fallbackZone="bottom-center" class="max-w-pane-xs pointer-events-auto">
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
          onUse={(_, id) => {
            if (id === "boost") sendRunnerUi(world, "cast-ability", id);
          }}
        />
      </HudDock>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(runnerHud(world));
  return (
    <RigTouchControls
      aimStick={false}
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
