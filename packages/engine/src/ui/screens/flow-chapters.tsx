import {Scroll, For, Icon, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { ScreenStage } from "../layout/screen-stage";
import "./flow-chapters.en.strings.ts";

export interface FlowChaptersScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The chapters, in order (og.flow.load's chapters): keyed rows of { id, title, thumb (texture: the chapter's save's poster), locked (not reached yet: no save to play from) }. */
  chapters: ReadonlyArray<{ id: string; title: string; thumb: Texture | 0; locked: boolean }>;
  /** The chapter selected now (its key). */
  selected: string;
  /** The back event, with the row's key where it comes from a row. */
  onBack?: (e: UiEvent, key?: string) => void;
  /** The select event, with the row's key where it comes from a row. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * A chapter select: the story's chapters in order with their thumbnails,
 * the selected one shown, and Back. It reports onSelect with the chapter's
 * key.
 */
export function FlowChaptersScreen(props: FlowChaptersScreenProps) {
  return (
    <ScreenStage stageClass="@container/flow-chapters-body"
      screen="flow-chapters"
      glass
      class={props.class}
      mainClass="@container/flow-chapters-body grow shrink basis-0 min-h-0"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <View class="flex-row items-baseline gap-x-4 p-0 @max-reflow/flow-chapters-body:flex-wrap @max-reflow/flow-chapters-body:gap-y-1">
          <Button class="@max-reflow/flow-chapters-body:-ml-2" onPress={(e) => props.onBack?.(e)}>
            <View class="flex-row items-center gap-x-1">
              <Icon class="size-4 rtl:-scale-x-100 rtl:scale-y-100 shrink" name="chevronLeft" />
              <Text class="shrink">{t("screen.common.back")}</Text>
            </View>
          </Button>
          <Text class={`grow shrink m-0 ${packClass("Screen", "heading")} @max-reflow/flow-chapters-body:text-3xl @max-reflow/flow-chapters-body:grow @max-reflow/flow-chapters-body:shrink-0 @max-reflow/flow-chapters-body:basis-full`}>
            {t("screen.flow-chapters.title")}
          </Text>
        </View>
      )}
    >
      <Scroll class="grow shrink basis-0 p-4 -m-4">
        <View class="grid grid-cols-fill-47.5 items-start gap-4 @max-reflow/flow-chapters-body:grid-cols-fill-37.5 @max-reflow/flow-chapters-body:gap-3" focusGroup="stop">
          <For each={props.chapters} key={(c) => c.id}>
            {(c) => (
            <View class={`group/card transition duration-control gap-y-2 p-2 ${packClass("Plate", "frame")} data-selected:ring-regular data-selected:ring-accent data-down:opacity-dim`} onPress={(e) => props.onSelect?.(e, c().id)} disabled={c().locked} tabIndex={0} data-locked={c().locked} data-selected={c().id === props.selected}>
              <View class="aspect-16/9 rounded-card bg-layer-2 overflow-hidden">
                <Show when={c().locked} fallback={
                    <Art class="absolute object-cover inset-0 size-full" kind="saveThumb" src={c().thumb} />
                }>
                  <View class="absolute items-center justify-center bg-shade-deep inset-0 size-full">
                    <Icon class="text-warn size-6 shrink" name="lock" />
                  </View>
                </Show>
                <View class="absolute inset-shadow-lit inset-ring-hairline inset-ring-border inset-0 group-data-locked/card:inset-ring-hairline group-data-locked/card:inset-ring-border group-data-selected/card:inset-shadow-lit group-data-selected/card:inset-ring-regular group-data-selected/card:inset-ring-hud-accent"/>
              </View>
              <View class="flex-row items-baseline gap-x-2 px-0.5">
                <Text class="grow shrink basis-0 text-base leading-snug font-semibold m-0 group-data-locked/card:opacity-dim @max-reflow/flow-chapters-body:text-reading">
                  {c().locked ? t("screen.flow-chapters.locked") : c().title}
                </Text>
              </View>
            </View>
            )}
          </For>
        </View>
      </Scroll>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<FlowChaptersScreenProps>> = {
  default: {"selected":"c2","chapters":[{"id":"c1","title":"1 · The kitchen","thumb":0,"locked":false},{"id":"c2","title":"2 · The hall","thumb":0,"locked":false},{"id":"c3","title":"3 · The stairs","thumb":0,"locked":true},{"id":"c4","title":"4 · Dawn","thumb":0,"locked":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"select":"Play the chapter","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-chapters","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
