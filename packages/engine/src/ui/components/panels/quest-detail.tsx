import { Button } from "../../controls/button";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "../hud/rpg.en.strings.ts";

export interface RpgQuestDetailProps {
  /** Classes after its own on the card (a placement, a size). */
  class?: string;
  /** The quest's name, on the art band; also the card's label. */
  name: string;
  /** Its story so far, as the game writes it; empty hides it. */
  summary: string;
  /** The checklist, keyed rows of { id, text, done, optional, step, progress }: step 0 is a stage, 1 a task under it; done ticks its box; optional tags it; progress a count as the game words it (1 / 3), empty hides it. */
  objectives?: ReadonlyArray<{ id: string; text: string; done: boolean; optional: boolean; step: number; progress?: string }>;
  /** The rewards as item tiles, keyed rows of { id, icon, label, amount, rarity }: amount the figure on the tile (1,200), empty hides it; rarity common, uncommon, rare, epic or legendary (the tile's rim), empty or absent common. Empty hides the rewards. */
  rewards?: ReadonlyArray<{ id: string; icon: string; label: string; amount?: string; rarity?: string }>;
  /** What kind of quest it is, as the game words it (Main quest), on a gold tag over the name; empty hides it. */
  label: string;
  /** Who gives it and where, as the game words it (Abbot Hale · Caer Velin); empty hides it. */
  giver?: string;
  /** The quest is offered, not yet taken: the main action reads Accept and reports accept. Default false. */
  offered?: boolean;
  /** The HUD follows this quest: the main action reads Stop tracking on a steel plate (unless offered). */
  tracked: boolean;
  /** Show the main action (Accept, Track or Stop tracking). */
  canTrack: boolean;
  /** Show the Show on map action, which reports locate. */
  canLocate: boolean;
  /** Art for the band at the top (og.load.texture); 0 draws a lit gradient with a glyph (a flag when offered, a crown otherwise). */
  scenery: Texture | 0;
  /** Track or Stop tracking: fires when the player presses the main action of a quest not offered. */
  onTrack?: (e: UiEvent) => void;
  /** Accept the offered quest: fires when the player presses the main action while offered. */
  onAccept?: (e: UiEvent) => void;
  /** Show on map: fires when the player presses Show on map. */
  onLocate?: (e: UiEvent) => void;
}

/**
 * One quest in full: its name, giver, story so far, objectives checklist and
 * rewards; the player accepts, tracks or locates it. As a card: an art band
 * with its kind on a gold tag, its name and who gives it; under it the story
 * so far and the objectives as a checklist (a ticked box when done, the
 * first open stage lit gold, tasks indented under their stage, a count at
 * the end); beside it the rewards as item tiles with their figures and
 * rarity rims, and at its foot Show on map (steel) and the one gold action:
 * Accept for an offered quest, Track, or Stop tracking (steel) once tracked.
 * Reports accept, track and locate. Narrow, the rewards fall under the
 * checklist.
 *
 * Also known as: quest log, quest journal, mission details, quest info, quest window, objectives.
 */
export function RpgQuestDetail(props: RpgQuestDetailProps) {
  const firstStage = () => (props.objectives ?? []).findIndex((o) => o.step === 0 && !o.done);
  const main = () => props.offered ? t("rpg.quest.accept") : props.tracked ? t("rpg.quest.untrack") : t("rpg.quest.track");
  return (
    <View class={`@container/quest-detail-body group/frame flex-col size-full @Layout.pane overflow-hidden ${packClass("Panel", "frame")} ${packClass("Panel", "frame", "flush")} ${packClass("RpgQuestDetail", "frame")} ${props.class ?? ""}`} label={props.name} sound="open">
      {/* Art band */}
      <View class={`relative @Layout.content w-full min-h-4xl @max-reflow/quest-detail-body:min-h-3xl overflow-hidden ${packClass("RpgQuestDetail", "band")}`}>
        <Show when={props.scenery !== 0}>
          <Image class="absolute inset-0 size-full object-cover" src={props.scenery} />
        </Show>
        <Show when={props.scenery === 0}>
          <Icon class={`absolute end-lg top-1/2 -translate-y-1/2 size-4xl ${packClass("RpgQuestDetail", "band-glyph")}`} name={props.offered ? "flag" : "crown"} />
        </Show>
        <View class={`absolute inset-0 ${packClass("RpgQuestDetail", "band-shade")}`} />
        <View class="absolute bottom-0 start-0 end-0 flex-col items-start gap-1.5 px-6 pb-4 @max-reflow/quest-detail-body:px-4">
          <Show when={props.label}>
            <View class={`flex-row items-center gap-1.5 ${packClass("RpgQuestDetail", "kind")}`}>
              <Icon class="size-icon-sm" name="star" />
              <Text class="whitespace-nowrap">{props.label}</Text>
            </View>
          </Show>
          <Text class={`max-w-full ${packClass("RpgQuestDetail", "name")}`} role="heading" level={2}>{props.name}</Text>
          <Show when={props.giver}>
            <Text class={`max-w-full ${packClass("RpgQuestDetail", "giver")}`}>{props.giver}</Text>
          </Show>
        </View>
      </View>
      {/* Body: checklist and rewards */}
      <View class="flex-row @max-reflow/quest-detail-body:flex-col items-stretch w-full @Layout.fill">
        <View class="relative @Layout.fill">
          <Scroll class="absolute inset-0 mask-scroll-y" contentClass="@Layout.content w-full">
            <View class="flex-col gap-4 pt-4 px-6 pb-5 @max-reflow/quest-detail-body:px-4">
              <Show when={props.summary}>
                <Text class={`max-w-pane-md ${packClass("RpgQuestDetail", "summary")}`}>{props.summary}</Text>
              </Show>
              <Show when={(props.objectives ?? []).length}>
                <View class="flex-col gap-2" role="group" label={t("rpg.quest.objectives")}>
                  <Text class={packClass("RpgQuestDetail", "section")} role="heading" level={3}>{t("rpg.quest.objectives")}</Text>
                  <View class={`flex-col gap-1.5 ${packClass("List", "cascade")}`} role="list">
                    <For each={props.objectives ?? []} key={(o) => o.id}>
                      {(o, i) => (
                        <View class={`group/obj flex-row items-center gap-3 px-3 py-2 data-step1:ms-8 ${packClass("RpgQuestDetail", "objective")} ${packClass("List", "item")}`} role="listitem" label={o().text} checked={o().done} data-step1={o().step === 1} data-current={i() === firstStage()} data-done={o().done}>
                          <View class={`@Layout.content size-icon-xl group-data-step1/obj:size-icon-lg flex-row items-center justify-center ${packClass("RpgQuestDetail", "check")}`} cue="stamp" cueKey={o().done ? 1 : 0}>
                            <Show when={o().done}>
                              <Icon class="size-icon-lg group-data-step1/obj:size-icon-sm" name="check" />
                            </Show>
                          </View>
                          <Text class={`@Layout.fill ${packClass("RpgQuestDetail", "objective-text")}`}>{o().text}</Text>
                          <Show when={o().optional}>
                            <Text class={`@Layout.content whitespace-nowrap ${packClass("RpgQuestDetail", "optional")}`}>{t("rpg.quest.optional")}</Text>
                          </Show>
                          <Show when={o().progress}>
                            <Text class={`@Layout.content whitespace-nowrap ${packClass("RpgQuestDetail", "progress")}`}>{o().progress}</Text>
                          </Show>
                        </View>
                      )}
                    </For>
                  </View>
                </View>
              </Show>
            </View>
          </Scroll>
        </View>
        <View class={`flex-col w-2/5 max-w-pane-sm @max-reflow/quest-detail-body:w-full @max-reflow/quest-detail-body:max-w-full @Layout.content gap-4 p-5 @max-reflow/quest-detail-body:p-4 ${packClass("RpgQuestDetail", "aside")}`}>
          <Show when={(props.rewards ?? []).length}>
            <View class="flex-col gap-2" role="group" label={t("rpg.quest.rewards")}>
              <Text class={packClass("RpgQuestDetail", "section")} role="heading" level={3}>{t("rpg.quest.rewards")}</Text>
              <View class={`flex-row flex-wrap gap-3 ${packClass("List", "cascade")}`} role="list">
                <For each={props.rewards ?? []} key={(r) => r.id}>
                  {(r) => (
                    <View class={`group/reward flex-col items-center gap-1 w-art ${packClass("List", "item")}`} role="listitem" label={r().amount ? `${r().amount} ${r().label}` : r().label}>
                      <View class={`relative size-art flex-row items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", r().rarity || "common")} ${packClass("RpgQuestDetail", "reward")}`} data-rarity={r().rarity}>
                        <Icon class={`size-icon-display ${packClass("RpgQuestDetail", "reward-icon")}`} name={r().icon} />
                        <Show when={r().amount}>
                          <Text class={`absolute bottom-xxs end-xs ${packClass("RpgQuestDetail", "reward-amount")}`}>{r().amount}</Text>
                        </Show>
                      </View>
                      <Text class={`max-w-full text-center line-clamp-2 ${packClass("RpgQuestDetail", "reward-name")}`}>{r().label}</Text>
                    </View>
                  )}
                </For>
              </View>
            </View>
          </Show>
          <View class="@Layout.fill" />
          <Show when={props.canTrack || props.canLocate}>
            <View class="flex-col gap-2 w-full @Layout.content">
              <Show when={props.canTrack}>
                <Button class="w-full min-h-control-lg flex-row items-center justify-center gap-2" variant={props.tracked && !props.offered ? "neutral" : "primary"} label={main()}
                  onPress={(e) => props.offered ? props.onAccept?.(e) : props.onTrack?.(e)}>
                  <Icon class="size-icon-lg" name={props.offered ? "check" : "flag"} />
                  <Text class={packClass("RpgQuestDetail", "action-label")}>{main()}</Text>
                </Button>
              </Show>
              <Show when={props.canLocate}>
                <Button class="w-full min-h-control flex-row items-center justify-center gap-2" variant="neutral" label={t("rpg.quest.locate")} onPress={(e) => props.onLocate?.(e)}>
                  <Icon class="size-icon-lg" name="map" />
                  <Text class={packClass("RpgQuestDetail", "action-label")}>{t("rpg.quest.locate")}</Text>
                </Button>
              </Show>
            </View>
          </Show>
        </View>
      </View>
    </View>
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

export const fixtures: Record<string, Partial<RpgQuestDetailProps>> = {
  default: { name: "The Hollow Crown", label: "Main quest", giver: "Abbot Hale · Caer Velin", summary: "The crown is said to lie within the ruins of Caer Velin, where the old kings were buried with their oaths. The abbot’s map marks a way in beneath the eastern tower.", objectives, rewards, scenery: 0, offered: false, tracked: false, canTrack: true, canLocate: true },
  tracked: { name: "The Hollow Crown of Caer Velin", label: "Main quest", giver: "Abbot Hale · Caer Velin", summary: "The gravekeeper warns that the oath-bound do not sleep, and that whoever wears the crown inherits every promise its kings broke.", objectives, rewards, scenery: 0, offered: false, tracked: true, canTrack: true, canLocate: true },
  offered: { name: "Wolves at the Mill", label: "Side quest", giver: "Miller Orla · Thornbrook", summary: "Something has been taking sheep from the mill pasture at night. Orla will pay for the pelts.", objectives: [{ id: "w", text: "Hunt the grey wolves", done: false, optional: false, step: 0, progress: "0 / 6" }, { id: "p", text: "Bring the pelts to Orla", done: false, optional: false, step: 0, progress: "" }], rewards: [{ id: "g", icon: "coin", label: "Gold", amount: "250", rarity: "common" }, { id: "b", icon: "bag", label: "Miller’s satchel", amount: "", rarity: "uncommon" }], scenery: 0, offered: true, tracked: false, canTrack: true, canLocate: false },
};
