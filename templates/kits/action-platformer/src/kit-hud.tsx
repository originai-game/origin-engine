import type { World } from "@origingame/engine";
import { useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Combo,
  DamageNumbers,
  HitFeedback,
  OverheadBars,
  Panel,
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
        <Panel variant="tight" class="w-full" bodyClass="gap-1.5">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
            bare={true}
          />
          <View class="flex-row flex-wrap items-center justify-between gap-2">
            <Text class="text-sm font-semibold tabular-nums text-fg">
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
          <Show when={state().checkpointLit || state().bestScore > 0}>
            <View class="flex-row flex-wrap items-center justify-between gap-2">
              <Show when={state().checkpointLit}>
                <Text class="text-xs font-semibold text-success">
                  {t("kit.platformer.checkpoint.active")}
                </Text>
              </Show>
              <Show when={state().bestScore > 0}>
                <Text class="text-xs tabular-nums text-fg-muted">
                  {t("kit.platformer.best", { score: state().bestScore })}
                </Text>
              </Show>
            </View>
          </Show>
        </Panel>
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
          <Panel variant="plate" class="items-center">
            <Text class="text-sm font-semibold text-fg">
              {t(state().noticeKey, {
                gems: state().gems,
                goal: state().gemGoal,
              })}
            </Text>
          </Panel>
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
