import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatDuration, t } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Badge } from "../controls/badge";
import { RowCursor } from "../controls/row-cursor";
import { AdaptiveSplit } from "../layout/adaptive-split";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./save-load.en.strings.ts";

export interface SaveLoadScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** save or load: the title and the main action; anything but save loads. */
  mode: string;
  /** The saves in order: { id, title, place (empty: none), played (seconds), date (text; empty: none), auto (bool: an Auto badge), empty (bool: a free slot), thumb (texture; 0: an icon) }. */
  slots: ReadonlyArray<{ auto: boolean; date: string; empty: boolean; id: string; place: string; played: number; thumb: Texture | 0; title: string }>;
  /** The `id` of the slot the cursor is on: the game holds it (each `onSelect` writes it back); it has first focus and its details show beside the list. */
  selected: string;
  /** Content under the current slot's picture and details (hidden on a narrow screen); absent: none. */
  preview?: (() => JSX.Element) | undefined;
  /** Fires on the Back hint or the `back` action; the key is never given. */
  onBack?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on the Delete hint or the `details` action while a filled slot is current, with its key. Absent: no hint. */
  onDelete?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on confirm or a press on a filled slot while loading, with its key; an empty slot does nothing. */
  onLoad?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on confirm or a press on an empty slot while saving, with its key; left out, `onSave` gets it. */
  onNewSlot?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on confirm or a press on a slot while saving, with its key (the game confirms an overwrite). */
  onSave?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires when the cursor moves to another slot (focus or press), with its key. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * Lets the player save to, load or delete a save slot: given the mode, the
 * slots with their place, time played and date, and the slot under the cursor.
 * Saving or loading: the slots as rows on the stage, each with its
 * thumbnail, title, place, time played and date (autosaves marked, an empty
 * slot offered for a new save), and the current slot's picture and details
 * beside them. The cursor is on one slot at a time and the selection
 * follows it (`onSelect`); confirm on a slot acts on it: loads it, or saves
 * to it (`onNewSlot` on an empty one where the game passes it, else
 * `onSave`). Delete is the footer's hint on `details` while a filled slot
 * is current. No button is drawn: every action is the cursor's row or a
 * footer hint. The game writes the saves, and confirms an overwrite.
 *
 * Also known as: save game, load game, save slots, save menu, load menu, continue game, save files.
 */
export function SaveLoadScreen(props: SaveLoadScreenProps) {
  const current = () => props.slots.find((s) => s.id === props.selected);
  const selectedFull = () => current() !== undefined && !current()!.empty;
  const saving = () => props.mode === "save";
  const remove = (e: UiEvent) => {
    if (selectedFull()) props.onDelete?.(e, props.selected);
  };
  const take = (e: UiEvent, id: string) => {
    if (id !== props.selected) props.onSelect?.(e, id);
  };
  const act = (e: UiEvent, id: string) => {
    const slot = props.slots.find((s) => s.id === id);
    if (!slot) return;
    take(e, id);
    if (saving()) {
      if (slot.empty && props.onNewSlot) props.onNewSlot(e, id);
      else props.onSave?.(e, id);
    } else if (!slot.empty) props.onLoad?.(e, id);
  };
  // What confirm does on the current slot, as its hint reads.
  const verb = () =>
    saving()
      ? t("screen.save-load.save")
      : selectedFull()
        ? t("screen.save-load.load")
        : t("screen.common.select");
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
        <ScreenHeader title={saving() ? t("screen.save-load.saveTitle") : t("screen.save-load.loadTitle")} />
      )}
      footer={() => (
        <ScreenFooter
          hints={[
            { action: "confirm", label: verb(), onPress: (e) => act(e, props.selected) },
            { action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) },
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
          <Scroll class={`mask-scroll-y ${packClass("Screen", "ground")}`}>
            <View class={`gap-y-xxs ${packClass("List", "cascade")}`} focusGroup="stop" role="listbox">
              <For each={props.slots}>
                {(s) => (
                  <View
                    role="option"
                    selected={s().id === props.selected}
                    class={`relative flex-row group/slot items-center gap-x-lg py-xs px-panel min-h-row ${packClass("SaveLoad", "slot")} ${packClass("List", "item")}`}
                    onPress={(e) => act(e, s().id)}
                    onFocus={(e) => take(e, s().id)}
                    tabIndex={0}
                    focusCursor
                    autofocus={s().id === props.selected}
                    data-current={s().id === props.selected}
                    data-empty-slot={s().empty}
                  >
                    <RowCursor when={s().id === props.selected} />
                    <Show
                      when={!s().empty}
                      fallback={
                        <View class="relative @Layout.content w-3xl aspect-89/50 @max-reflow/save-load-body:w-xxl items-center justify-center">
                          <Icon class="size-icon-lg" name="plus" />
                        </View>
                      }
                    >
                      <Show
                        when={s().thumb !== 0}
                        fallback={
                          <View class={`relative @Layout.content w-3xl aspect-89/50 @max-reflow/save-load-body:w-xxl rounded-control overflow-hidden items-center justify-center ${packClass("Well", "frame")}`}>
                            <Icon class="relative size-icon-lg text-accent" name={s().auto ? "clock" : "map"} />
                          </View>
                        }
                      >
                        <Art class="relative w-3xl aspect-89/50 h-auto object-cover rounded-control @max-reflow/save-load-body:w-xxl" kind="saveThumb" src={s().thumb} />
                      </Show>
                    </Show>
                    <View class="relative @Layout.fill gap-y-xxs">
                      <Show
                        when={s().empty}
                        fallback={
                          <>
                            <View class="flex-row items-center gap-x-sm">
                              <Text class={`@Layout.text line-clamp-1 text-ellipsis ${packClass("Settings", "label")}`}>{s().title}</Text>
                              <Show when={s().auto}>
                                <Badge tone="accent" variant="soft" class="@Layout.content">
                                  {t("screen.save-load.auto")}
                                </Badge>
                              </Show>
                            </View>
                            <View class="flex-row flex-wrap gap-x-md">
                              <Show when={s().place !== ""}>
                                <Text class="line-clamp-1 text-ellipsis text-sm">{s().place}</Text>
                              </Show>
                              <Text class="text-sm tabular-nums whitespace-nowrap">
                                {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                              </Text>
                              <Show when={s().date !== ""}>
                                <Text class="text-sm tabular-nums whitespace-nowrap">{s().date}</Text>
                              </Show>
                            </View>
                          </>
                        }
                      >
                        <Text class={packClass("Settings", "label")}>{t("screen.save-load.empty")}</Text>
                      </Show>
                    </View>
                  </View>
                )}
              </For>
            </View>
          </Scroll>
        )}
        end={() => (
          <View class={`@Layout.fill flex-col gap-md @max-md:hidden ${packClass("Screen", "ground")}`}>
            <Show when={current()}>
              {(s) => (
                <View class="flex-col gap-md w-full" cue="pop" cueKey={s().id}>
                  <Show
                    when={s().thumb !== 0}
                    fallback={
                      <View class={`relative w-full aspect-89/50 overflow-hidden items-center justify-center ${packClass("Settings", "preview")}`}>
                        <View class={`absolute inset-0 pointer-events-none ${packClass("Settings", "preview-glow")}`} />
                        <View class={`relative size-xxl clip-hex items-center justify-center ${packClass("Settings", "medallion")}`}>
                          <Icon class="size-icon-display" name={s().empty ? "plus" : s().auto ? "clock" : "map"} />
                        </View>
                      </View>
                    }
                  >
                    <Art class="w-full aspect-89/50 h-auto object-cover rounded-card" kind="saveThumb" src={s().thumb} />
                  </Show>
                  <View class="flex-col gap-xs">
                    <Show
                      when={s().empty}
                      fallback={
                        <>
                          <Text class="font-display text-2xl leading-snug font-bold text-fg line-clamp-2">{s().title}</Text>
                          <Show when={s().place !== ""}>
                            <Text class="text-base text-fg-muted @Layout.break line-clamp-2">{s().place}</Text>
                          </Show>
                          <View class="flex-row flex-wrap gap-x-md gap-y-xxs">
                            <Text class="text-base font-semibold tabular-nums text-fg-muted">
                              {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                            </Text>
                            <Show when={s().date !== ""}>
                              <Text class="text-base font-semibold tabular-nums text-fg-muted">{s().date}</Text>
                            </Show>
                          </View>
                        </>
                      }
                    >
                      <Text class="font-display text-2xl leading-snug font-bold text-fg">{t("screen.save-load.empty")}</Text>
                    </Show>
                  </View>
                </View>
              )}
            </Show>
            <Show when={props.preview}>
              <View>{props.preview?.()}</View>
            </Show>
          </View>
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
export const actions = {"confirm":"Save or load","back":"Back","details":"Delete"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"save-load","layer":"menu","focus":"Body/Slots/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
