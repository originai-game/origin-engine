import type { World } from "@origingame/engine";
import { useStore, Show, View, t } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  DamageNumbers,
  InteractionPrompt,
  RpgBackpack,
  RpgConversation,
  RpgQuestTracker,
  RpgSkills,
  RpgVitals,
} from "@origingame/engine/ui/components";
import { rpgHud } from "./hud-state.ts";
import { sendRpgUi } from "./kit.ts";
import { RigTouchControls } from "./rig/touch.tsx";

export function renderKitHud(world: World) {
  const state = useStore(rpgHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <HudDock slot="objectives" class="max-w-pane-sm">
        <RpgQuestTracker
          label={t("kit.rpg.quest.label")}
          name={t(state().questNameKey)}
          steps={state().questSteps.map((s) => ({
            id: s.id,
            text: t(s.textKey),
            done: s.done,
            tag: s.tag,
          }))}
          distance=""
        />
      </HudDock>
      <Show
        when={
          state().prompt.visible &&
          !state().conversation.open &&
          !state().bagOpen
        }
      >
        <InteractionPrompt
          entity={state().prompt.entity}
          height={1.35}
          action="kit.interact"
          verb={t(state().prompt.verbKey)}
          name={t(state().prompt.nameKey)}
        />
      </Show>
      <DamageNumbers hits={state().hits} />
      <HudDock slot="vitals" class="max-w-pane-sm">
        <View class="@container p-3 bg-surface rounded-panel">
          <RpgVitals {...state().vitals} name={t("kit.rpg.hero")} />
        </View>
      </HudDock>
      <HudDock slot="abilities" class="max-w-pane-sm">
        <RpgSkills {...state().skills} />
      </HudDock>
      <Show when={state().conversation.open}>
        <HudDock
          slot="dialogue"
          fallbackZone="center"
          class="w-full max-w-pane-lg pointer-events-auto"
          label={t(state().conversation.speakerKey)}
          onClose={() => sendRpgUi(world, "close-dialogue")}
        >
          <RpgConversation
            speaker={t(state().conversation.speakerKey)}
            portrait={0}
            line={state().conversation.line}
            replies={[]}
            selected=""
            onNext={() => sendRpgUi(world, "close-dialogue")}
          />
        </HudDock>
      </Show>
      <Show when={state().bagOpen}>
        <HudDock
          slot="inventory"
          fallbackZone="center-end"
          class="w-full max-w-pane-sm pointer-events-auto"
          label={t("kit.rpg.bag.title")}
          onClose={() => sendRpgUi(world, "toggle-bag")}
        >
          <RpgBackpack
            title={t("kit.rpg.bag.title")}
            kicker={t("kit.rpg.bag.kicker")}
            tabs={[
              {
                id: "all",
                label: t("kit.rpg.bag.all"),
                count: state().bagItems.length,
              },
            ]}
            tab="all"
            items={state().bagItems.map((item) => ({
              ...item,
              name: t(item.nameKey),
            }))}
            selected=""
            capacity={`${state().bagItems.length} / 8`}
            weight=""
            load={state().bagItems.length / 8}
            gold=""
            onChoose={(_, key) => {
              if (key) sendRpgUi(world, "use-item", key);
            }}
          />
        </HudDock>
      </Show>
    </View>
  );
}

export function renderKitTouch(world: World) {
  const state = useStore(rpgHud(world));
  return (
    <RigTouchControls
      actions={[
        {
          id: "interact",
          action: "kit.interact",
          label: t("kit.touch.interact"),
          icon: "hand",
          primary: true,
        },
        {
          id: "attack",
          action: "kit.attack",
          label: t("kit.touch.attack"),
          icon: "sword",
        },
        {
          id: "heal",
          action: "kit.heal",
          label: t("kit.touch.heal"),
          icon: "potion",
        },
        {
          id: "bag",
          action: "kit.bag",
          label: t("kit.touch.bag"),
          icon: "bag",
        },
      ]}
      disabled={state().conversation.open || state().bagOpen}
    />
  );
}
