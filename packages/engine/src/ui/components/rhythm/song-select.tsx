import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import { Button } from "../../controls/button";
import "./rhythm.en.strings.ts";

export interface RhythmSongSelectProps {
  class?: string;
  /** The page's heading (a pack or folder name); empty takes the kit's (Songs). */
  title: string;
  /** The songs in the game's order, keyed rows of { id, title, artist, bpm, length, jacket, locked, fresh, cleared }: bpm and length as the game words them (128, 90–180; 2:14); jacket the cover art texture (og.load.texture, 0 none); locked the song cannot be played yet (its row is disabled); fresh newly added (New); cleared the player has cleared it (Cleared). */
  songs: ReadonlyArray<{ id: string; title: string; artist: string; bpm: string; length: string; jacket: Texture | 0; locked: boolean; fresh: boolean; cleared: boolean }>;
  /** The song in focus as the game holds it (its row selected, its details shown); empty is none. */
  selected: string;
  /** The song whose preview the game is playing (Previewing); empty is none. */
  previewing: string;
  /** The list's state: empty when the songs are there, loading while the game fetches them, error when it could not. */
  status: string;
  /** Choose the song; the row's key. A locked song's row is disabled and reports nothing. */
  onChoose?: (e: UiEvent, key: string) => void;
  /** Preview; the details action (X, pad Y) on a focused row, with that row's key, and the Preview button with the selected song's key. */
  onPreview?: (e: UiEvent, key: string) => void;
  /** Retry; offered only while status is error. */
  onRetry?: (e: UiEvent) => void;
}

/**
 * Choosing a song: the game's list (jacket, title, artist, BPM, with New,
 * Cleared, Locked, Selected and Previewing named in words) beside the
 * selected song's details. Each song is a cut plate of dark glass; the
 * selected one is washed in the HUD's accent and stepped in. A row reports
 * choose with its key; Preview (the button, or the details action on a row)
 * reports preview with its key. A locked song is a disabled row and reports
 * nothing. The game owns unlocking, the selection, the preview audio and
 * the loading; status shows its loading and error states, and the error
 * state offers Retry (retry).
 */
export function RhythmSongSelect(props: RhythmSongSelectProps) {
  return (
    <View
      class={`@container/song-select-body flex-col gap-3 w-full @Layout.fill ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : t("rhythm.songs.title")}
      busy={props.status === "loading"}
    >
      <View class={`flex-row @Layout.pane w-full`}>
        <Text class={`text-display-lg @max-reflow/song-select-body:text-title leading-tight font-bold tracking-label uppercase @Layout.text whitespace-nowrap text-ellipsis overflow-hidden text-fg`}>
          {props.title !== "" ? props.title : t("rhythm.songs.title")}
        </Text>
      </View>
      <Show when={props.status === "loading"} fallback={
        <Show when={props.status === "error"} fallback={
          <Show when={(props.songs ?? []).length} fallback={
            <View role="status" class={`flex-col items-center justify-center @Layout.viewport`}>
              <EmptyState icon="music" title={t("rhythm.songs.empty")} />
            </View>
          }>
            <View class={`@Layout.master-detail gap-4 @Layout.viewport items-stretch @max-reflow/song-select-body:@Layout.master-detail.stacked`}>
              <Scroll class={`mask-scroll-y @max-reflow/song-select-body:w-full`}>
                <View role="listbox" label={t("rhythm.songs.list")} class={`flex-col gap-1.5 w-full py-1 ps-0.5 pe-2 @max-reflow/song-select-body:pe-0.5 ${packClass("List", "cascade")}`}>
                  <For each={props.songs ?? []} key={(s) => s.id}>
                    {(s) => (
                      <View
                        role="option"
                        label={s().title}
                        description={s().artist}
                        selected={s().id === props.selected}
                        disabled={s().locked}
                        onPress={(e) => props.onChoose?.(e, s().id)}
                        onAction={{ details: (e) => props.onPreview?.(e, s().id) }}
                        data-selected={s().id === props.selected}
                        class={`group/song transition duration-control self-stretch @Layout.text min-h-control py-1.5 ps-1.5 pe-3 hover:bg-surface-hover data-selected:ms-4 @max-reflow/song-select-body:data-selected:ms-0 data-selected:py-2 ${s().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")}`}
                      >
                        <View class={`flex-row items-center gap-4 w-full @Layout.text`}>
                          <View class={`@Layout.content size-lg group-data-selected/song:size-xl overflow-hidden ${packClass("Tile", "frame")} ${s().locked ? "opacity-dim" : ""}`}>
                            <Show when={s().jacket} fallback={
                              <View class={`size-full flex-row items-center justify-center`}>
                                <Icon class={`size-11/25 text-hud-accent-ink`} name="music" />
                              </View>
                            }>
                              <Image class={`size-full object-cover`} src={s().jacket} />
                            </Show>
                          </View>
                          <View class={`flex-col items-start gap-0.5 @Layout.viewport`}>
                            <Text class={`max-w-full text-start text-xl @max-reflow/song-select-body:text-base leading-tight font-semibold whitespace-nowrap text-ellipsis overflow-hidden ${s().locked ? "text-fg-muted" : "text-fg"} group-data-selected/song:text-3xl @max-reflow/song-select-body:group-data-selected/song:text-base group-data-selected/song:font-bold`}>
                              {s().title}
                            </Text>
                            <Text class={`max-w-full text-start text-caption whitespace-nowrap text-ellipsis overflow-hidden text-fg-muted`}>
                              {s().artist}
                            </Text>
                            <Show when={s().id === props.selected || s().id === props.previewing || s().fresh || s().cleared || s().locked}>
                              <View class={`flex flex-row flex-wrap gap-1 mt-0.75`}>
                                <Show when={s().id === props.selected}>
                                  <Badge tone="accent" variant="soft">{t("rhythm.songs.selected")}</Badge>
                                </Show>
                                <Show when={s().id === props.previewing}>
                                  <Badge tone="accent" variant="soft" class="gap-1">
                                    <View class={`flex-row items-end gap-0.5 h-icon-xxs`}>
                                      <View class={`w-indicator h-3/5 bg-current animate-pulse`} />
                                      <View class={`w-indicator h-full bg-current animate-pulse`} />
                                      <View class={`w-indicator h-2/5 bg-current animate-pulse`} />
                                    </View>
                                    <Text class="whitespace-nowrap">{t("rhythm.songs.previewing")}</Text>
                                  </Badge>
                                </Show>
                                <Show when={s().fresh}>
                                  <Badge tone="accent" variant="solid">{t("rhythm.songs.fresh")}</Badge>
                                </Show>
                                <Show when={s().cleared}>
                                  <Badge tone="success" variant="soft">{t("rhythm.songs.cleared")}</Badge>
                                </Show>
                                <Show when={s().locked}>
                                  <Badge tone="neutral" variant="soft" class="gap-1">
                                    <Icon class="size-icon-xs" name="lock" />
                                    <Text class="whitespace-nowrap">{t("rhythm.songs.locked")}</Text>
                                  </Badge>
                                </Show>
                              </View>
                            </Show>
                          </View>
                          <Text class={`text-title @max-reflow/song-select-body:text-base leading-none font-bold tabular-nums whitespace-nowrap ${s().locked ? "text-fg-muted" : "text-fg"}`}>
                            {t("rhythm.songs.bpm", { bpm: s().bpm })}
                          </Text>
                        </View>
                      </View>
                    )}
                  </For>
                </View>
              </Scroll>
              <Show when={props.selected === ""}>
                <View label={t("rhythm.songs.none")} class={`flex-col items-center justify-center @Layout.viewport`}>
                  <EmptyState icon="music" title={t("rhythm.songs.none")} />
                </View>
              </Show>
              <For each={props.songs ?? []} key={(s) => s.id}>
                {(s) => (
                  <Show when={s().id === props.selected}>
                    <View
                      label={s().title}
                      data-locked={s().locked}
                      class={`group/detail @Layout.pane @max-reflow/song-select-body:@Layout.content @max-reflow/song-select-body:w-full ${packClass("Panel", "frame", "flush")}`}
                    >
                      <View class={`flex-row items-start gap-4 w-full @Layout.text @max-reflow/song-select-body:items-center`}>
                        <View class={`@Layout.content w-21/50 max-w-sm @max-reflow/song-select-body:w-xxl @max-reflow/song-select-body:max-w-none aspect-square rounded-sheet bg-linear-to-b from-sheen to-hud-accent shadow-glow p-0.75 group-data-locked/detail:from-rim-strong group-data-locked/detail:via-rim group-data-locked/detail:to-rim-soft group-data-locked/detail:shadow-none`}>
                          <View class={`relative size-full rounded-panel bg-glass`}>
                            <Show when={s().jacket} fallback={
                              <View class={`absolute inset-0 flex-row items-center justify-center`}>
                                <Icon class={`size-11/25 text-hud-accent-ink`} name="music" />
                              </View>
                            }>
                              <Image class={`size-full rounded-panel object-cover`} src={s().jacket} />
                            </Show>
                            <View class={`absolute inset-0 rounded-panel bg-shade-deep opacity-0 group-data-locked/detail:opacity-100`} />
                          </View>
                        </View>
                        <View class={`flex-col items-start gap-1 @Layout.viewport`}>
                          <Show when={s().fresh || s().locked}>
                            <View class={`flex flex-row flex-wrap gap-1`}>
                              <Show when={s().fresh}>
                                <Badge tone="accent" variant="solid">{t("rhythm.songs.fresh")}</Badge>
                              </Show>
                              <Show when={s().locked}>
                                <Badge tone="neutral" variant="soft" class="gap-1">
                                  <Icon class="size-icon-xs" name="lock" />
                                  <Text class="whitespace-nowrap">{t("rhythm.songs.locked")}</Text>
                                </Badge>
                              </Show>
                            </View>
                          </Show>
                          <Text class={`w-full text-start text-display-xl @max-reflow/song-select-body:text-title leading-tight font-bold line-clamp-2 text-fg`}>
                            {s().title}
                          </Text>
                          <Text class={`w-full text-start text-base @max-reflow/song-select-body:text-caption whitespace-nowrap text-ellipsis overflow-hidden text-fg-muted`}>
                            {s().artist}
                          </Text>
                          <View class={`flex flex-row flex-wrap gap-2 py-1 items-stretch max-w-full @max-reflow/song-select-body:flex-nowrap @max-reflow/song-select-body:items-center @max-reflow/song-select-body:py-0`}>
                            <View class={`flex-col items-start gap-0 @Layout.text @max-reflow/song-select-body:@Layout.pane @max-reflow/song-select-body:flex-row @max-reflow/song-select-body:items-baseline @max-reflow/song-select-body:gap-1 ${packClass("Plate", "frame", "tight")}`}>
                              <Text class={`text-xs font-semibold tracking-label uppercase whitespace-nowrap text-fg-muted @max-reflow/song-select-body:hidden`}>{t("rhythm.songs.bpmLabel")}</Text>
                              <Text class={`text-display-md @max-reflow/song-select-body:text-base leading-flat font-bold tabular-nums whitespace-nowrap`}>{s().bpm}</Text>
                            </View>
                            <View class={`flex-col items-start gap-0 @Layout.text @max-reflow/song-select-body:@Layout.pane @max-reflow/song-select-body:flex-row @max-reflow/song-select-body:items-baseline @max-reflow/song-select-body:gap-1 ${packClass("Plate", "frame", "tight")}`}>
                              <Text class={`text-xs font-semibold tracking-label uppercase whitespace-nowrap text-fg-muted @max-reflow/song-select-body:hidden`}>{t("rhythm.songs.lengthLabel")}</Text>
                              <Text class={`text-display-md @max-reflow/song-select-body:text-base leading-flat font-bold tabular-nums whitespace-nowrap`}>{s().length}</Text>
                            </View>
                            <Button variant={s().id === props.previewing ? "primary" : "neutral"}
                              label={s().id === props.previewing ? t("rhythm.songs.previewing") : t("rhythm.songs.preview")}
                              pressed={s().id === props.previewing}
                              disabled={s().locked}
                              onPress={(e) => props.onPreview?.(e, s().id)}
                              onAction={{ details: (e) => props.onPreview?.(e, s().id) }}
                              class="min-w-action max-w-full @max-reflow/song-select-body:@Layout.text flex-row flex-wrap items-center justify-center gap-1 disabled:opacity-dim"
                            >
                              <Text class={`@Layout.content pointer-coarse:hidden text-title leading-none`} glyph="details" />
                              <Show when={s().id === props.previewing}>
                                <View class={` flex-row items-end gap-0.5 h-icon-xxs @max-reflow/song-select-body:hidden`}>
                                  <View class={`w-indicator h-3/5 bg-current animate-pulse`} />
                                  <View class={`w-indicator h-full bg-current animate-pulse`} />
                                  <View class={`w-indicator h-2/5 bg-current animate-pulse`} />
                                </View>
                              </Show>
                              <Text class={`@Layout.content text-caption font-bold tracking-label uppercase whitespace-nowrap`}>
                                {s().id === props.previewing ? t("rhythm.songs.previewing") : t("rhythm.songs.preview")}
                              </Text>
                            </Button>
                          </View>
                        </View>
                      </View>
                    </View>
                  </Show>
                )}
              </For>
            </View>
          </Show>
          }>
            <View role="alert" class={`flex-col items-center justify-center @Layout.viewport`}>
              <ErrorState body={t("rhythm.songs.error")} retryLabel={t("rhythm.songs.retry")} {...(props.onRetry ? { onRetry: props.onRetry } : {})} />
            </View>
          </Show>
        }>
          <View role="status" class={`flex-col items-center justify-center @Layout.viewport`}>
            <View class={`flex-col items-center gap-1 ${packClass("Plate", "frame")}`}>
              <Spinner name={t("rhythm.songs.loading")} />
              <Text class={`text-base text-center`}>{t("rhythm.songs.loading")}</Text>
            </View>
          </View>
        </Show>
      </View>
  );
}

export const fixtures: Record<string, Partial<RhythmSongSelectProps>> = {
  default: {"title":"","selected":"skyline","previewing":"","status":"","songs":[{"id":"skyline","title":"Skyline Drive","artist":"Neon Harbor","bpm":"128","length":"2:14","jacket":0,"locked":false,"fresh":false,"cleared":true},{"id":"ember","title":"Ember Waltz","artist":"Lumen & Vale","bpm":"96","length":"3:02","jacket":0,"locked":false,"fresh":true,"cleared":false},{"id":"static","title":"Static Bloom","artist":"Kiri","bpm":"174","length":"1:58","jacket":0,"locked":false,"fresh":false,"cleared":false},{"id":"vault","title":"Vault of Echoes","artist":"Orchid Unit","bpm":"90–180","length":"2:47","jacket":0,"locked":true,"fresh":false,"cleared":false}]},
  selected: {"title":"","selected":"ember","previewing":"ember","status":"","songs":[{"id":"skyline","title":"Skyline Drive","artist":"Neon Harbor","bpm":"128","length":"2:14","jacket":0,"locked":false,"fresh":false,"cleared":true},{"id":"ember","title":"Ember Waltz","artist":"Lumen & Vale","bpm":"96","length":"3:02","jacket":0,"locked":false,"fresh":true,"cleared":false},{"id":"static","title":"Static Bloom","artist":"Kiri","bpm":"174","length":"1:58","jacket":0,"locked":false,"fresh":false,"cleared":false}]},
  disabled: {"title":"","selected":"vault","previewing":"","status":"","songs":[{"id":"skyline","title":"Skyline Drive","artist":"Neon Harbor","bpm":"128","length":"2:14","jacket":0,"locked":false,"fresh":false,"cleared":true},{"id":"vault","title":"Vault of Echoes","artist":"Orchid Unit","bpm":"90–180","length":"2:47","jacket":0,"locked":true,"fresh":false,"cleared":false}]},
  empty: {"title":"","selected":"","previewing":"","status":"","songs":[]},
  loading: {"title":"","selected":"","previewing":"","status":"loading","songs":[]},
  error: {"title":"","selected":"","previewing":"","status":"error","songs":[]},
  overflow: {"title":"Extended Festival Collection · Volume Twelve · Encore Edition","selected":"s7","previewing":"s2","status":"","songs":[{"id":"s1","title":"Skyline Drive","artist":"Neon Harbor","bpm":"128","length":"2:14","jacket":0,"locked":false,"fresh":false,"cleared":true},{"id":"s2","title":"Ember Waltz","artist":"Lumen & Vale","bpm":"96","length":"3:02","jacket":0,"locked":false,"fresh":true,"cleared":false},{"id":"s3","title":"Static Bloom","artist":"Kiri","bpm":"174","length":"1:58","jacket":0,"locked":false,"fresh":false,"cleared":true},{"id":"s4","title":"Vault of Echoes","artist":"Orchid Unit","bpm":"90–180","length":"2:47","jacket":0,"locked":true,"fresh":false,"cleared":false},{"id":"s5","title":"Paper Lanterns","artist":"Mira Okonkwo-Lindqvist","bpm":"112","length":"2:31","jacket":0,"locked":false,"fresh":false,"cleared":false},{"id":"s6","title":"Glasswing","artist":"Teleport Choir","bpm":"200","length":"2:05","jacket":0,"locked":false,"fresh":true,"cleared":false},{"id":"s7","title":"The Unbearably Long Extended Twelve-Minute Midnight Orchestral Remix of a Song","artist":"The Philharmonic Synthesizer Ensemble of the Northern Coast featuring Everyone","bpm":"60–240","length":"12:48","jacket":0,"locked":false,"fresh":true,"cleared":true},{"id":"s8","title":"Rust Belt","artist":"Hollow Pines","bpm":"140","length":"2:22","jacket":0,"locked":true,"fresh":false,"cleared":false},{"id":"s9","title":"Moth Light","artist":"Sela","bpm":"88","length":"3:40","jacket":0,"locked":false,"fresh":false,"cleared":true},{"id":"s10","title":"Overclock","artist":"Byte Parade","bpm":"185","length":"1:49","jacket":0,"locked":false,"fresh":false,"cleared":false},{"id":"s11","title":"Tidewater","artist":"Juniper","bpm":"104","length":"2:58","jacket":0,"locked":false,"fresh":false,"cleared":false},{"id":"s12","title":"Last Train","artist":"Neon Harbor","bpm":"150","length":"2:36","jacket":0,"locked":true,"fresh":false,"cleared":false}]},
};
