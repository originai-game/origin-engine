import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import "./meta.en.strings.ts";

export interface NewsEntry {
  /** The article's key, reported with choose and open and matched against selected. */
  id: string;
  /** Its headline: large on the featured plate, clamped to two lines on a row. */
  title: string;
  /** When it was posted, as the game words it (16 Nov 2026). */
  date: string;
  /** Game-formatted kind (Patch notes, Event). */
  kind: string;
  /** An atlas icon standing in for the picture (event, sale, megaphone); empty uses the megaphone. */
  icon?: string;
  /** A line under the title as the game words it; empty hides it. */
  summary: string;
  /** Plain multiline text, never HTML; shown while the article is open. */
  body: string;
  /** A loaded texture handle (og.load.texture) filling the article's art, or 0 for the icon. */
  image: Texture | 0;
  /** Not read yet: an unread diamond on its row (the featured plate shows none). */
  unread: boolean;
  /** Pinned by the game: a star before the featured plate's kicker (a row shows none). */
  pinned: boolean;
  /** The article's action (Play the event, Open the shop): while it is open, the keyed primary action on the foot band (the details action); empty hides it. */
  actionLabel: string;
}

export interface NewsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses News and updates. */
  title?: string;
  /** Articles in the game's order; the first is the featured plate, the rest rows. Empty says No updates yet. Default []. */
  entries?: ReadonlyArray<NewsEntry>;
  /** Open article id, game-owned: its body shows. A press reports choose with that key; the game may clear it to close. Empty or omitted is none open. */
  selected?: string;
  /** Loading articles: a spinner stands in and no article actions are present. Default false. */
  loading?: boolean;
  /** Disable article presses and actions. Default false. */
  disabled?: boolean;
  /** Failure explanation, shown with Retry in place of the articles; empty or omitted is no error. */
  error?: string;
  /** Fires when the player presses the featured plate or an article's row (not while disabled); key is the article's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses the open article's action, or uses the details action; key is the article's id. */
  onOpen?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error: the event only. */
  onRetry?: (e: UiEvent) => void;
}

/**
 * The game's news for the player: articles with their kind, date and summary,
 * the first as a banner, one opened to read with its action.
 * A news window: the first article as a featured plate, its picture (or a
 * large emblem over a radial light) fading into the plate, its kind and
 * date as a kicker, its title and summary, and a page pip for each article
 * with the open one lit; beside it the others as rows, each with a small
 * socket for its picture, the kind and date kicker, the title and an
 * unread diamond. In a narrow window the rows move under the plate. The
 * open article's words unfold in a well under the plate with its keyed
 * action (the details action, X or pad Y). The game owns the articles.
 *
 * Also known as: news feed, announcements, patch notes, message of the day, event banner, updates.
 */
export function News(props: NewsProps) {
  const entries = () => props.entries ?? [];
  const title = () => props.title || t("meta.news.title");
  const picture = (e: NewsEntry, size: string) => (
    <Show when={e.image} fallback={<Icon class={`${size} ${packClass("News", "emblem")}`} name={e.icon || "megaphone"} />}>
      <Image class="absolute inset-0 size-full object-cover" src={e.image} />
    </Show>
  );
  const open = () => entries().find((e) => e.id === props.selected);
  const lit = () => Math.max(0, entries().findIndex((e) => e.id === props.selected));
  const act = (e: UiEvent) => { const a = open(); if (a && a.actionLabel && !(props.disabled ?? false)) props.onOpen?.(e, a.id); };
  const kicker = (e: NewsEntry) => [e.kind, e.date].filter((w) => w).join(" · ");
  return (
    <Panel
      class={`@container/news-body @Layout.fill w-full ${props.class ?? ""}`}
      icon="megaphone"
      title={title()}
      busy={props.loading ?? false}
      footer={entries().length && !(props.loading ?? false) && !props.error ? () => (
        <View class="flex-row flex-wrap items-center gap-3 w-full">
          <HintBar class="ms-auto" hints={[{ action: "confirm", label: t("meta.news.read") }]} />
          <Show when={open()?.actionLabel}>
            <Button variant="primary" action="details" disabled={props.disabled ?? false} onPress={act}>
              <Text class="whitespace-normal">{open()?.actionLabel}</Text>
            </Button>
          </Show>
        </View>
      ) : undefined}
    >
      <Show when={!(props.loading ?? false)} fallback={<View class="@Layout.fill items-center justify-center" role="status"><Spinner size="lg" name={t("meta.loading")} /></View>}>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={entries()[0]} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState title={t("meta.news.empty")} icon="megaphone" /></View>}>
            {(hero) => (
              <View class="@Layout.fill flex-row @max-xxl/news-body:flex-col w-full min-h-0 gap-lg" onAction={{ details: act }}>
                <Scroll class="@Layout.fill min-w-0 mask-scroll-y" contentClass="w-full gap-md p-xs min-h-full">
                  <View
                    class={`relative @Layout.fill shrink-0 w-full flex-col overflow-hidden ${packClass("News", "hero")}`}
                    role="button"
                    tabIndex={0}
                    selected={hero().id === props.selected}
                    expanded={hero().id === props.selected}
                    disabled={props.disabled ?? false}
                    label={hero().title}
                    onPress={(e) => props.onChoose?.(e, hero().id)}
                  >
                    <View class="relative @Layout.fill w-full min-h-3xl items-center justify-center overflow-hidden">
                      <View class={`absolute inset-0 ${packClass("News", "hero-light")}`} />
                      {picture(hero(), "size-5xl @max-xxl/news-body:size-3xl")}
                      <View class={`absolute inset-0 ${packClass("News", "hero-shade")}`} />
                    </View>
                    <View class={`relative @Layout.content w-full items-start gap-y-2 px-lg pb-lg ${packClass("News", "hero-foot")}`}>
                      <View class="flex-row items-center gap-x-2 max-w-full">
                        <Show when={hero().pinned}><Icon class={`@Layout.content size-icon-sm ${packClass("News", "pin")}`} name="star" label={t("meta.news.pinned")} /></Show>
                        <Text class={`@Layout.text truncate ${packClass("News", "kicker")}`}>{kicker(hero())}</Text>
                      </View>
                      <Text class={`max-w-pane-md text-start ${packClass("News", "hero-title")}`}>{hero().title}</Text>
                      <Show when={hero().summary}><Text class={`max-w-pane-sm text-start ${packClass("News", "hero-summary")}`}>{hero().summary}</Text></Show>
                      <Show when={entries().length > 1}>
                        <View class="flex-row items-center gap-x-1.5 w-full pt-xs" aria-hidden="true">
                          <For each={entries()}>
                            {(_e, i) => <View class={`@Layout.fill h-dot ${packClass("News", "pip", i() === lit() ? "on" : undefined)}`} />}
                          </For>
                        </View>
                      </Show>
                    </View>
                  </View>
                  <Show when={open()}>
                    {(a) => (
                      <View class={`w-full gap-y-3 p-lg ${packClass("News", "article")}`} label={a().title} cue="pop" cueKey={a().id}>
                        <Show when={a().id !== hero().id}>
                          <Text class={packClass("News", "kicker")}>{kicker(a())}</Text>
                          <Text class={packClass("News", "article-title")}>{a().title}</Text>
                          <View class={`w-full ${packClass("News", "rule")}`} />
                        </Show>
                        <Text class={packClass("News", "body")}>{a().body}</Text>
                      </View>
                    )}
                  </Show>
                </Scroll>
                <Show when={entries().length > 1}>
                  <Scroll class="@Layout.content w-pane-sm @max-xxl/news-body:w-full @max-xxl/news-body:@Layout.fill mask-scroll-y" contentClass={`w-full gap-y-1 p-xs ${packClass("List", "cascade")}`} role="list" label={title()}>
                    <For each={entries().slice(1)} key={(e) => e.id}>
                      {(e) => (
                        <View
                          class={`flex-row items-center gap-x-3 w-full min-h-row ${packClass("News", "row")} ${packClass("News", "row", e().id === props.selected ? "selected" : undefined)} ${packClass("List", "item")}`}
                          role="listitem"
                          tabIndex={0}
                          selected={e().id === props.selected}
                          expanded={e().id === props.selected}
                          disabled={props.disabled ?? false}
                          label={e().unread ? `${e().title}, ${t("meta.news.unread")}` : e().title}
                          onPress={(ev) => props.onChoose?.(ev, e().id)}
                        >
                          <View class={`@Layout.content relative size-slot items-center justify-center overflow-hidden ${packClass("News", "socket")}`}>
                            {picture(e(), "size-icon-art")}
                          </View>
                          <View class="@Layout.fill min-w-0 items-start gap-y-1.5">
                            <Text class={`w-full truncate ${packClass("News", "kicker")}`}>{kicker(e())}</Text>
                            <Text class={`w-full line-clamp-2 text-start ${packClass("News", "entry-title")}`}>{e().title}</Text>
                          </View>
                          <View class={`@Layout.content size-dot-lg ${packClass("News", "unread", e().unread ? "on" : undefined)}`} label={e().unread ? t("meta.news.unread") : undefined} />
                        </View>
                      )}
                    </For>
                  </Scroll>
                </Show>
              </View>
            )}
          </Show>
        </Show>
      </Show>
    </Panel>
  );
}

const articles: ReadonlyArray<NewsEntry> = [
  { id: "patch", title: "Expedition 1.4: The Northern Coast", date: "16 Nov 2026", kind: "Update", icon: "map", summary: "New destinations, a frozen raid and controller improvements.", body: "New destinations\nExplore the northern coast with your party.\n\nAccessibility\nController navigation now remembers the last focused item.\n\nBalance\nHeavy weapons recover faster after a missed attack.", image: 0, unread: true, pinned: true, actionLabel: "Set sail" },
  { id: "event", title: "Double rewards weekend", date: "20–22 Nov", kind: "Event", icon: "event", summary: "Earn double expedition rewards all weekend.", body: "All expedition rewards are doubled during the event.", image: 0, unread: true, pinned: false, actionLabel: "Play now" },
  { id: "sale", title: "Ember bundle: 30% off", date: "18 Nov", kind: "Shop", icon: "sale", summary: "The Founder Bundle returns for one week.", body: "Three exclusive items and 500 bonus gems.", image: 0, unread: false, pinned: false, actionLabel: "Open the shop" },
  { id: "dev", title: "Developer diary: building the Abbey", date: "10 Nov", kind: "Community", icon: "book", summary: "How the Abbey raid came together.", body: "A look at the art and design behind the raid.", image: 0, unread: false, pinned: false, actionLabel: "" },
];

export const fixtures: Record<string, Partial<NewsProps>> = {
  default: { selected: "", entries: articles },
  open: { selected: "patch", entries: articles },
  empty: {},
  loading: { loading: true },
  error: { error: "Updates are temporarily unavailable. Try again when connected." },
  overflow: { selected: "long", entries: [{ id: "long", title: "The northern expedition and the return of the Watcher of the Ninefold Gate", date: "16 November 2026 · 09:00 UTC", kind: "Community event and balance notes", icon: "castle", summary: "An announcement with a long title and detailed changes that remain readable at phone widths.", body: "Expedition changes\nThe new route includes additional checkpoints and improved navigation markers.\n\nEquipment changes\nLong equipment descriptions wrap instead of hiding important information.", image: 0, unread: true, pinned: true, actionLabel: "Read the complete expedition update" }, ...articles.slice(1)] },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Open" } as const;
