import type { World } from "@origingame/engine";
import { useStore, For, Show, Text, View, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Badge,
  Banner,
  Compass,
  DamageNumbers,
  HitFeedback,
  InteractionPrompt,
  OverheadBars,
  Panel,
  RpgLootFeed,
  RpgQuestTracker,
  ShooterAbilities,
  ShooterRadar,
  StatBar,
  Waypoint,
} from "@origingame/engine/ui/components";
import { openWorldHud } from "./hud-state.ts";
import { rigMeta } from "./rig/rig.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(openWorldHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HitFeedback
        flash={state().hitFlash}
        critical={state().vitals.health > 0 && state().vitals.health <= 2}
      />
      <HudDock slot="minimap" class="max-w-pane-xs">
        <ShooterRadar {...state().radar} />
      </HudDock>
      <Show when={state().lootFeed.length > 0}>
        <HudDock slot="feed" class="max-w-pane-xs pointer-events-none">
          <RpgLootFeed
            items={state().lootFeed.map((item) => ({
              id: item.id,
              name: t(item.nameKey),
              icon: 0,
              glyph: item.glyph,
              rarity: item.rarity,
              label: t(item.buffKey),
              quantity: 1,
              currency: false,
              fading: item.ttl <= 45,
            }))}
          />
        </HudDock>
      </Show>
      <HudDock slot="compass" fallbackZone="top-center" class="max-w-pane-sm">
        <Compass heading={state().heading} pois={state().pois} units="m" />
      </HudDock>
      <HudDock slot="objectives" class="max-w-pane-xs">
        <RpgQuestTracker
          label={t("kit.openworld.tracker.label")}
          name={t("kit.openworld.tracker.title")}
          steps={state().steps.map((s) => ({
            id: s.id,
            text: t(s.textKey),
            done: s.done,
            tag: s.tag,
          }))}
          distance=""
        />
      </HudDock>
      <Show when={state().banner.visible}>
        <HudDock slot="banner" zone="center" class="max-w-pane-sm pointer-events-none">
          <Banner
            title={t(state().banner.titleKey)}
            subtitle={t(state().banner.subtitleKey)}
          />
        </HudDock>
      </Show>
      <For each={state().waypoints} key={(w) => w.id}>
        {(w) => (
          <Waypoint
            entity={w().entity}
            height={rigMeta.is2d ? 0.95 : 3.2}
            kind="objective"
            icon="fire"
            label={t(w().nameKey)}
            distance={w().distance}
            units="m"
            range={w().range}
            occlusion="none"
          />
        )}
      </For>
      <OverheadBars
        bars={state().guardianBars}
        height={rigMeta.is2d ? 0.8 : 2.1}
        maxDistance={28}
      />
      <Show when={state().prompt.visible}>
        <InteractionPrompt
          entity={state().prompt.entity}
          height={rigMeta.is2d ? 1.1 : 1.65}
          action="kit.interact"
          verb={t(state().prompt.verbKey)}
          name={t(state().prompt.nameKey)}
        />
      </Show>
      <DamageNumbers hits={state().hits} />
      <HudDock slot="vitals" class="max-w-pane-sm">
        <Panel variant="tight" class="w-full" bodyClass="gap-1.5">
          <View class="flex-row items-center justify-between gap-2">
            <Text class="text-xs font-bold uppercase tracking-wide text-fg">
              {t("kit.openworld.hero")}
            </Text>
            <Show when={state().vitals.buffs.length > 0}>
              <View class="flex-row flex-wrap items-center justify-end gap-1">
                <For each={state().vitals.buffs} key={(b) => b.id}>
                  {(b) => (
                    <Badge tone={b().tone} variant="soft">
                      {t(b().labelKey)}
                    </Badge>
                  )}
                </For>
              </View>
            </Show>
          </View>
          <StatBar
            bare
            kind="health"
            icon="heart"
            label={t("kit.openworld.vital.health")}
            value={state().vitals.health}
            max={state().vitals.healthMax}
            showValue
            valueInside
          />
          <StatBar
            bare
            kind="stamina"
            icon="bolt"
            label={t("kit.openworld.vital.stamina")}
            value={state().vitals.stamina}
            max={state().vitals.staminaMax}
            showValue
            valueInside
          />
        </Panel>
      </HudDock>
      <HudDock slot="abilities" class="max-w-pane-sm">
        <ShooterAbilities
          slots={state().abilities.map((slot) => ({
            id: slot.id,
            name: t(slot.nameKey),
            glyph: slot.glyph,
            key: slot.key,
            cooldown: slot.cooldown,
            time: slot.time,
            count: slot.count,
            ready: slot.ready,
            disabled: slot.disabled,
          }))}
        />
      </HudDock>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(openWorldHud(world));
  const dash = () => state().dashTouch;
  const pulse = () => state().pulseTouch;
  return (
    <RigTouchControls
      actions={[
        {
          id: "pulse",
          action: "kit.pulse",
          label: t("kit.openworld.touch.pulse"),
          icon: "bolt",
          role: "primary",
          cooldown: pulse().left,
          cooldownMax: pulse().total,
          charges: pulse().charges,
          maxCharges: pulse().max,
          disabled: pulse().disabled,
        },
        {
          id: "dash",
          action: "kit.dash",
          label: t("kit.openworld.touch.dash"),
          icon: "chevronRight",
          cooldown: dash().left,
          cooldownMax: dash().total,
          charges: dash().charges,
          maxCharges: dash().max,
          disabled: dash().disabled,
        },
        { id: "interact", action: "kit.interact", label: t("kit.touch.interact"), icon: "hand" },
      ]}
    />
  );
}
