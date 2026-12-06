import {Scroll, For, Icon, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { EmptyState } from "../base/empty-state";
import { Art } from "../../controls/art";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { ScreenStage } from "../../layout/screen-stage";
import "./flow-chapters.en.strings.ts";

export interface FlowChaptersPanelProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The chapters, in order (og.flow.load's chapters): keyed rows of { id, title, thumb (texture: the chapter's save's poster), locked (not reached yet: no save to play from) }. */
  chapters: ReadonlyArray<{ id: string; title: string; thumb: Texture | 0; locked: boolean }>;
  /** The `id` of the chapter selected now, marked on its card. */
  selected: string;
  /** Fires on the Back hint or the `back` action. */
  onBack?: (e: UiEvent) => void;
  /** Fires when an unlocked chapter's card is pressed, with its `id` as the key. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * Lets the player replay the story from a chapter they have reached: given
 * the chapters in order with their posters, which are locked, and the selection.
 * A chapter select: one window, the story's chapters in order as sockets with their thumbnails,
 * the selected one shown, and Back. It reports onSelect with the chapter's
 * key.
 *
 * Also known as: chapter select, scene select, level select, episode select, story chapters, replay chapter.
 */
export function FlowChaptersPanel(props: FlowChaptersPanelProps) {
  return (
    <ScreenStage stageClass="@container/flow-chapters-stage"
      screen="flow-chapters"
      measure="full"
      glass
      class={props.class}
      mainClass="@container/flow-chapters-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
    >
      <Panel
        class="@Layout.fill w-full min-h-0"
        title={t("screen.flow-chapters.title")}
        icon="book"
        footer={() => <HintBar class="ms-auto" hints={[{ action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) }]} />}
        bodyClass="p-0"
      >
      <Scroll class="@Layout.fill mask-scroll-y" contentClass="p-panel">
        <Show when={props.chapters.length} fallback={<EmptyState icon="map" title={t("screen.flow-chapters.title")} />}>
          <View class={`@Layout.grid grid-cols-3 @max-lg/flow-chapters-body:grid-cols-2 @max-md/flow-chapters-body:grid-cols-2 items-start gap-lg @max-md/flow-chapters-body:gap-md ${packClass("List", "cascade")}`} focusGroup="stop">
            <For each={props.chapters} key={(c) => c.id}>
              {(c, i) => (
              <Button variant="ghost" class={`group/card flex-col items-stretch text-start p-0 gap-0 overflow-hidden ${packClass("Flow", "card")} ${packClass("List", "item")}`} onPress={(e) => props.onSelect?.(e, c().id)} disabled={c().locked} data-selected={c().id === props.selected}>
                <View class={`relative w-full aspect-16/9 overflow-hidden ${packClass("Flow", "card-art")}`}>
                  <Show when={c().locked} fallback={
                      <Show when={c().thumb} fallback={
                        <FlowCardArt index={i()}>
                          <Text class={`text-display-md ${packClass("Flow", "card-mark")}`}>{i() + 1}</Text>
                        </FlowCardArt>
                      }>
                        <Art class="absolute object-cover inset-0 size-full" kind="saveThumb" src={c().thumb} />
                      </Show>
                  }>
                    <View class={`absolute items-center justify-center inset-0 size-full ${packClass("Flow", "card-lock")}`}>
                      <Icon class="size-icon-xxl" name="lock" />
                    </View>
                  </Show>
                  
                </View>
                <View class="flex-row items-center gap-x-sm px-md py-sm">
                  <Text class={`@Layout.fill truncate ${packClass("Flow", "card-title")}`} data-locked={c().locked}>
                    {c().locked ? t("screen.flow-chapters.locked") : c().title}
                  </Text>
                </View>
              </Button>
              )}
            </For>
          </View>
        </Show>
      </Scroll>
      </Panel>
    </ScreenStage>
  );
}

const SKIES = ["dawn", "dusk", "night", "ember"] as const;

/**
 * Stands in for a chapter or ending card's poster where the game has none:
 * given the card's place in the list (`index`, from 0) and its mark as children.
 * A chapter or ending card's stand-in picture where the game has no poster:
 * a painted sky in one of four tones by its place in the list, a low sun, a
 * horizon band and a gilt hex crest carrying the card's mark.
 *
 * Also known as: placeholder art, poster placeholder, card thumbnail, fallback thumbnail, missing poster.
 */
export function FlowCardArt(props: { index: number; children?: JSX.Element }) {
  return (
    <View class={`absolute inset-0 items-center justify-center overflow-hidden ${packClass("Flow", "card-sky", SKIES[props.index % SKIES.length])}`}>
      <View class={`absolute start-1/2 top-1/4 size-3xl -translate-x-1/2 pointer-events-none ${packClass("Flow", "card-sun")}`} />
      <View class={`absolute inset-x-0 bottom-0 h-2/5 pointer-events-none ${packClass("Flow", "card-horizon")}`} />
      <View class={`relative size-xxl clip-hex items-center justify-center ${packClass("Flow", "card-crest")}`}>{props.children}</View>
    </View>
  );
}

export const ground = "screen";

export const fixtures: Record<string, Partial<FlowChaptersPanelProps>> = {
  default: {"selected":"c2","chapters":[{"id":"c1","title":"1 · The kitchen","thumb":0,"locked":false},{"id":"c2","title":"2 · The hall","thumb":0,"locked":false},{"id":"c3","title":"3 · The stairs","thumb":0,"locked":false},{"id":"c4","title":"4 · The cellar","thumb":0,"locked":false},{"id":"c5","title":"5 · The lighthouse","thumb":0,"locked":true},{"id":"c6","title":"6 · Dawn","thumb":0,"locked":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"select":"Play the chapter","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-chapters","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
