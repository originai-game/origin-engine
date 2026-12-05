import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import { Button } from "../../controls/button";
import "./rhythm.en.strings.ts";

export interface RhythmSongChart {
  /** The chart's stable key: what chart names and what onChart passes. */
  id: string;
  /** The chart's name as the game words it (Easy, Hard, Expert). */
  label: string;
  /** Its level as the game words it (7, 12+). */
  level: string;
  /** easy, normal, hard, expert or master: the chip's colour; any other word takes the plain chip. */
  kind: string;
  /** The chart cannot be played yet: its chip is greyed with a lock in place of its level and cannot be chosen. Default false. */
  locked?: boolean;
}

export interface RhythmSongSelectProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The page's heading (a pack or folder name); empty takes the kit's (Songs). */
  title: string;
  /** The songs in the game's order, keyed rows of { id, title, artist, bpm, length, jacket, locked, fresh, cleared, best, grade, charts }: bpm and length as the game words them (128, 90–180; 2:14); jacket the cover art texture (og.load.texture, 0 draws a music glyph on a lit ground); locked the song cannot be played yet (disabled); fresh newly added (New); cleared the player has cleared it (Cleared, shown only on the best plate, so only with a best or a grade); best the player's best score as the game words it (948,220), empty none; grade the best grade (S, AA), empty none; charts its difficulties as chips, none when absent. Empty shows No songs yet. */
  songs: ReadonlyArray<{ id: string; title: string; artist: string; bpm: string; length: string; jacket: Texture | 0; locked: boolean; fresh: boolean; cleared: boolean; best?: string; grade?: string; charts?: ReadonlyArray<RhythmSongChart> }>;
  /** The id of the song in focus as the game holds it (its card lifted, its hero shown); empty or an unknown id shows Choose a song. */
  selected: string;
  /** The id of the chart chosen for the selected song (its chip lit); empty or absent is none. */
  chart?: string;
  /** The id of the song whose preview the game is playing (Previewing, with playing bars on its card); empty is none. */
  previewing: string;
  /** The list's state: empty when the songs are there, loading while the game fetches them (a spinner), error when it could not (an error with Retry); any other word reads as empty. */
  status: string;
  /** Fires with the event and the song's id when its card is pressed; a locked song is disabled and reports nothing. */
  onChoose?: (e: UiEvent, key: string) => void;
  /** Fires with the event, the selected song's id and the chart's id when a chart chip is pressed; a locked chart or song reports nothing. */
  onChart?: (e: UiEvent, key: string, chart: string) => void;
  /** Fires with the event and the selected song's id when Play (the gold plate) is pressed; disabled for a locked song. Without it the plate is hidden. */
  onPlay?: (e: UiEvent, key: string) => void;
  /** Fires with the event and a song's id: on the details action (X, pad Y) on a focused card with that card's id, and on the Preview button (disabled for a locked song) with the selected song's id. */
  onPreview?: (e: UiEvent, key: string) => void;
  /** Fires with the event when Retry is pressed; offered only while status is error. */
  onRetry?: (e: UiEvent) => void;
}

function Jacket(props: { jacket: Texture | 0; class: string; icon: string }) {
  return (
    <View class={`relative overflow-hidden flex-row items-center justify-center ${props.class}`}>
      <Show when={props.jacket} fallback={<Icon class={props.icon} name="music" />}>
        <Image class="absolute inset-0 size-full object-cover" src={props.jacket} />
      </Show>
    </View>
  );
}

function PlayingBars() {
  return (
    <View class="flex-row items-end gap-0.5 h-icon-sm">
      <View class={`w-indicator h-3/5 ${packClass("RhythmSongSelect", "playing-bar")}`} />
      <View class={`w-indicator h-full ${packClass("RhythmSongSelect", "playing-bar")}`} />
      <View class={`w-indicator h-2/5 ${packClass("RhythmSongSelect", "playing-bar")}`} />
    </View>
  );
}

/**
 * Lets the player browse songs, preview one, pick a chart and play it,
 * showing each song's artist, tempo, length, best score and grade, and
 * whether it is new or locked, from `songs`. Like a music game's select screen: on the start side a
 * column of album cards (big jacket art, title, artist, the best grade on
 * a crest, New and a lock in words), the selected one lifted and lit; on
 * the end side the selected song's hero: its jacket huge in a glowing
 * frame, its title in display type, BPM and length, its charts as coloured
 * difficulty chips with their levels, the best score and grade, and
 * Preview (steel, playing bars while it plays) beside the gold Play plate.
 * Reports choose, chart, play and preview with their keys; a locked song
 * or chart reports nothing. The game owns unlocking, the selection, the
 * preview audio and the loading; status shows its loading and error
 * states, and the error state offers Retry (retry).
 *
 * Also known as: music select, track list, song list, song wheel, level select, setlist.
 */
export function RhythmSongSelect(props: RhythmSongSelectProps) {
  const heading = () => props.title !== "" ? props.title : t("rhythm.songs.title");
  return (
    <View class={`@container/song-select-body flex-col gap-4 w-full @Layout.fill ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={heading()} busy={props.status === "loading"}>
      <Text class={`@Layout.content max-w-full whitespace-nowrap text-ellipsis overflow-hidden ${packClass("RhythmSongSelect", "title")}`} role="heading" level={1}>{heading()}</Text>
      <Show when={props.status === "loading"} fallback={
        <Show when={props.status === "error"} fallback={
          <Show when={(props.songs ?? []).length} fallback={
            <View role="status" class="flex-col items-center justify-center @Layout.viewport">
              <EmptyState icon="music" title={t("rhythm.songs.empty")} />
            </View>
          }>
            <View class="flex-row @max-reflow/song-select-body:flex-col-reverse items-stretch gap-6 @max-reflow/song-select-body:gap-3 @Layout.viewport w-full">
              {/* Album cards */}
              <Scroll class="w-2/5 max-w-pane-sm @max-reflow/song-select-body:w-full @max-reflow/song-select-body:max-w-full @Layout.pane mask-scroll-y" contentClass="@Layout.content w-full">
                <View role="listbox" label={t("rhythm.songs.list")} class={`flex-col gap-2 w-full py-1 px-1 ${packClass("List", "cascade")}`}>
                  <For each={props.songs ?? []} key={(s) => s.id}>
                    {(s) => (
                      <View
                        role="option" label={s().title} description={s().artist}
                        selected={s().id === props.selected} disabled={s().locked}
                        onPress={(e) => props.onChoose?.(e, s().id)}
                        onAction={{ details: (e) => props.onPreview?.(e, s().id) }}
                        data-selected={s().id === props.selected} data-locked={s().locked}
                        class={`group/song flex-row items-center gap-3 p-2 pe-4 w-full ${packClass("RhythmSongSelect", "item")} ${packClass("List", "item")}`}
                      >
                        <Jacket jacket={s().jacket} class={`@Layout.content size-xl group-data-selected/song:size-xxl ${packClass("RhythmSongSelect", "cover")}`} icon={`size-icon-xl ${packClass("RhythmSongSelect", "icon")}`} />
                        <View class="flex-col items-start gap-0.5 @Layout.fill">
                          <Text class={`max-w-full whitespace-nowrap text-ellipsis overflow-hidden ${packClass("RhythmSongSelect", "name")}`}>{s().title}</Text>
                          <Text class={`max-w-full whitespace-nowrap text-ellipsis overflow-hidden ${packClass("RhythmSongSelect", "artist")}`}>{s().artist}</Text>
                          <View class="flex-row flex-wrap items-center gap-1.5">
                            <Show when={s().id === props.previewing}><PlayingBars /></Show>
                            <Show when={s().fresh}><Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "fresh")}`}>{t("rhythm.songs.fresh")}</Text></Show>
                            <Show when={s().locked}>
                              <View class={`flex-row items-center gap-1 ${packClass("RhythmSongSelect", "locked")}`}>
                                <Icon class="size-icon-sm" name="lock" />
                                <Text class="whitespace-nowrap">{t("rhythm.songs.locked")}</Text>
                              </View>
                            </Show>
                          </View>
                        </View>
                        <Show when={s().grade}>
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("RhythmSongSelect", "grade")}`} label={t("rhythm.songs.grade", { grade: s().grade ?? "" })}>{s().grade}</Text>
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </Scroll>
              {/* Hero */}
              <Show when={(props.songs ?? []).find((s) => s.id === props.selected)} fallback={
                <View label={t("rhythm.songs.none")} class="flex-col items-center justify-center @Layout.fill">
                  <EmptyState icon="music" title={t("rhythm.songs.none")} />
                </View>
              }>
                {(s) => (
                  <View label={s().title} data-locked={s().locked} class="group/detail flex-row @max-reflow/song-select-body:flex-row items-center gap-6 @max-reflow/song-select-body:gap-3 @Layout.fill @max-reflow/song-select-body:@Layout.content">
                    <View class={`@Layout.content size-7xl @max-reflow/song-select-body:size-xxl p-1.5 @max-reflow/song-select-body:p-0.5 ${packClass("RhythmSongSelect", "jacket-frame")}`} cue="pop" cueKey={s().id}>
                      <Jacket jacket={s().jacket} class={`size-full ${packClass("RhythmSongSelect", "jacket")}`} icon={`size-art @max-reflow/song-select-body:size-icon-xxl ${packClass("RhythmSongSelect", "icon")}`} />
                    </View>
                    <View class="flex-col items-start gap-3 @max-reflow/song-select-body:gap-1 @Layout.fill">
                      <Text class={`w-full line-clamp-2 ${packClass("RhythmSongSelect", "detail-title")}`}>{s().title}</Text>
                      <Text class={`w-full whitespace-nowrap text-ellipsis overflow-hidden ${packClass("RhythmSongSelect", "detail-artist")}`}>{s().artist}</Text>
                      <View class="flex-row flex-wrap items-baseline gap-4 @max-reflow/song-select-body:hidden">
                        <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "fact")}`}>{t("rhythm.songs.bpm", { bpm: s().bpm })}</Text>
                        <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "fact")}`}>{s().length}</Text>
                      </View>
                      <Show when={(s().charts ?? []).length}>
                        <View class="flex-row flex-wrap items-stretch gap-2" role="radiogroup" label={t("rhythm.songs.charts")}>
                          <For each={s().charts ?? []} key={(c) => c.id}>
                            {(c) => (
                              <View
                                role="radio" label={`${c().label} ${c().level}`} checked={c().id === props.chart} disabled={s().locked || c().locked === true}
                                onPress={(e) => props.onChart?.(e, s().id, c().id)}
                                class={`group/chart flex-col items-center gap-0 min-w-xl px-3 py-1.5 ${packClass("RhythmSongSelect", "chart")}`}
                                data-checked={c().id === props.chart} data-locked={c().locked === true}
                                data-kind-easy={c().kind === "easy"} data-kind-normal={c().kind === "normal"} data-kind-hard={c().kind === "hard"} data-kind-expert={c().kind === "expert"} data-kind-master={c().kind === "master"}
                              >
                                <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "chart-level")}`}>{c().locked ? "" : c().level}</Text>
                                <Show when={c().locked}><Icon class="size-icon-lg" name="lock" /></Show>
                                <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "chart-label")}`}>{c().label}</Text>
                              </View>
                            )}
                          </For>
                        </View>
                      </Show>
                      <Show when={s().best || s().grade}>
                        <View class={`flex-row items-center gap-4 px-4 py-2 @max-reflow/song-select-body:hidden ${packClass("RhythmSongSelect", "best-plate")}`}>
                          <Show when={s().grade}><Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "best-grade")}`}>{s().grade}</Text></Show>
                          <Show when={s().best}>
                            <View class="flex-col gap-0">
                              <Text class={packClass("RhythmSongSelect", "fact-label")}>{t("rhythm.songs.best")}</Text>
                              <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "best")}`}>{s().best}</Text>
                            </View>
                          </Show>
                          <Show when={s().cleared}>
                            <View class={`flex-row items-center gap-1 ${packClass("RhythmSongSelect", "cleared")}`}>
                              <Icon class="size-icon-sm" name="check" />
                              <Text class="whitespace-nowrap">{t("rhythm.songs.cleared")}</Text>
                            </View>
                          </Show>
                        </View>
                      </Show>
                      <View class="flex-row flex-wrap items-stretch gap-3 pt-1">
                        <Button variant="neutral" label={s().id === props.previewing ? t("rhythm.songs.previewing") : t("rhythm.songs.preview")}
                          pressed={s().id === props.previewing} disabled={s().locked}
                          onPress={(e) => props.onPreview?.(e, s().id)} onAction={{ details: (e) => props.onPreview?.(e, s().id) }}
                          class="min-w-action min-h-control-lg flex-row items-center justify-center gap-2">
                          <Show when={s().id === props.previewing} fallback={<Icon class="size-icon-lg" name="music" />}><PlayingBars /></Show>
                          <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "preview-label")}`}>{s().id === props.previewing ? t("rhythm.songs.previewing") : t("rhythm.songs.preview")}</Text>
                        </Button>
                        <Show when={props.onPlay}>
                          <Button variant="primary" label={t("rhythm.songs.play")} disabled={s().locked} onPress={(e) => props.onPlay?.(e, s().id)}
                            class="min-w-action min-h-control-lg flex-row items-center justify-center gap-2">
                            <Icon class="size-icon-lg" name="play" />
                            <Text class={`whitespace-nowrap ${packClass("RhythmSongSelect", "preview-label")}`}>{t("rhythm.songs.play")}</Text>
                          </Button>
                        </Show>
                      </View>
                    </View>
                  </View>
                )}
              </Show>
            </View>
          </Show>
        }>
          <View role="alert" class="flex-col items-center justify-center @Layout.viewport">
            <ErrorState body={t("rhythm.songs.error")} retryLabel={t("rhythm.songs.retry")} {...(props.onRetry ? { onRetry: props.onRetry } : {})} />
          </View>
        </Show>
      }>
        <View role="status" class="flex-col items-center justify-center @Layout.viewport">
          <View class={`flex-col items-center gap-1 ${packClass("Plate", "frame")}`}>
            <Spinner name={t("rhythm.songs.loading")} />
            <Text class={`${packClass("RhythmSongSelect", "loading")} text-center`}>{t("rhythm.songs.loading")}</Text>
          </View>
        </View>
      </Show>
    </View>
  );
}

const charts = (e: string, n: string, h: string, x: string, lockX = false) => [
  { id: "easy", label: "Easy", level: e, kind: "easy" },
  { id: "normal", label: "Normal", level: n, kind: "normal" },
  { id: "hard", label: "Hard", level: h, kind: "hard" },
  { id: "expert", label: "Expert", level: x, kind: "expert", locked: lockX },
];
const songs = [
  { id: "skyline", title: "Skyline Drive", artist: "Neon Harbor", bpm: "128", length: "2:14", jacket: 0 as const, locked: false, fresh: false, cleared: true, best: "962,410", grade: "S", charts: charts("3", "6", "9", "12") },
  { id: "ember", title: "Ember Waltz", artist: "Lumen & Vale", bpm: "96", length: "3:02", jacket: 0 as const, locked: false, fresh: true, cleared: false, best: "", grade: "", charts: charts("2", "5", "8", "11", true) },
  { id: "static", title: "Static Bloom", artist: "Kiri", bpm: "174", length: "1:58", jacket: 0 as const, locked: false, fresh: false, cleared: true, best: "781,200", grade: "A", charts: charts("4", "7", "10", "13") },
  { id: "glass", title: "Glasswing", artist: "Teleport Choir", bpm: "200", length: "2:05", jacket: 0 as const, locked: false, fresh: false, cleared: true, best: "1,000,000", grade: "SSS", charts: charts("5", "8", "11", "14") },
  { id: "vault", title: "Vault of Echoes", artist: "Orchid Unit", bpm: "90–180", length: "2:47", jacket: 0 as const, locked: true, fresh: false, cleared: false, best: "", grade: "", charts: charts("4", "7", "10", "13", true) },
];

export const fixtures: Record<string, Partial<RhythmSongSelectProps>> = {
  default: { title: "", selected: "skyline", chart: "hard", previewing: "", status: "", songs, onPlay: () => {} },
  previewing: { title: "Neon Nights Pack", selected: "ember", chart: "normal", previewing: "ember", status: "", songs, onPlay: () => {} },
  locked: { title: "", selected: "vault", chart: "", previewing: "", status: "", songs },
  empty: { title: "", selected: "", previewing: "", status: "", songs: [] },
  loading: { title: "", selected: "", previewing: "", status: "loading", songs: [] },
  error: { title: "", selected: "", previewing: "", status: "error", songs: [] },
};
