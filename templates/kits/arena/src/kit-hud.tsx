import type { World } from "@origingame/engine";
import { useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  AbilityBar,
  Combo,
  DamageNumbers,
  StatBar,
  StatusGrid,
} from "@origingame/engine/ui/components";
import { arenaHud } from "./hud-state.ts";
import { sendArenaUi } from "./kit.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(arenaHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HudDock slot="banner" fallbackZone="top-center" class="max-w-pane-md">
        <View class="@container px-3 py-2 bg-surface rounded-panel flex-row items-center gap-2">
          <Text class="text-sm font-semibold text-fg whitespace-nowrap">
            {t("kit.arena.banner", {
              wave: state().wave,
              waves: state().waves,
              left: state().left,
              score: state().score,
            })}
          </Text>
        </View>
      </HudDock>
      <Show when={state().buffs.length > 0}>
        <HudDock slot="status" fallbackZone="top-start" class="max-w-pane-xs">
          <StatusGrid
            buffs={state().buffs.map((b) => ({
              id: b.id,
              icon: b.icon,
              name: t(b.nameKey),
              remaining: b.remaining,
              duration: b.duration,
              expiring: b.expiring,
            }))}
          />
        </HudDock>
      </Show>
      <HudDock slot="feed" fallbackZone="top-end" class="max-w-pane-xs">
        <Combo
          count={state().comboCount}
          multiplier={state().comboCount >= 3 ? 2 : 1}
          remaining={state().comboRemaining}
          state={state().comboState}
          label={t("kit.arena.combo")}
          hideWhenIdle={true}
        />
      </HudDock>
      <DamageNumbers hits={state().hits} />
      <HudDock slot="vitals" fallbackZone="bottom-start" class="w-full max-w-pane-xs">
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
      <HudDock slot="abilities" fallbackZone="bottom-center" class="max-w-pane-sm pointer-events-auto">
        <AbilityBar
          slots={state().abilities.map((s) => ({
            id: s.id,
            icon: s.icon,
            name: t(s.nameKey),
            action: s.action,
            hotkey: s.hotkey,
            cooldown: s.cooldown,
            cooldownMax: s.cooldownMax,
            cost: "",
            unaffordable: false,
            locked: false,
            active: s.active,
            count: s.count,
          }))}
          onUse={(_, id) => {
            if (id === "dash" || id === "shockwave") sendArenaUi(world, "cast-ability", id);
          }}
        />
      </HudDock>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(arenaHud(world));
  const dash = () => state().dashTouch;
  const shock = () => state().shockwaveTouch;
  return (
    <RigTouchControls
      actions={[
        { id: "attack", action: "kit.attack", label: t("kit.touch.attack"), icon: "sword", role: "primary" },
        {
          id: "dash",
          action: "kit.dash",
          label: t("kit.touch.dash"),
          icon: "bolt",
          cooldown: dash().left,
          cooldownMax: dash().total,
          charges: dash().charges,
          maxCharges: dash().max,
          disabled: dash().disabled,
        },
        {
          id: "shockwave",
          action: "kit.shockwave",
          label: t("kit.arena.touch.shockwave"),
          icon: "fire",
          role: "quick",
          cooldown: shock().left,
          cooldownMax: shock().total,
          charges: shock().charges,
          maxCharges: shock().max,
          disabled: shock().disabled,
        },
      ]}
    />
  );
}
