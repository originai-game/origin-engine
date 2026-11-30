import type { World } from "@origingame/engine";
import { useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  AmmoCounter,
  Crosshair,
  DamageNumbers,
  ShooterAbilities,
  ShooterRadar,
  StatBar,
} from "@origingame/engine/ui/components";
import { shooterHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(shooterHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HudDock slot="minimap" class="max-w-pane-xs">
        <ShooterRadar {...state().radar} />
      </HudDock>
      <HudDock slot="banner" fallbackZone="top-center" class="max-w-pane-sm">
        <View class="@container p-3 bg-surface rounded-panel">
          <Text class="text-sm font-semibold text-fg">
            {t("kit.shooter.status", {
              wave: state().wave,
              kills: state().kills,
              total: state().total,
            })}
          </Text>
        </View>
      </HudDock>
      <Show when={state().reticle.centered}>
        <View class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2">
          <Crosshair
            spread={state().spread}
            aimed={state().aimed}
            hit={state().hit}
            hitAt={state().hitAt}
          />
        </View>
      </Show>
      <Show when={!state().reticle.centered && state().reticle.visible}>
        <View
          class="absolute -translate-x-1/2 -translate-y-1/2"
          style={{
            left: `${state().reticle.x}px`,
            top: `${state().reticle.y}px`,
          }}
        >
          <Crosshair
            spread={state().spread}
            aimed={state().aimed}
            hit={state().hit}
            hitAt={state().hitAt}
          />
        </View>
      </Show>
      <DamageNumbers hits={state().hits} />
      <HudDock slot="vitals" class="w-full max-w-pane-xs">
        <View class="@container w-full p-3 bg-surface rounded-panel">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
          />
        </View>
      </HudDock>
      <HudDock slot="abilities" class="max-w-pane-sm">
        <ShooterAbilities slots={state().abilities} />
      </HudDock>
      <HudDock slot="ammo" class="max-w-pane-xs">
        <View class="@container p-3 bg-surface rounded-panel">
          <AmmoCounter
            weapon={t(state().weaponKey)}
            mode={state().mode}
            magazine={state().magazine}
            capacity={state().capacity}
            reserve={state().reserve}
            reloading={state().reloading}
          />
        </View>
      </HudDock>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(shooterHud(world));
  return (
    <RigTouchControls
      actions={[
        { id: "fire", action: "kit.fire", label: t("kit.touch.fire"), icon: "target", role: "primary" },
        { id: "reload", action: "kit.reload", label: t("kit.touch.reload"), icon: "refresh" },
        { id: "weapon", action: "kit.weapon", label: t("kit.touch.weapon"), icon: "swap" },
        {
          id: "dash", action: "kit.dash", label: t("kit.touch.dash"), icon: "bolt", role: "quick",
          cooldown: state().dash.left, cooldownMax: state().dash.total,
          charges: state().dash.charges, maxCharges: state().dash.max,
        },
      ]}
    />
  );
}
