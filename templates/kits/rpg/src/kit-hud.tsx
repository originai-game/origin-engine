import type { World, UiReadable } from "@origingame/engine";
import { mount, useStore, Show, View, t } from "@origingame/engine/ui";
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

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mount(world, () => {
    const view = useStore(shellView);
    const state = useStore(rpgHud(world));
    return (
      <Show when={view() === "playing"}>
        <View class="absolute inset-0 pointer-events-none">
          <View class="absolute top-hud-4 left-hud-4">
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
          </View>
          <Show when={state().prompt.visible && !state().conversation.open && !state().bagOpen}>
            <InteractionPrompt
              entity={state().prompt.entity}
              height={1.35}
              action="kit.interact"
              verb={t(state().prompt.verbKey)}
              name={t(state().prompt.nameKey)}
            />
          </Show>
          <DamageNumbers hits={state().hits} />
          <View class="absolute bottom-hud-4 left-hud-4 p-2 bg-surface rounded-panel">
            <RpgVitals {...state().vitals} name={t("kit.rpg.hero")} />
          </View>
          <View class="absolute bottom-hud-4 right-hud-4">
            <RpgSkills {...state().skills} />
          </View>
          <Show when={state().conversation.open}>
            <View class="absolute inset-x-hud-4 bottom-24 pointer-events-auto">
              <RpgConversation
                speaker={t(state().conversation.speakerKey)}
                portrait={0}
                line={state().conversation.line}
                replies={[]}
                selected=""
                onNext={() => sendRpgUi(world, "close-dialogue")}
              />
            </View>
          </Show>
          <Show when={state().bagOpen}>
            <View class="absolute top-hud-4 right-hud-4 mt-14 w-84 h-80 pointer-events-auto">
              <RpgBackpack
                title={t("kit.rpg.bag.title")}
                kicker={t("kit.rpg.bag.kicker")}
                tabs={[{ id: "all", label: t("kit.rpg.bag.all"), count: state().bagItems.length }]}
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
                onChoose={(_, key) => { if (key) sendRpgUi(world, "use-item", key); }}
              />
            </View>
          </Show>
          <View class="absolute inset-x-0 bottom-0 pointer-events-auto">
            <RigTouchControls
              actions={[
                { id: "interact", action: "kit.interact", label: t("kit.touch.interact"), icon: "hand", primary: true },
                { id: "attack", action: "kit.attack", label: t("kit.touch.attack"), icon: "sword" },
                { id: "heal", action: "kit.heal", label: t("kit.touch.heal"), icon: "potion" },
                { id: "bag", action: "kit.bag", label: t("kit.touch.bag"), icon: "bag" },
              ]}
              disabled={state().conversation.open || state().bagOpen}
            />
          </View>
        </View>
      </Show>
    );
  }, {}, { layer: "hud" });
}
