import {Scroll, For, Icon, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { EmptyState } from "../base/empty-state";
import { Art } from "../../controls/art";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { ScreenStage } from "../../layout/screen-stage";
import { FlowCardArt } from "./flow-chapters";
import "./flow-gallery.en.strings.ts";

export interface FlowGalleryPanelProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The endings, in order (og.flow.load's endings): keyed rows of { id, title, thumb (texture: the ending segment's poster), locked (not reached in any playthrough: its title stays hidden) }. */
  endings: ReadonlyArray<{ id: string; title: string; thumb: Texture | 0; locked: boolean }>;
  /** The `id` of the ending selected now, marked on its card. */
  selected: string;
  /** Fires on the Back hint or the `back` action. */
  onBack?: (e: UiEvent) => void;
  /** Fires when an unlocked ending's card is pressed, with its `id` as the key. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * Lets the player rewatch the endings they have reached: given the endings in
 * order with their posters, which are still locked, and the selection.
 * An endings gallery: one window, the endings reached and locked as sockets with their
 * thumbnails, the selected one shown, and Back. It reports onSelect with
 * the ending's key.
 *
 * Also known as: endings, ending list, unlocked endings, extras gallery, cinematic gallery, replay ending.
 */
export function FlowGalleryPanel(props: FlowGalleryPanelProps) {
  return (
    <ScreenStage stageClass="@container/flow-gallery-stage"
      screen="flow-gallery"
      measure="full"
      glass
      class={props.class}
      mainClass="@container/flow-gallery-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
    >
      <Panel
        class="@Layout.fill w-full min-h-0"
        title={t("screen.flow-gallery.title")}
        icon="crown"
        footer={() => <HintBar class="ms-auto" hints={[{ action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) }]} />}
        bodyClass="p-0"
      >
      <Scroll class="@Layout.fill mask-scroll-y" contentClass="p-panel">
        <Show when={props.endings.length} fallback={<EmptyState icon="crown" title={t("screen.flow-gallery.title")} />}>
          <View class={`@Layout.grid grid-cols-3 @max-lg/flow-gallery-body:grid-cols-2 @max-md/flow-gallery-body:grid-cols-2 items-start gap-lg @max-md/flow-gallery-body:gap-md ${packClass("List", "cascade")}`} focusGroup="stop">
            <For each={props.endings} key={(c) => c.id}>
              {(c, i) => (
              <Button variant="ghost" class={`group/card flex-col items-stretch text-start p-0 gap-0 overflow-hidden ${packClass("Flow", "card")} ${packClass("List", "item")}`} onPress={(e) => props.onSelect?.(e, c().id)} disabled={c().locked} data-selected={c().id === props.selected}>
                <View class={`relative w-full aspect-16/9 overflow-hidden ${packClass("Flow", "card-art")}`}>
                  <Show when={c().locked} fallback={
                      <Show when={c().thumb} fallback={
                        <FlowCardArt index={i()}>
                          <Icon class="size-icon-art" name="crown" />
                        </FlowCardArt>
                      }>
                        <Art class="absolute object-cover inset-0 size-full" kind="keyArt" src={c().thumb} />
                      </Show>
                  }>
                    <View class={`absolute items-center justify-center inset-0 size-full ${packClass("Flow", "card-lock")}`}>
                      <Icon class="size-icon-xxl" name="lock" />
                    </View>
                  </Show>
                  
                </View>
                <View class="flex-row items-center gap-x-sm px-md py-sm">
                  <Show when={!c().locked}>
                    <View class={`self-center @Layout.content ${packClass("Screen", "mark")}`} />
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
      </Panel>
    </ScreenStage>
  );
}

export const ground = "screen";

export const fixtures: Record<string, Partial<FlowGalleryPanelProps>> = {
  default: {"selected":"c2","endings":[{"id":"c1","title":"Dawn","thumb":0,"locked":false},{"id":"c2","title":"The cellar","thumb":0,"locked":false},{"id":"c3","title":"Alone","thumb":0,"locked":true},{"id":"c4","title":"The fire","thumb":0,"locked":true},{"id":"c5","title":"The keeper's return","thumb":0,"locked":false},{"id":"c6","title":"Drowned","thumb":0,"locked":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"select":"Watch the ending again","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-gallery","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
