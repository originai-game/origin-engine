import type { World } from "@origingame/engine";
import { useStore, Show, View, Text, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  AbilityBar,
  BannerQueue,
  Combo,
  DamageNumbers,
  OverheadBars,
  Panel,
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
      <OverheadBars bars={state().enemyBars} height={0} />
      <DamageNumbers hits={state().hits} />
      <HudDock slot="status" fallbackZone="top-start" class="max-w-pane-md gap-2">
        <Panel variant="tight" bodyClass="flex-row items-center gap-2">
          <Text class="text-sm font-semibold text-fg whitespace-nowrap tabular-nums">
            {t("kit.arena.banner", {
              wave: state().wave,
              waves: state().waves,
              name: t(state().waveNameKey),
              left: state().left,
              score: state().score,
            })}
          </Text>
        </Panel>
        <Show when={state().buffs.length > 0}>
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
        </Show>
      </HudDock>
      <BannerQueue
        sound={false}
        items={state().banners.map((b) => ({
          id: b.id,
          glyph: b.glyph,
          kicker: b.kickerWave !== undefined ? t(b.kickerKey, { wave: b.kickerWave }) : t(b.kickerKey),
          title: t(b.titleKey),
          ...(b.subtitleKey ? { subtitle: t(b.subtitleKey) } : {}),
          tone: b.tone,
          leaving: b.ttl <= 18,
        }))}
      />
      <HudDock slot="feed" fallbackZone="top-end" class="max-w-pane-xs">
        <Combo
          count={state().comboCount}
          multiplier={state().comboMultiplier}
          remaining={state().comboRemaining}
          state={state().comboState}
          label={t("kit.arena.combo")}
          hideWhenIdle={true}
        />
      </HudDock>
      <HudDock slot="vitals" fallbackZone="bottom-start" class="w-full max-w-pane-xs">
        <Panel variant="tight" class="w-full">
          <StatBar
            value={state().health}
            max={state().healthMax}
            kind="health"
            icon="heart"
            showValue={true}
            bare={true}
          />
        </Panel>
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
            if (id === "slash" || id === "dash" || id === "shockwave") {
              sendArenaUi(world, "cast-ability", id);
            }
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
