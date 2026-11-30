import {Scroll, For, Icon, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { ScreenStage } from "../layout/screen-stage";
import "./flow-gallery.en.strings.ts";

export interface FlowGalleryScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The endings, in order (og.flow.load's endings): keyed rows of { id, title, thumb (texture: the ending segment's poster), locked (not reached in any playthrough: its title stays hidden) }. */
  endings: ReadonlyArray<{ id: string; title: string; thumb: Texture | 0; locked: boolean }>;
  /** The ending selected now (its key). */
  selected: string;
  /** The back event, with the row's key where it comes from a row. */
  onBack?: (e: UiEvent, key?: string) => void;
  /** The select event, with the row's key where it comes from a row. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * An endings gallery: the endings reached and locked, with their
 * thumbnails, the selected one shown, and Back. It reports onSelect with
 * the ending's key.
 */
export function FlowGalleryScreen(props: FlowGalleryScreenProps) {
  return (
    <ScreenStage stageClass="@container/flow-gallery-body"
      screen="flow-gallery"
      glass
      class={props.class}
      mainClass="@container/flow-gallery-body grow shrink basis-0 min-h-0"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <View class="flex-row items-baseline gap-x-4 p-0 @max-reflow/flow-gallery-body:flex-wrap @max-reflow/flow-gallery-body:gap-y-1">
          <Button class="@max-reflow/flow-gallery-body:-ml-2" onPress={(e) => props.onBack?.(e)}>
            <View class="flex-row items-center gap-x-1">
              <Icon class="size-4 rtl:-scale-x-100 rtl:scale-y-100 shrink" name="chevronLeft" />
              <Text class="shrink">{t("screen.common.back")}</Text>
            </View>
          </Button>
          <Text class={`grow shrink m-0 ${packClass("Screen", "heading")} @max-reflow/flow-gallery-body:text-3xl @max-reflow/flow-gallery-body:grow @max-reflow/flow-gallery-body:shrink-0 @max-reflow/flow-gallery-body:basis-full`}>
            {t("screen.flow-gallery.title")}
          </Text>
        </View>
      )}
    >
      <Scroll class="grow shrink basis-0 p-4 -m-4">
        <View class="grid grid-cols-fill-47.5 items-start gap-4 @max-reflow/flow-gallery-body:grid-cols-fill-37.5 @max-reflow/flow-gallery-body:gap-3" focusGroup="stop">
          <For each={props.endings} key={(c) => c.id}>
            {(c) => (
            <View class={`group/card transition duration-control gap-y-2 p-2 ${packClass("Plate", "frame")} data-selected:ring-regular data-selected:ring-accent data-down:opacity-dim`} onPress={(e) => props.onSelect?.(e, c().id)} disabled={c().locked} tabIndex={0} data-locked={c().locked} data-selected={c().id === props.selected}>
              <View class="aspect-16/9 rounded-card bg-layer-2 overflow-hidden">
                <Show when={c().locked} fallback={
                    <Art class="absolute object-cover inset-0 size-full" kind="keyArt" src={c().thumb} />
                }>
                  <View class="absolute items-center justify-center bg-shade-deep inset-0 size-full">
                    <Icon class="text-warn size-6 shrink" name="lock" />
                  </View>
                </Show>
                <View class="absolute inset-shadow-lit inset-ring-hairline inset-ring-border inset-0 group-data-locked/card:inset-ring-hairline group-data-locked/card:inset-ring-border group-data-selected/card:inset-shadow-lit group-data-selected/card:inset-ring-regular group-data-selected/card:inset-ring-hud-accent"/>
              </View>
              <View class="flex-row items-baseline gap-x-2 px-0.5">
                <Show when={!c().locked}>
                  <View class="self-center rotate-45 bg-gold shadow-glow-sm shadow-gold size-2 shrink-0" />
                </Show>
                <Text class="grow shrink basis-0 text-base leading-snug font-semibold m-0 group-data-locked/card:opacity-dim @max-reflow/flow-gallery-body:text-reading">
                  {c().locked ? t("screen.flow-gallery.locked") : c().title}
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

export const fixtures: Record<string, Partial<FlowGalleryScreenProps>> = {
  default: {"selected":"c2","endings":[{"id":"c1","title":"Dawn","thumb":0,"locked":false},{"id":"c2","title":"The cellar","thumb":0,"locked":false},{"id":"c3","title":"Alone","thumb":0,"locked":true},{"id":"c4","title":"The fire","thumb":0,"locked":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"select":"Watch the ending again","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-gallery","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
