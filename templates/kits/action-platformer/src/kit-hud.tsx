import type { World } from "@origingame/engine";
import { useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Combo,
  DamageNumbers,
  HitFeedback,
  HudCounter,
  HudLabel,
  HudPlate,
  OverheadBars,
  ShooterAbilities,
  StatBar,
} from "@origingame/engine/ui/components";
import { platformerHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(platformerHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HitFeedback flash={state().hitFlash} critical={state().health > 0 && state().health <= 1} />
      <OverheadBars bars={state().enemies} height={0.95} />
      <DamageNumbers hits={state().hits} />

      <HudDock slot="vitals" class="w-full max-w-pane-xs">
        <HudPlate variant="tactical" accent="start" class="w-full gap-y-1.5">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
            bare={true}
          />
          <View class="flex-row flex-wrap items-baseline justify-between gap-x-3 gap-y-0.5">
            <HudCounter class="text-xl">
              {t("kit.platformer.gems", {
                gems: state().gems,
                goal: state().gemGoal,
              })}
            </HudCounter>
            <HudLabel class={state().gateOpen ? "text-success" : ""}>
              {state().gateOpen
                ? t("kit.platformer.gate.open")
                : t("kit.platformer.gate.locked")}
            </HudLabel>
          </View>
          <Show when={state().checkpointLit || state().bestScore > 0}>
            <View class="flex-row flex-wrap items-center justify-between gap-x-3 gap-y-0.5">
              <Show when={state().checkpointLit}>
                <HudLabel class="text-success">
                  {t("kit.platformer.checkpoint.active")}
                </HudLabel>
              </Show>
              <Show when={state().bestScore > 0}>
                <HudLabel>
                  {t("kit.platformer.best", { score: state().bestScore })}
                </HudLabel>
              </Show>
            </View>
          </Show>
        </HudPlate>
      </HudDock>

      <HudDock slot="abilities" class="max-w-pane-xs">
        <ShooterAbilities
          slots={[
            {
              id: "dash",
              glyph: "bolt",
              name: t("kit.touch.dash"),
              key: "Shift",
              cooldown: state().dashTotal > 0 ? state().dashLeft / state().dashTotal : 0,
              time: state().dashLeft > 0.05 ? state().dashLeft.toFixed(1) : "",
              count: 0,
              ready: state().dashLeft <= 0,
              disabled: false,
            },
          ]}
        />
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

      <Show when={state().noticeKey !== ""}>
        <HudDock slot="banner" class="max-w-pane-sm pointer-events-none">
          <HudPlate variant="minimal" side="center" class="items-center">
            <Text class="text-base font-semibold text-fg text-center">
              {t(state().noticeKey, {
                gems: state().gems,
                goal: state().gemGoal,
              })}
            </Text>
          </HudPlate>
        </HudDock>
      </Show>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(platformerHud(world));
  return (
    <RigTouchControls
      aimStick={false}
      actions={[
        { id: "attack", action: "kit.attack", label: t("kit.touch.attack"), icon: "sword", role: "primary" },
        { id: "dash", action: "kit.dash", label: t("kit.touch.dash"), icon: "bolt", cooldown: state().dashLeft, cooldownMax: state().dashTotal },
        { id: "jump", action: "kit.jump", label: t("kit.touch.jump"), icon: "jump", role: "quick" },
      ]}
    />
  );
}
