import type { World } from "@origingame/engine";
import { useStore, Show, View, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  AmmoCounter,
  Crosshair,
  DamageNumbers,
  HitFeedback,
  OverheadBars,
  ShooterAbilities,
  ShooterPickups,
  ShooterRadar,
  ShooterRound,
  ShooterVitals,
} from "@origingame/engine/ui/components";
import { shooterHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(shooterHud(world));
  const reloadProgress = () => (state().reloading >= 0 ? state().reloading : undefined);
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HitFeedback
        flash={state().hurtFlash}
        critical={state().health > 0 && state().health <= 2}
        hits={state().damageDirs}
      />
      <OverheadBars bars={state().enemyBars} height={0} />
      <DamageNumbers hits={state().hits} />
      <HudDock slot="minimap" class="max-w-pane-xs">
        <ShooterRadar {...state().radar} />
      </HudDock>
      <HudDock slot="feed" class="max-w-pane-xs">
        <ShooterPickups
          items={state().pickups.map((p) => ({
            ...p,
            name: t(p.name),
          }))}
        />
      </HudDock>
      <HudDock slot="banner" class="max-w-pane-sm">
        <ShooterRound
          round={state().wave}
          clock={state().clock}
          ours={state().kills}
          theirs={state().breaches}
          urgent={state().breaches > 0}
        />
      </HudDock>
      <Show when={state().reticle.centered}>
        <View class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2">
          <Crosshair
            spread={state().spread}
            aimed={state().aimed}
            hit={state().hit}
            hitAt={state().hitAt}
            reload={reloadProgress()}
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
            reload={reloadProgress()}
          />
        </View>
      </Show>
      <HudDock slot="vitals" class="w-full max-w-pane-xs">
        <ShooterVitals
          health={state().health}
          healthMax={state().healthMax}
          ghost={state().healthGhost}
          shieldMax={0}
          low={0.4}
        />
      </HudDock>
      <HudDock slot="abilities" class="max-w-pane-sm">
        <ShooterAbilities
          slots={state().abilities.map((a) => ({
            ...a,
            name: t(a.name),
          }))}
        />
      </HudDock>
      <HudDock slot="ammo" class="max-w-pane-xs">
        <AmmoCounter
          weapon={t(state().weaponKey)}
          mode={state().mode}
          magazine={state().magazine}
          capacity={state().capacity}
          reserve={state().reserve}
          reloading={state().reloading}
          secondary={t(state().secondaryKey)}
          secondaryAmmo={state().secondaryAmmo}
          secondaryKey={state().secondarySwapKey}
        />
      </HudDock>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(shooterHud(world));
  return (
    <RigTouchControls
      aimStick={true}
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
