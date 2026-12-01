import {Scroll, For, Icon, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { EmptyState } from "../components/base/empty-state";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { ScreenHeader } from "../layout/screen-chrome";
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
    <ScreenStage stageClass="@container/flow-chapters-stage"
      screen="flow-chapters"
      glass
      class={props.class}
      mainClass="@container/flow-chapters-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <ScreenHeader
          title={t("screen.flow-chapters.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
        />
      )}
    >
      <Scroll class="p-4 -m-4 mask-scroll-y">
        <Show when={props.chapters.length} fallback={<EmptyState icon="map" title={t("screen.flow-chapters.title")} />}>
          <View class={`@Layout.grid grid-cols-fill-tile items-start gap-4 @max-reflow/flow-chapters-body:grid-cols-fill-tile @max-reflow/flow-chapters-body:gap-3 ${packClass("List", "cascade")}`} focusGroup="stop">
            <For each={props.chapters} key={(c) => c.id}>
              {(c) => (
              <Button variant="ghost" class={`group/card flex-col items-stretch text-start transition duration-control gap-sm hover:-translate-y-xxs ${packClass("Plate", "frame", "tight")} ${packClass("List", "item")} data-selected:ring-regular data-selected:ring-accent`} onPress={(e) => props.onSelect?.(e, c().id)} disabled={c().locked} data-selected={c().id === props.selected}>
                <View class={`relative w-full aspect-16/9 overflow-hidden ${packClass("Well", "frame")}`}>
                  <Show when={c().locked} fallback={
                      <Show when={c().thumb} fallback={
                        <View class="absolute inset-0 items-center justify-center">
                          <View class="absolute inset-0 bg-radial from-accent/20 to-transparent to-75% pointer-events-none" />
                          <Icon class="relative size-icon-art text-fg-subtle opacity-dim" name="map" />
                        </View>
                      }>
                        <Art class="absolute object-cover inset-0 size-full" kind="saveThumb" src={c().thumb} />
                      </Show>
                  }>
                    <View class="absolute items-center justify-center bg-shade-deep inset-0 size-full">
                      <Icon class="text-warn size-icon-lg" name="lock" />
                    </View>
                  </Show>
                  <View class="absolute inset-shadow-lit inset-ring-hairline inset-ring-border inset-0 group-data-selected/card:inset-ring-regular group-data-selected/card:inset-ring-accent"/>
                </View>
                <View class="flex-row items-center gap-x-2 px-0.5">
                  <Text class={`@Layout.fill text-base leading-snug font-semibold truncate @max-reflow/flow-chapters-body:text-reading ${c().locked ? "text-fg-muted" : "text-fg"}`}>
                    {c().locked ? t("screen.flow-chapters.locked") : c().title}
                  </Text>
                </View>
              </Button>
              )}
            </For>
          </View>
        </Show>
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
