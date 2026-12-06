import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatDuration, t } from "@origingame/engine/ui";
import { Art } from "../../controls/art";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { RowCursor } from "../../controls/row-cursor";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { ScreenStage } from "../../layout/screen-stage";
import "./save-load.en.strings.ts";

export interface SaveLoadPanelProps {
  /** Classes after the panel's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** Render the save/load panel directly without a full-screen `ScreenStage` wrapper, for embedding inside a custom screen or tabbed container; default false. */
  embedded?: boolean | undefined;
  /** save or load: the title and the main action; anything but save loads. */
  mode: string;
  /** The saves in order: { id, title, place (empty: none), played (seconds), date (text; empty: none), auto (bool: an Auto tag), empty (bool: a free slot), thumb (texture; 0: an icon) }. */
  slots: ReadonlyArray<{ auto: boolean; date: string; empty: boolean; id: string; place: string; played: number; thumb: Texture | 0; title: string }>;
  /** The `id` of the slot the cursor is on: the game holds it (each `onSelect` writes it back); it has first focus and its details show beside the list. */
  selected: string;
  /** Content under the current slot's picture and details (hidden on a narrow screen); absent: none. */
  preview?: (() => JSX.Element) | undefined;
  /** Fires on the Back hint or the `back` action. */
  onBack?: ((e: UiEvent) => void) | undefined;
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
 * Saving or loading: one window, the slots as plates in its body, each with
 * its thumbnail in a well, title, place, time played and date (autosaves
 * tagged, an empty slot offered for a new save), and the current slot's
 * picture and details beside them. The cursor is on one slot at a time and the selection
 * follows it (`onSelect`); confirm on a slot acts on it: loads it, or saves
 * to it (`onNewSlot` on an empty one where the game passes it, else
 * `onSave`). Delete is the foot band's hint on `details` while a filled slot
 * is current. No button is drawn: every action is the cursor's slot or a
 * foot band hint. The game writes the saves, and confirms an overwrite.
 *
 * Also known as: save game, load game, save slots, save menu, load menu, continue game, save files.
 */
export function SaveLoadPanel(props: SaveLoadPanelProps) {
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
  const panel = () => (
      <Panel
        class="@Layout.fill w-full min-h-0"
        title={saving() ? t("screen.save-load.saveTitle") : t("screen.save-load.loadTitle")}
        icon="save"
        footer={() => (
          <HintBar
            class="ms-auto"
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
          gridClass="gap-x-lg @max-md:gap-y-3"
          startClass="@max-3xl/save-load-stage:col-span-full"
          start={() => (
            <Scroll class="mask-scroll-y" contentClass="p-xxs">
              <View class={`gap-y-sm ${packClass("List", "cascade")}`} focusGroup="stop" role="listbox">
                <For each={props.slots}>
                  {(s) => (
                    <View
                      role="option"
                      selected={s().id === props.selected}
                      class={`relative flex-row group/slot items-center gap-x-md p-sm min-h-row ${packClass("SaveLoad", "slot")} ${packClass("List", "item")}`}
                      onPress={(e) => act(e, s().id)}
                      onFocus={(e) => take(e, s().id)}
                      tabIndex={0}
                      focusCursor
                      autofocus={s().id === props.selected}
                      data-current={s().id === props.selected}
                      data-empty-slot={s().empty}
                    >
                      <RowCursor when={s().id === props.selected} />
                      <View class={`relative @Layout.content w-3xl aspect-89/50 @max-reflow/save-load-body:w-xxl overflow-hidden items-center justify-center @Surface.well`}>
                        <Show
                          when={!s().empty && s().thumb !== 0}
                          fallback={<Icon class={`size-icon-lg ${packClass("SaveLoad", "thumb-icon")}`} name={s().empty ? "plus" : s().auto ? "clock" : "map"} />}
                        >
                          <Art class="absolute inset-0 size-full object-cover" kind="saveThumb" src={s().thumb} />
                        </Show>
                      </View>
                      <View class="relative @Layout.fill gap-y-xs">
                        <Show
                          when={s().empty}
                          fallback={
                            <>
                              <View class="flex-row items-center gap-x-sm">
                                <Text class={`@Layout.text line-clamp-1 text-ellipsis ${packClass("SaveLoad", "title")}`}>{s().title}</Text>
                                <Show when={s().auto}>
                                  <Text class={`@Layout.content whitespace-nowrap ${packClass("SaveLoad", "tag")}`}>{t("screen.save-load.auto")}</Text>
                                </Show>
                              </View>
                              <View class={`flex-row flex-wrap gap-x-md ${packClass("SaveLoad", "meta")}`}>
                                <Show when={s().place !== ""}>
                                  <Text class="line-clamp-1 text-ellipsis">{s().place}</Text>
                                </Show>
                                <Text class="whitespace-nowrap">
                                  {t("screen.save-load.Played", { s_played: formatDuration(s().played) })}
                                </Text>
                                <Show when={s().date !== ""}>
                                  <Text class="whitespace-nowrap">{s().date}</Text>
                                </Show>
                              </View>
                            </>
                          }
                        >
                          <Text class={packClass("SaveLoad", "title")} data-empty-slot>{t("screen.save-load.empty")}</Text>
                        </Show>
                      </View>
                    </View>
                  )}
                </For>
              </View>
            </Scroll>
          )}
          end={() => (
            <View class="@Layout.fill flex-col gap-md @max-md:hidden @max-3xl/save-load-stage:hidden">
              <Show when={current()}>
                {(s) => (
                  <View class="flex-col gap-md w-full" cue="pop" cueKey={s().id}>
                    <View class={`relative w-full aspect-89/50 overflow-hidden items-center justify-center @Surface.well`}>
                      <Show
                        when={s().thumb !== 0}
                        fallback={
                          <>
                            <View class={`absolute inset-0 pointer-events-none ${packClass("Settings", "preview-glow")}`} />
                            <View class={`relative size-xxl clip-hex items-center justify-center ${packClass("Settings", "medallion")}`}>
                              <Icon class="size-icon-display" name={s().empty ? "plus" : s().auto ? "clock" : "map"} />
                            </View>
                          </>
                        }
                      >
                        <Art class="absolute inset-0 size-full object-cover" kind="saveThumb" src={s().thumb} />
                      </Show>
                    </View>
                    <View class="flex-col gap-xs">
                      <Show
                        when={s().empty}
                        fallback={
                          <>
                            <Text class={`line-clamp-2 ${packClass("Settings", "name")}`}>{s().title}</Text>
                            <Show when={s().place !== ""}>
                              <Text class="@Layout.break line-clamp-2 @Type.kicker">{s().place}</Text>
                            </Show>
                            <View class={`flex-row flex-wrap gap-x-md gap-y-xxs ${packClass("SaveLoad", "meta")}`}>
                              <Text>{t("screen.save-load.Played", { s_played: formatDuration(s().played) })}</Text>
                              <Show when={s().date !== ""}>
                                <Text>{s().date}</Text>
                              </Show>
                            </View>
                          </>
                        }
                      >
                        <Text class={packClass("Settings", "name")}>{t("screen.save-load.empty")}</Text>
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
      </Panel>
  );

  const actionMap = { back: (e: UiEvent) => props.onBack?.(e), details: remove };

  return (
    <Show
      when={!props.embedded}
      fallback={
        <View class={`@container/save-load-stage @container/save-load-body @Layout.fill w-full min-h-0 ${props.class ?? ""}`} onAction={actionMap}>
          {panel()}
        </View>
      }
    >
      <ScreenStage
        stageClass="@container/save-load-stage"
        screen="save-load"
        measure="xl"
        glass
        class={props.class}
        mainClass="@container/save-load-body @Layout.fill"
        onAction={actionMap}
      >
        {panel()}
      </ScreenStage>
    </Show>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const ground = "screen";

export const fixtures: Record<string, Partial<SaveLoadPanelProps>> = {
  default: {"mode":"load","selected":"item-0","slots":[{"auto":true,"date":"Today 18:42","empty":false,"id":"item-0","place":"Old mill","played":15120,"thumb":0,"title":"Chapter 3"},{"auto":false,"date":"Yesterday","empty":false,"id":"item-1","place":"Harbour","played":9800,"thumb":0,"title":"Chapter 2"},{"auto":false,"date":"3 days ago","empty":false,"id":"item-3","place":"The sunken archive","played":6120,"thumb":0,"title":"Chapter 1"},{"auto":false,"date":"","empty":true,"id":"item-2","place":"","played":0,"thumb":0,"title":""}],"onBack":press,"onDelete":press,"onLoad":press,"onNewSlot":press,"onSave":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Save or load","back":"Back","details":"Delete"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"save-load","layer":"menu","focus":"Body/Slots/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
