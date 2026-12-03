import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatDuration, t } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Badge } from "../controls/badge";
import { Button } from "../controls/button";
import { AdaptiveSplit } from "../layout/adaptive-split";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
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
 * selected one's preview, and Save; confirm on the selected filled slot
 * loads it, and Delete is the footer's hint on `details` while a filled
 * slot is selected. The game writes the saves.
 */
export function SaveLoadScreen(props: SaveLoadScreenProps) {
  const selectedFull = () => props.slots.some((s) => s.id === props.selected && !s.empty);
  const loading = () => props.mode !== "save" && props.onLoad !== undefined;
  const remove = (e: UiEvent) => {
    if (selectedFull()) props.onDelete?.(e);
  };
  // Confirm on the selected filled slot loads it; on any other slot it selects that one.
  const press = (e: UiEvent, id: string) => {
    if (loading() && id === props.selected && selectedFull()) props.onLoad?.(e, id);
    else props.onSelect?.(e, id);
  };
  return (
    <ScreenStage
      stageClass="@container/save-load-stage"
      screen="save-load"
      measure="xl"
      glass
      class={props.class}
      mainClass="@container/save-load-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e), details: remove }}
      header={() => (
        <ScreenHeader
          title={props.mode === "save" ? t("screen.save-load.saveTitle") : t("screen.save-load.loadTitle")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
          divider
        />
      )}
      footer={() => (
        <ScreenFooter
          hints={[
            { action: "confirm", label: loading() && selectedFull() ? t("screen.save-load.load") : t("screen.common.select") },
            { action: "back", label: t("screen.common.back") },
            ...(props.onDelete && selectedFull() ? [{ action: "details", label: t("screen.save-load.delete"), onPress: remove }] : []),
          ]}
        />
      )}
    >
      <AdaptiveSplit
        at="md"
        proportion="wide-start"
        stackedRows="start-fill"
        gridClass="gap-x-8 @max-md:gap-y-3"
        start={() => (
          <Scroll class="p-1 -m-1 mask-scroll-y">
            <View class={`gap-y-2 ${packClass("List", "cascade")}`} focusGroup="stop" role="listbox">
              <For each={props.slots}>
                {(s) => (
                  <View
                    role="option"
                    selected={s().id === props.selected}
                    class={`relative flex-row group/slot items-center gap-x-lg p-sm corner-cut focus-visible:@Focus.ring data-empty-slot:justify-center data-empty-slot:min-h-4xl ${packClass("SaveLoad", "slot")} ${packClass("List", "item")}`}
                    onPress={(e) => press(e, s().id)}
                    tabIndex={0}
                    data-selected={s().id === props.selected}
                    data-empty-slot={s().empty}
                  >
                    <Show when={!s().empty}>
                      <Show
                        when={s().thumb !== 0}
                        fallback={
                          <View class={`@Layout.content w-4xl aspect-89/50 @max-reflow/save-load-body:w-xxl rounded-control overflow-hidden items-center justify-center relative ${packClass("Well", "frame")}`}>
                            <View class="absolute inset-0 bg-radial from-accent-surface via-transparent to-transparent" />
                            <Icon class="relative size-icon-xl text-accent" name={s().auto ? "clock" : "map"} />
                          </View>
                        }
                      >
                        <Art class="w-4xl aspect-89/50 h-auto object-cover rounded-control @max-reflow/save-load-body:w-xxl" kind="saveThumb" src={s().thumb} />
                      </Show>
                    </Show>
                    <View class="@Layout.fill gap-y-0.5 pe-12 group-data-empty-slot/slot:pe-0 @max-reflow/save-load-body:pe-0">
                      <Show
                        when={s().empty}
                        fallback={
                          <>
                            <Text class="font-display text-2xl leading-tight font-bold line-clamp-1 text-ellipsis @max-reflow/save-load-body:text-lg">{s().title}</Text>
                            <Text class="line-clamp-1 text-ellipsis text-base text-fg-muted">{s().place}</Text>
                            <View class="flex-row flex-wrap gap-x-3">
                              <Text class="text-sm font-semibold tabular-nums text-fg-muted @max-reflow/save-load-body:whitespace-nowrap">
                                {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                              </Text>
                              <Text class="text-sm font-semibold tabular-nums text-fg-muted @max-reflow/save-load-body:whitespace-nowrap">{s().date}</Text>
                            </View>
                          </>
                        }
                      >
                        <View class="flex-row items-center gap-sm"><Icon class="size-icon-lg text-fg-muted" name="plus" /><Text class="font-display text-xl font-bold text-fg-muted">{t("screen.save-load.empty")}</Text></View>
                      </Show>
                    </View>
                    <Show when={s().auto}>
                      <Badge
                        tone="accent"
                        variant="soft"
                        class="absolute top-sm end-md @max-reflow/save-load-body:end-auto @max-reflow/save-load-body:start-sm"
                      >
                        {t("screen.save-load.auto")}
                      </Badge>
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </Scroll>
        )}
        end={() => (
          <Scroll
            class={`${packClass("Panel", "frame", "preview")}`}
            contentClass="gap-sm"
            data-blank={props.selected === ""}
          >
            <For each={props.slots}>
              {(s) => (
                <Show when={s().id === props.selected}>
                  <View class="flex-col @max-md:flex-row @max-md:items-center gap-sm w-full">
                    <Show
                      when={s().thumb !== 0}
                      fallback={
                        <View class={`w-full aspect-89/50 @max-md:w-xxl @max-md:@Layout.content rounded-card overflow-hidden items-center justify-center relative ${packClass("Well", "frame")}`}>
                          <View class="absolute inset-0 bg-radial from-accent-surface via-transparent to-transparent" />
                          <Icon class="relative size-icon-art @max-md:size-icon-lg text-fg-subtle opacity-dim" name={s().empty ? "plus" : s().auto ? "clock" : "map"} />
                        </View>
                      }
                    >
                      <Art class="w-full aspect-89/50 @max-md:w-xxl @max-md:@Layout.content h-auto object-cover rounded-card inset-ring-hairline inset-ring-border" kind="saveThumb" src={s().thumb} />
                    </Show>
                    <View class="flex-col gap-xs @Layout.text">
                      <Show
                        when={s().empty}
                        fallback={
                          <>
                            <Text class="font-display text-4xl @max-md:text-xl leading-tight font-bold line-clamp-2">{s().title}</Text>
                            <View class="flex-row flex-wrap gap-x-md gap-y-xxs">
                              <Text class="text-base @max-md:text-sm tabular-nums text-fg-muted @Layout.viewport @Layout.break line-clamp-2">{s().place}</Text>
                              <Text class="text-base font-semibold tabular-nums text-fg-muted">
                                {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                              </Text>
                              <Text class="text-base font-semibold tabular-nums text-fg-muted">{s().date}</Text>
                            </View>
                          </>
                        }
                      >
                        <Text class="text-base text-fg-muted">{t("screen.save-load.empty")}</Text>
                      </Show>
                    </View>
                  </View>
                </Show>
              )}
            </For>
            <Show when={props.preview}>
              <View>{props.preview?.()}</View>
            </Show>
            <Show
              when={props.mode === "save"}
              fallback={
                <Show when={selectedFull() && (props.onLoad || props.onDelete)}>
                  <View class="flex-row flex-wrap justify-end mt-auto pt-3 gap-2 border-t border-border-muted @max-md:pt-2">
                    <Show when={props.onDelete}>
                      <Button variant="danger" size="md" class="@Layout.action.intrinsic" onPress={(e) => props.onDelete?.(e, props.selected)}>
                        <Icon class="size-icon-xs" name="close" />
                        <Text>{t("screen.save-load.delete")}</Text>
                      </Button>
                    </Show>
                    <Show when={props.onLoad}>
                      <Button variant="primary" size="lg" class="@Layout.action.intrinsic min-w-4xl" onPress={(e) => props.onLoad?.(e, props.selected)}>
                        <Icon class="size-icon" name="play" />
                        <Text>{t("screen.save-load.load")}</Text>
                      </Button>
                    </Show>
                  </View>
                </Show>
              }
            >
              <View class="flex-row flex-wrap justify-end mt-auto pt-3 gap-2 border-t border-border-muted @max-md:pt-2">
                <Show when={selectedFull() && props.onDelete}>
                  <Button variant="danger" size="md" class="@Layout.action.intrinsic" onPress={(e) => props.onDelete?.(e, props.selected)}>
                    <Icon class="size-icon-xs" name="close" />
                    <Text>{t("screen.save-load.delete")}</Text>
                  </Button>
                </Show>
                <Show when={props.onNewSlot}>
                  <Button class="@Layout.action.intrinsic w-action" onPress={(e) => props.onNewSlot?.(e)}>
                    <Text>{t("screen.save-load.new")}</Text>
                  </Button>
                </Show>
                <Show when={props.onSave}>
                  <Button variant="primary" size="lg" class="@Layout.action.intrinsic min-w-4xl" onPress={(e) => props.onSave?.(e)}>
                    <Text>{t("screen.save-load.save")}</Text>
                  </Button>
                </Show>
              </View>
            </Show>
          </Scroll>
        )}
      />
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<SaveLoadScreenProps>> = {
  default: {"mode":"load","selected":"item-0","slots":[{"auto":true,"date":"Today 18:42","empty":false,"id":"item-0","place":"Old mill","played":15120,"thumb":0,"title":"Chapter 3"},{"auto":false,"date":"Yesterday","empty":false,"id":"item-1","place":"Harbour","played":9800,"thumb":0,"title":"Chapter 2"},{"auto":false,"date":"3 days ago","empty":false,"id":"item-3","place":"The sunken archive","played":6120,"thumb":0,"title":"Chapter 1"},{"auto":false,"date":"","empty":true,"id":"item-2","place":"","played":0,"thumb":0,"title":""}],"onBack":press,"onDelete":press,"onLoad":press,"onNewSlot":press,"onSave":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Select","back":"Back","details":"Delete"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"save-load","layer":"menu","focus":"Body/Slots/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
