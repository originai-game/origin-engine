import type { World } from "@origingame/engine";
import { useStore, Show, View, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Banner,
  Compass,
  DamageNumbers,
  InteractionPrompt,
  RpgQuestTracker,
  RpgVitals,
  ShooterAbilities,
  ShooterRadar,
} from "@origingame/engine/ui/components";
import { openWorldHud } from "./hud-state.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(openWorldHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HudDock slot="minimap" class="max-w-pane-xs">
        <ShooterRadar {...state().radar} />
      </HudDock>
      <HudDock slot="compass" fallbackZone="top-center" class="max-w-pane-md">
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
        <HudDock slot="banner" fallbackZone="center" class="max-w-pane-sm pointer-events-none">
          <Banner
            title={t(state().banner.titleKey)}
            subtitle={t(state().banner.subtitleKey)}
          />
        </HudDock>
      </Show>
      <Show when={state().prompt.visible}>
        <InteractionPrompt
          entity={state().prompt.entity}
          height={1.65}
          action="kit.interact"
          verb={t(state().prompt.verbKey)}
          name={t(state().prompt.nameKey)}
        />
      </Show>
      <DamageNumbers hits={state().hits} />
      <HudDock slot="vitals" class="max-w-pane-sm">
        <View class="@container p-3 bg-surface rounded-panel">
          <RpgVitals {...state().vitals} name={t("kit.openworld.hero")} />
        </View>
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
