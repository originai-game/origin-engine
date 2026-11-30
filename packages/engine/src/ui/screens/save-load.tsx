import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatDuration, t } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { AdaptiveSplit } from "../layout/adaptive-split";
import { ScreenStage } from "../layout/screen-stage";
import "./save-load.en.strings.ts";

export interface SaveLoadScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** save or load: the title and the main action. */
  mode: string;
  /** The saves: { title, place, played (seconds), date (text), auto (bool), empty (bool), thumb (texture) }. */
  slots: ReadonlyArray<{ auto: boolean; date: string; empty: boolean; id: string; place: string; played: number; thumb: Texture | 0; title: string }>;
  /** The stable collection key selected now. */
  selected: string;
  /** Content the caller supplies (was the preview snippet). */
  preview?: (() => JSX.Element) | undefined;
  /** The back event, with the row's key where it comes from a row. */
  onBack?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The delete event, with the row's key where it comes from a row. */
  onDelete?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The load event, with the row's key where it comes from a row. */
  onLoad?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The newSlot event, with the row's key where it comes from a row. */
  onNewSlot?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The save event, with the row's key where it comes from a row. */
  onSave?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The select event, with the row's key where it comes from a row. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * Saving or loading: the slots with their title, place, time played, date
 * and thumbnail (autosaves marked, empty slots offered for a new save), the
 * selected one's preview, and Save or Load and Delete. The game writes the
 * saves.
 */
export function SaveLoadScreen(props: SaveLoadScreenProps) {
  const selectedFull = () => props.slots.some((s) => s.id === props.selected && !s.empty);
  return (
    <ScreenStage stageClass="@container/save-load-body"
      screen="save-load"
      class={props.class}
      background={() => <View class="absolute bg-glass backdrop-blur-regular inset-0" />}
      mainClass="@container/save-load-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <View class="flex-row min-h-row items-center gap-x-4 py-1 px-4 @max-reflow/save-load-body:flex-wrap @max-reflow/save-load-body:gap-y-1">
          <Show when={props.onBack}>
            <Button class="@max-reflow/save-load-body:-ms-2" autofocus onPress={(e) => props.onBack?.(e)}>
              <View class="flex-row items-center gap-x-1">
                <Icon class="size-icon-sm rtl:-scale-x-100 rtl:scale-y-100 " name="chevronLeft" />
                <Text class="">{t("screen.common.back")}</Text>
              </View>
            </Button>
          </Show>
          <Show
            when={props.mode === "save"}
            fallback={
              <Text class="font-display text-display-lg font-bold leading-tight tracking-xs text-fg text-shadow-lift text-shadow-bg @max-reflow/save-load-body:text-3xl @max-reflow/save-load-body:@Layout.content @max-reflow/save-load-body:@Layout.break">
                {t("screen.save-load.loadTitle")}
              </Text>
            }
          >
            <Text class="font-display text-display-lg font-bold leading-tight tracking-xs text-fg text-shadow-lift text-shadow-bg @max-reflow/save-load-body:text-3xl @max-reflow/save-load-body:@Layout.content @max-reflow/save-load-body:@Layout.break">
              {t("screen.save-load.saveTitle")}
            </Text>
          </Show>
        </View>
      )}
    >
      <AdaptiveSplit
        at="md"
        proportion="wide-start"
        gridClass="gap-x-12 @max-md:gap-y-3"
        start={() => (
          <Scroll class="p-1 -m-1">
            <View class={`gap-y-2 ${packClass("List", "cascade")}`} focusGroup="stop">
              <For each={props.slots}>
                {(s) => (
                  <View
                    class={`flex-row group/slot text-fg transition duration-control items-center gap-x-4 p-2 hover:bg-surface-hover data-empty-slot:justify-center data-empty-slot:min-h-xxl data-selected:text-fg disabled:text-fg-subtle data-done:text-fg-subtle data-down:opacity-dim ${s().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")}`}
                    onPress={(e) => props.onSelect?.(e, s().id)}
                    tabIndex={0}
                    data-selection-off={s().id !== props.selected}
                    data-selection-on={s().id === props.selected}
                    data-empty-slot={s().empty}
                  >
                    <Art class="w-3xl aspect-89/50 h-auto object-cover @max-reflow/save-load-body:w-xxl group-data-empty-slot/slot:hidden" kind="saveThumb" src={s().thumb} />
                    <View class="@Layout.fill gap-y-0.5 pe-12 group-data-empty-slot/slot:pe-0 @max-reflow/save-load-body:pe-0">
                      <Show
                        when={s().empty}
                        fallback={
                          <>
                            <Text class="text-xl leading-tight font-bold line-clamp-1 text-ellipsis @max-reflow/save-load-body:text-base">{s().title}</Text>
                            <Text class="line-clamp-1 text-ellipsis text-base text-fg-muted">{s().place}</Text>
                            <View class="flex-row flex-wrap gap-x-3">
                              <Text class="text-caption tabular-nums text-fg-muted @max-reflow/save-load-body:whitespace-nowrap">
                                {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                              </Text>
                              <Text class="text-caption tabular-nums text-fg-muted @max-reflow/save-load-body:whitespace-nowrap">{s().date}</Text>
                            </View>
                          </>
                        }
                      >
                        <Text class="text-base text-fg-muted text-center">{t("screen.save-load.empty")}</Text>
                      </Show>
                    </View>
                    <Show when={s().auto}>
                      <Text class="text-shadow-tag bg-tile absolute top-sm end-md text-xs font-bold tracking-label uppercase inset-shadow-lit py-0.5 px-2 rounded-control @max-reflow/save-load-body:end-auto @max-reflow/save-load-body:start-sm">
                        {t("screen.save-load.auto")}
                      </Text>
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </Scroll>
        )}
        end={() => (
          <Scroll
            class={`${packClass("Panel", "frame", "preview")}`} contentClass="gap-sm"
            data-blank={props.selected === ""}
          >
            <For each={props.slots}>
              {(s) => (
                <Show when={s().id === props.selected}>
                  <Art class="w-full aspect-89/50 h-auto object-cover mb-1 rounded-card inset-ring-hairline inset-ring-border @max-md:hidden" kind="saveThumb" src={s().thumb} />
                  <Show
                    when={s().empty}
                    fallback={
                      <>
                        <Text class="text-title leading-tight font-bold line-clamp-2 @max-md:hidden">{s().title}</Text>
                        <View class="flex-row flex-wrap gap-x-3 gap-y-0.5 @max-md:hidden">
                          <Text class="text-base tabular-nums text-fg-muted @Layout.viewport @Layout.break line-clamp-2">{s().place}</Text>
                          <Text class="text-base tabular-nums text-fg-muted">
                            {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                          </Text>
                          <Text class="text-base tabular-nums text-fg-muted">{s().date}</Text>
                        </View>
                      </>
                    }
                  >
                    <Text class="text-lg text-fg-muted @max-md:hidden">{t("screen.save-load.empty")}</Text>
                  </Show>
                </Show>
              )}
            </For>
            <View class=" @max-md:hidden">{props.preview?.()}</View>
            <View class="flex-row flex-wrap justify-end mt-auto pt-3 gap-2 @max-md:pt-0">
              <Show when={props.onDelete}>
                <Button variant="danger" class="@Layout.action.intrinsic w-action" disabled={!selectedFull()} onPress={(e) => { if (selectedFull()) props.onDelete?.(e); }} onAction={{ details: (e) => { if (selectedFull()) props.onDelete?.(e); } }}>
                  <Text>{t("screen.save-load.delete")}</Text>
                </Button>
              </Show>
              <Show
                when={props.mode === "save"}
                fallback={
                  <Show when={props.slots.length > 0}>
                    <Show when={props.onLoad}>
                      <Button variant="primary" class="@Layout.action.intrinsic w-action" disabled={!selectedFull()} onPress={(e) => { if (selectedFull()) props.onLoad?.(e); }}>
                        <Text>{t("screen.save-load.load")}</Text>
                      </Button>
                    </Show>
                  </Show>
                }
              >
                <Show when={props.onNewSlot}>
                  <Button class="@Layout.action.intrinsic w-action" onPress={(e) => props.onNewSlot?.(e)}>
                    <Text>{t("screen.save-load.new")}</Text>
                  </Button>
                </Show>
                <Show when={props.onSave}>
                  <Button variant="primary" class="@Layout.action.intrinsic w-action" onPress={(e) => props.onSave?.(e)}>
                    <Text>{t("screen.save-load.save")}</Text>
                  </Button>
                </Show>
              </Show>
            </View>
          </Scroll>
        )}
      />
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<SaveLoadScreenProps>> = {
  default: {"mode":"load","selected":"item-0","slots":[{"auto":true,"date":"Today 18:42","empty":false,"id":"item-0","place":"Old mill","played":15120,"thumb":0,"title":"Chapter 3"},{"auto":false,"date":"Yesterday","empty":false,"id":"item-1","place":"Harbour","played":9800,"thumb":0,"title":"Chapter 2"},{"auto":false,"date":"","empty":true,"id":"item-2","place":"","played":0,"thumb":0,"title":""}],"onBack":press,"onDelete":press,"onLoad":press,"onNewSlot":press,"onSave":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Select","back":"Back","details":"Delete"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"save-load","layer":"menu","focus":"Body/Slots/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
