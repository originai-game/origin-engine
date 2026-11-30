import { Button } from "../../controls/button";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgQuestDetailProps {
  class?: string;
  /** The quest's name, in the heading band. */
  name: string;
  /** Its story so far, as the game writes it. */
  summary: string;
  /** Keyed rows of { id, text, done, optional, step }: step 0 is a stage, 1 a task under it; done ticks it, optional marks it so. */
  objectives?: ReadonlyArray<{ id: string; text: string; done: boolean; optional: boolean; step: number }>;
  /** Keyed rows of { id, icon, label, detail }: detail a second, quieter line (Unique relic); empty hides it. */
  rewards?: ReadonlyArray<{ id: string; icon: string; label: string; detail: string }>;
  /** What kind of quest it is, as the game words it (Main quest), over the name; empty hides it. */
  label: string;
  /** The HUD follows this quest: its action reads Stop tracking. */
  tracked: boolean;
  /** Show the Track (or Stop tracking) action, which reports track. */
  canTrack: boolean;
  /** Show the Show on map action, which reports locate. */
  canLocate: boolean;
  /** A texture beside the rewards (og.load.texture), with its own space; 0 is none. */
  scenery: Texture | 0;
  /** Track or Stop tracking. */
  onTrack?: (e: UiEvent) => void;
  /** Show on map. */
  onLocate?: (e: UiEvent) => void;
}

/**
 * One quest: its kind in gold small capitals over its name on the heading
 * band (over the scenery, shaded into the glass, when the game gives one),
 * the story so far, its objectives as stages with their tasks on a rail
 * under them, and its rewards as cut chips, each with its icon in an
 * octagon socket (one with a detail, a unique reward, lit gold). A done
 * objective is struck with its diamond filled in the success colour; the
 * first stage not done is lit gold. The body scrolls inside the frame's
 * height, fading out above the actions (Show on map, Track or Stop
 * tracking), which stay at its foot; they report locate and track. Track
 * is the primary action; once the quest is tracked it reads Stop tracking
 * on a quiet secondary button. With neither action it is read only.
 */
export function RpgQuestDetail(props: RpgQuestDetailProps) {
  const firstStage = () => (props.objectives ?? []).findIndex((o) => o.step === 0 && !o.done);
  return (
    <View class={`@container/quest-detail-body group/frame flex-col size-full @Layout.pane overflow-hidden ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.name} data-with-scenery={props.scenery !== 0}>
      {/* Band */}
      <View class={`relative @Layout.content w-full min-h-art group-data-with-scenery/frame:min-h-4xl`}>
        <Show when={props.scenery !== 0}>
          <Image class={`absolute inset-0 size-full`} src={props.scenery} />
          <View class="absolute inset-0 bg-linear-to-b from-transparent via-glass-lo via-55% to-glass-lo" />
        </Show>
        <View class="absolute bottom-0 start-0 flex-col gap-0.5 @Layout.text pt-3 pb-2 px-4 @max-reflow/quest-detail-body:px-3">
          <Show when={props.label}>
            <Text class={`text-caption font-semibold tracking-label uppercase whitespace-nowrap text-gold`}>{props.label}</Text>
          </Show>
          <Text class={`@Layout.text text-display-md leading-tight text-fg text-stroke-3 text-stroke-bg @max-reflow/quest-detail-body:text-title`} role="heading" level={2}>
            {props.name}
          </Text>
        </View>
      </View>
      {/* Body */}
      <View class="relative @Layout.viewport w-full">
        <Scroll class="absolute inset-0 @Layout.pane" contentClass="@Layout.content w-full">
          <View class={`flex-col gap-3 pt-1 px-4 pb-4 @max-reflow/quest-detail-body:px-3`}>
            <Show when={props.summary}>
              <Text class={`max-w-lg text-fg-muted`}>{props.summary}</Text>
            </Show>
            <Show when={(props.objectives ?? []).length}>
              <View class={`flex-col gap-1`} role="group" label={t("rpg.quest.objectives")}>
                <View class="flex-row items-center gap-1" role="heading">
                  <Text class={`text-caption font-semibold tracking-label uppercase text-fg-muted`}>{t("rpg.quest.objectives")}</Text>
                  <View class="@Layout.viewport h-line bg-rim" />
                </View>
                <View class={`flex-col`} role="list">
                  <For each={props.objectives ?? []} key={(o) => o.id}>
                    {(o, i) => (
                      <View class={`group/obj flex-row items-start gap-3 py-0.5 @Layout.text data-step1:ms-1 data-step1:ps-4 data-step1:border-l data-step1:border-border`} role="listitem" data-optional={o().optional} data-step1={o().step === 1} data-current={i() === firstStage()} data-done={o().done}>
                        <View class={`@Layout.content rotate-45 size-objective-marker mx-0.5 mt-1 group-data-step1/obj:size-dot-xs inset-ring-regular inset-ring-gold group-data-current/obj:bg-gold group-data-current/obj:shadow-glow group-data-current/obj:inset-ring-regular group-data-current/obj:inset-ring-gold group-data-done/obj:bg-success group-data-done/obj:shadow-glow-sm group-data-done/obj:shadow-health group-data-done/obj:inset-ring-regular group-data-done/obj:inset-ring-health`} />
                        <Text class={`@Layout.viewport group-data-step1/obj:text-fg-muted group-data-step1/obj:font-semibold group-data-done/obj:text-fg-subtle group-data-done/obj:line-through`}>
                          {o().text}
                        </Text>
                        <Show when={o().optional}>
                          <Text class={` whitespace-nowrap text-caption tracking-label uppercase ${packClass("Chip", "frame")} rounded-capsule`}>
                            {t("rpg.quest.optional")}
                          </Text>
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </View>
            </Show>
            <Show when={(props.rewards ?? []).length}>
              <View class={`flex-col gap-1 p-2 rounded-panel bg-tile`} role="group" label={t("rpg.quest.rewards")}>
                <View class="flex-row items-center gap-1" role="heading">
                  <Text class={`text-caption font-semibold tracking-label uppercase text-fg-muted`}>{t("rpg.quest.rewards")}</Text>
                  <View class="@Layout.viewport h-line bg-rim" />
                </View>
                <View class={`flex-row flex-wrap items-stretch gap-2`} role="list">
                  <For each={props.rewards ?? []} key={(r) => r.id}>
                    {(r) => (
                      <View class={`group/reward flex-row items-center gap-3 @Layout.viewport min-w-5xl @max-reflow/quest-detail-body:@Layout.text @max-reflow/quest-detail-body:w-full ${packClass("Chip", "frame")}`} role="listitem" data-unique={r().detail !== ""}>
                        <View class={`relative @Layout.content size-icon-xxl rounded-card overflow-hidden bg-tile`}>
                          <View class={`absolute inset-0 rounded-card bg-transparent inset-ring-regular inset-ring-rim group-data-unique/reward:inset-ring-gold`} />
                          <View class={`size-full flex-row items-center justify-center`}>
                            <Icon class={`size-icon-lg group-data-unique/reward:text-gold`} name={r().icon} />
                          </View>
                        </View>
                        <View class={`flex-col @Layout.text`}>
                          <Text class={`font-bold`}>{r().label}</Text>
                          <Show when={r().detail}>
                            <Text class={`text-caption opacity-quiet group-data-unique/reward:text-gold`}>{r().detail}</Text>
                          </Show>
                        </View>
                      </View>
                    )}
                  </For>
                </View>
              </View>
            </Show>
          </View>
        </Scroll>
        <Show when={props.canTrack || props.canLocate}>
          <View class="absolute bottom-0 inset-x-0 h-sm bg-linear-to-b from-transparent to-glass" />
        </Show>
      </View>
      <Show when={props.canTrack || props.canLocate}>
        <View class={` flex-row flex-wrap justify-end gap-2 pt-2 px-4 pb-3 @max-reflow/quest-detail-body:px-3`}>
          <Show when={props.canLocate}>
            <Button class={`min-h-control flex-row items-center justify-center gap-1 px-3 disabled:opacity-dim `} variant="neutral" label={t("rpg.quest.locate")} onPress={(e) => props.onLocate?.(e)}>
              <Icon class=" size-icon-sm" name="map" />
              <Text class={`text-caption font-bold tracking-label uppercase`}>{t("rpg.quest.locate")}</Text>
            </Button>
          </Show>
          <Show when={props.canTrack && props.tracked} fallback={
            <Show when={props.canTrack}>
              <Button class={`min-h-control flex-row items-center justify-center gap-1 px-3 `} variant={"primary"} label={t("rpg.quest.track")} onPress={(e) => props.onTrack?.(e)}>
                <Text class={`text-caption font-bold tracking-label uppercase`}>{t("rpg.quest.track")}</Text>
              </Button>
            </Show>
          }>
            <Button class={`min-h-control flex-row items-center justify-center gap-1 px-3 disabled:opacity-dim `} variant="neutral" label={t("rpg.quest.untrack")} onPress={(e) => props.onTrack?.(e)}>
              <Text class={`text-caption font-bold tracking-label uppercase`}>{t("rpg.quest.untrack")}</Text>
            </Button>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgQuestDetailProps>> = {
  default: {"name":"The Hollow Crown","summary":"The crown is said to lie within the ruins.","objectives":[{"id":"o1","text":"Enter the ruins","done":false,"optional":false,"step":0},{"id":"o2","text":"Find the crown","done":true,"optional":false,"step":1}],"rewards":[{"id":"g","icon":"coin","label":"1,200 Gold","detail":""}],"scenery":0,"label":"Main quest","tracked":false,"canTrack":true,"canLocate":true},
  long: {"name":"The Hollow Crown of Caer Velin","label":"Main quest","summary":"The crown is said to lie within the ruins of Caer Velin, where the old kings were buried with their oaths. The abbot’s map marks a way in beneath the eastern tower, but the gravekeeper warns that the oath-bound do not sleep, and that whoever wears the crown inherits every promise its kings broke.","objectives":[{"id":"o1","text":"Reach the highland ruins","done":true,"optional":false,"step":0},{"id":"o2","text":"Enter the ruins of Caer Velin","done":false,"optional":false,"step":0},{"id":"o3","text":"Find the abbot’s map","done":true,"optional":false,"step":1},{"id":"o4","text":"Light the three rune pillars (1 / 3)","done":false,"optional":false,"step":1},{"id":"o5","text":"Speak with the gravekeeper before nightfall at the chapel gate","done":false,"optional":true,"step":1},{"id":"o6","text":"Descend into the oath-crypt","done":false,"optional":false,"step":0},{"id":"o7","text":"Find the crown","done":false,"optional":false,"step":0}],"rewards":[{"id":"g","icon":"coin","label":"1,200 Gold","detail":""},{"id":"x","icon":"star","label":"3,400 Experience","detail":""},{"id":"c","icon":"crown","label":"Crown of Caer Velin","detail":"Unique relic"}],"scenery":0,"tracked":true,"canTrack":true,"canLocate":true},
};
