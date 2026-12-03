import {Scroll, For, Icon, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { EmptyState } from "../components/base/empty-state";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { ScreenHeader } from "../layout/screen-chrome";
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
    <ScreenStage stageClass="@container/flow-gallery-stage"
      screen="flow-gallery"
      measure="full"
      glass
      class={props.class}
      mainClass="@container/flow-gallery-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <ScreenHeader
          title={t("screen.flow-gallery.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
        />
      )}
    >
      <Scroll class="@Layout.fill p-md -m-md mask-scroll-y">
        <Show when={props.endings.length} fallback={<EmptyState icon="crown" title={t("screen.flow-gallery.title")} />}>
          <View class={`@Layout.grid grid-cols-3 @max-lg/flow-gallery-body:grid-cols-2 @max-md/flow-gallery-body:grid-cols-2 items-start gap-lg @max-md/flow-gallery-body:gap-md ${packClass("List", "cascade")}`} focusGroup="stop">
            <For each={props.endings} key={(c) => c.id}>
              {(c) => (
              <Button variant="ghost" class={`group/card flex-col items-stretch text-start p-0 gap-0 overflow-hidden corner-cut ${packClass("Flow", "card")} ${packClass("List", "item")}`} onPress={(e) => props.onSelect?.(e, c().id)} disabled={c().locked} data-selected={c().id === props.selected}>
                <View class={`relative w-full aspect-16/9 overflow-hidden ${packClass("Flow", "card-art")}`}>
                  <Show when={c().locked} fallback={
                      <Show when={c().thumb} fallback={
                        <View class="absolute inset-0 items-center justify-center">
                          <View class="absolute inset-0 bg-radial from-gold/20 to-transparent to-75% pointer-events-none" />
                          <Icon class="relative size-icon-display text-gold" name="crown" />
                        </View>
                      }>
                        <Art class="absolute object-cover inset-0 size-full" kind="keyArt" src={c().thumb} />
                      </Show>
                  }>
                    <View class="absolute items-center justify-center bg-shade-deep inset-0 size-full">
                      <Icon class="text-fg-muted size-icon-xxl" name="lock" />
                    </View>
                  </Show>
                  
                </View>
                <View class="flex-row items-center gap-x-sm px-md py-sm">
                  <Show when={!c().locked}>
                    <View class="self-center rotate-45 bg-gold shadow-glow-sm shadow-gold size-dot-lg @Layout.content" />
                  </Show>
                  <Text class={`@Layout.fill truncate ${packClass("Flow", "card-title")}`} data-locked={c().locked}>
                    {c().locked ? t("screen.flow-gallery.locked") : c().title}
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

export const fixtures: Record<string, Partial<FlowGalleryScreenProps>> = {
  default: {"selected":"c2","endings":[{"id":"c1","title":"Dawn","thumb":0,"locked":false},{"id":"c2","title":"The cellar","thumb":0,"locked":false},{"id":"c3","title":"Alone","thumb":0,"locked":true},{"id":"c4","title":"The fire","thumb":0,"locked":true},{"id":"c5","title":"The keeper's return","thumb":0,"locked":false},{"id":"c6","title":"Drowned","thumb":0,"locked":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"select":"Watch the ending again","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-gallery","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
