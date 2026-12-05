import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import type { Texture } from "@origingame/engine";
import { For, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import { GameTile } from "../base/game-tile";
import "../hud/rpg.en.strings.ts";

export interface QuestDetailProps {
  /** Classes after its own on the window (a placement, a size). */
  class?: string;
  /** The quest's name, its heading; also the window's label. */
  name: string;
  /** Its story so far, as the game writes it; empty hides it. */
  summary: string;
  /** The checklist, keyed rows of { id, text, done, optional, step, progress }: step 0 is a stage, 1 a task under it; done fills its diamond and strikes it; optional says so; progress a count as the game words it (1 / 3), empty hides it. */
  objectives?: ReadonlyArray<{ id: string; text: string; done: boolean; optional: boolean; step: number; progress?: string }>;
  /** The rewards as item slots, keyed rows of { id, icon, label, amount, rarity }: amount the figure on the slot (1,200), empty hides it; rarity common, uncommon, rare, epic or legendary (the slot's rim), empty or absent common. Empty hides the rewards. */
  rewards?: ReadonlyArray<{ id: string; icon: string; label: string; amount?: string; rarity?: string }>;
  /** What kind of quest it is, as the game words it (Main quest), the kicker over its name; empty hides it. */
  label: string;
  /** Who gives it and where, as the game words it (Abbot Hale · Caer Velin); empty hides it. */
  giver?: string;
  /** The quest is offered, not yet taken: the main action reads Accept and reports accept. Default false. */
  offered?: boolean;
  /** The HUD follows this quest: the main action reads Stop tracking on a steel face (unless offered). */
  tracked: boolean;
  /** Show the main action (Accept, Track or Stop tracking). */
  canTrack: boolean;
  /** Show the Show on map action, which reports locate. */
  canLocate: boolean;
  /** Art for a plate at the head of the page (og.load.texture); 0 draws none. */
  scenery: Texture | 0;
  /** Draw the page alone in a well, without its window or its actions, where a host window holds it and offers them (QuestJournal). Default false. */
  bare?: boolean;
  /** Track or Stop tracking: fires when the player presses the main action of a quest not offered, or the `details` action. */
  onTrack?: (e: UiEvent) => void;
  /** Accept the offered quest: fires when the player presses the main action, or `details`, while offered. */
  onAccept?: (e: UiEvent) => void;
  /** Show on map: fires when the player presses Show on map. */
  onLocate?: (e: UiEvent) => void;
}

function section(title: string) {
  return (
    <View class="flex-row items-center gap-3" role="heading" level={3}>
      <Text class={`whitespace-nowrap ${packClass("QuestDetail", "section")}`}>{title}</Text>
      <View class={`@Layout.fill ${packClass("QuestDetail", "rule")}`} />
    </View>
  );
}

function Objectives(props: QuestDetailProps) {
  const firstStage = () => (props.objectives ?? []).findIndex((o) => o.step === 0 && !o.done);
  return (
    <Show when={(props.objectives ?? []).length}>
      <View class="flex-col gap-2" role="group" label={t("rpg.quest.objectives")}>
        {section(t("rpg.quest.objectives"))}
        <View class={`flex-col gap-1 ${packClass("List", "cascade")}`} role="list">
          <For each={props.objectives ?? []} key={(o) => o.id}>
            {(o, i) => (
              <View class={`group/obj flex-row items-baseline gap-3 py-1 data-step1:ms-6 ${packClass("List", "item")}`} role="listitem" label={o().text} checked={o().done} data-step1={o().step === 1} data-current={i() === firstStage()} data-done={o().done}>
                <View class={`@Layout.content size-dot-lg data-step1:size-dot ${packClass("QuestDetail", "check")}`} data-step1={o().step === 1} data-current={i() === firstStage()} data-done={o().done} cue="stamp" cueKey={o().done ? 1 : 0} />
                <Text class={`@Layout.fill ${packClass("QuestDetail", "objective-text")}`}>{o().text}</Text>
                <Show when={o().optional}>
                  <Text class={`@Layout.content whitespace-nowrap ${packClass("QuestDetail", "optional")}`}>{t("rpg.quest.optional")}</Text>
                </Show>
                <Show when={o().progress}>
                  <Text class={`@Layout.content whitespace-nowrap ${packClass("QuestDetail", "progress")}`}>{o().progress}</Text>
                </Show>
              </View>
            )}
          </For>
        </View>
      </View>
    </Show>
  );
}

function Rewards(props: QuestDetailProps) {
  return (
    <Show when={(props.rewards ?? []).length}>
      <View class="flex-col gap-3" role="group" label={t("rpg.quest.rewards")}>
        {section(t("rpg.quest.rewards"))}
        <View class={`flex-row flex-wrap gap-3 ${packClass("List", "cascade")}`} role="list">
          <For each={props.rewards ?? []} key={(r) => r.id}>
            {(r) => (
              <View class={`w-art items-center gap-xs ${packClass("List", "item")}`} role="listitem" label={r().amount ? `${r().amount} ${r().label}` : r().label}>
                <GameTile icon={r().icon} name={r().label} rarity={r().rarity || "common"} size="md">
                  <Show when={r().amount}>
                    <Text class={`absolute bottom-xxs end-xs ${packClass("QuestDetail", "reward-amount")}`}>{r().amount}</Text>
                  </Show>
                </GameTile>
                <Text class={`max-w-full line-clamp-2 text-center ${packClass("QuestDetail", "reward-name")}`}>{r().label}</Text>
              </View>
            )}
          </For>
        </View>
      </View>
    </Show>
  );
}

function Scenery(props: QuestDetailProps) {
  return (
    <Show when={props.scenery !== 0}>
      <View class={`relative w-full h-4xl @Layout.content overflow-hidden ${packClass("QuestDetail", "art")}`}>
        <Image class="absolute inset-0 size-full object-cover" src={props.scenery} />
      </View>
    </Show>
  );
}

/**
 * One quest in full: its name, giver, story so far, objectives checklist and
 * rewards; the player accepts, tracks or locates it. A window whose band
 * carries the quest's name under its kind; its body the story and the
 * objectives on diamond bullets (a done one filled gilt and struck, the
 * first open stage ringed gold, tasks indented under their stage, a count
 * at the end) beside a well of rewards as item slots with their figures and
 * rarity rims; its foot band Show on map and the one gold action, keyed:
 * Accept for an offered quest, Track, or Stop tracking (steel) once
 * tracked. Reports accept, track and locate. Narrow, the rewards fall
 * under the checklist. `bare` draws the page alone in a well.
 *
 * Also known as: quest log, quest journal, mission details, quest info, quest window, objectives.
 */
export function QuestDetail(props: QuestDetailProps) {
  const main = () => props.offered ? t("rpg.quest.accept") : props.tracked ? t("rpg.quest.untrack") : t("rpg.quest.track");
  const act = (e: UiEvent) => (props.offered ? props.onAccept?.(e) : props.onTrack?.(e));
  return (
    <Show
      when={!props.bare}
      fallback={
        <View class={`@Layout.fill min-h-0 ${packClass("QuestDetail", "page")} ${props.class ?? ""}`} label={props.name}>
          <Scroll class="@Layout.fill mask-scroll-y" contentClass="flex-col gap-5 p-5">
            <Scenery {...props} />
            <View class="flex-col gap-2">
              <Show when={props.label}>
                <Text class={packClass("QuestDetail", "kind")}>{props.label}</Text>
              </Show>
              <Text class={packClass("QuestDetail", "name")} role="heading" level={2}>{props.name}</Text>
              <Show when={props.giver}>
                <Text class={packClass("QuestDetail", "giver")}>{props.giver}</Text>
              </Show>
            </View>
            <Show when={props.summary}>
              <Text class={`max-w-pane-md ${packClass("QuestDetail", "summary")}`}>{props.summary}</Text>
            </Show>
            <Objectives {...props} />
            <Rewards {...props} />
          </Scroll>
        </View>
      }
    >
      <Panel
        sound="open"
        onAction={props.canTrack ? { details: act } : undefined}
        class={`@container/quest-detail-body size-full ${props.class ?? ""}`}
        variant="flush"
        icon={props.offered ? "flag" : "quest"}
        title={props.name}
        subtitle={[props.label, props.giver].filter(Boolean).join(" · ")}
        footer={props.canTrack || props.canLocate ? () => (
          <>
            <View class="@Layout.fill" />
            <Show when={props.canLocate}>
              <Button size="sm" leadingIcon="map" label={t("rpg.quest.locate")} onPress={(e) => props.onLocate?.(e)}>
                <Text>{t("rpg.quest.locate")}</Text>
              </Button>
            </Show>
            <Show when={props.canTrack}>
              <Button size="sm" action="details" variant={props.tracked && !props.offered ? "neutral" : "primary"} label={main()} onPress={act}>
                <Text>{main()}</Text>
              </Button>
            </Show>
          </>
        ) : undefined}
      >
        <View class="@Layout.fill min-h-0 flex-row @max-xxl/quest-detail-body:flex-col items-stretch w-full">
          <Scroll class="@Layout.fill min-h-0 min-w-0 mask-scroll-y" contentClass="flex-col gap-5 p-5 @max-xxl/quest-detail-body:p-4">
            <Scenery {...props} />
            <Show when={props.summary}>
              <Text class={`max-w-pane-md ${packClass("QuestDetail", "summary")}`}>{props.summary}</Text>
            </Show>
            <Objectives {...props} />
          </Scroll>
          <Show when={(props.rewards ?? []).length}>
            <View class={`@Layout.content w-2/5 max-w-pane-sm @max-xxl/quest-detail-body:w-auto @max-xxl/quest-detail-body:max-w-full m-5 ms-0 @max-xxl/quest-detail-body:m-4 @max-xxl/quest-detail-body:mt-0 p-4 ${packClass("QuestDetail", "aside")}`}>
              <Rewards {...props} />
            </View>
          </Show>
        </View>
      </Panel>
    </Show>
  );
}

const objectives = [
  { id: "o1", text: "Reach the highland ruins", done: true, optional: false, step: 0, progress: "" },
  { id: "o2", text: "Enter the ruins of Caer Velin", done: false, optional: false, step: 0, progress: "" },
  { id: "o3", text: "Find the abbot’s map", done: true, optional: false, step: 1, progress: "" },
  { id: "o4", text: "Light the rune pillars", done: false, optional: false, step: 1, progress: "1 / 3" },
  { id: "o5", text: "Speak with the gravekeeper before nightfall", done: false, optional: true, step: 1, progress: "" },
  { id: "o6", text: "Descend into the oath-crypt", done: false, optional: false, step: 0, progress: "" },
  { id: "o7", text: "Claim the Hollow Crown", done: false, optional: false, step: 0, progress: "" },
];
const rewards = [
  { id: "g", icon: "coin", label: "Gold", amount: "1,200", rarity: "common" },
  { id: "x", icon: "star", label: "Experience", amount: "3,400", rarity: "uncommon" },
  { id: "p", icon: "potion", label: "Greater tonic", amount: "×3", rarity: "rare" },
  { id: "c", icon: "crown", label: "Crown of Caer Velin", amount: "", rarity: "legendary" },
];

export const fixtures: Record<string, Partial<QuestDetailProps>> = {
  default: { name: "The Hollow Crown", label: "Main quest", giver: "Abbot Hale · Caer Velin", summary: "The crown is said to lie within the ruins of Caer Velin, where the old kings were buried with their oaths. The abbot’s map marks a way in beneath the eastern tower.", objectives, rewards, scenery: 0, offered: false, tracked: false, canTrack: true, canLocate: true },
  tracked: { name: "The Hollow Crown of Caer Velin", label: "Main quest", giver: "Abbot Hale · Caer Velin", summary: "The gravekeeper warns that the oath-bound do not sleep, and that whoever wears the crown inherits every promise its kings broke.", objectives, rewards, scenery: 0, offered: false, tracked: true, canTrack: true, canLocate: true },
  offered: { name: "Wolves at the Mill", label: "Side quest", giver: "Miller Orla · Thornbrook", summary: "Something has been taking sheep from the mill pasture at night. Orla will pay for the pelts.", objectives: [{ id: "w", text: "Hunt the grey wolves", done: false, optional: false, step: 0, progress: "0 / 6" }, { id: "p", text: "Bring the pelts to Orla", done: false, optional: false, step: 0, progress: "" }], rewards: [{ id: "g", icon: "coin", label: "Gold", amount: "250", rarity: "common" }, { id: "b", icon: "bag", label: "Miller’s satchel", amount: "", rarity: "uncommon" }], scenery: 0, offered: true, tracked: false, canTrack: true, canLocate: false },
};
