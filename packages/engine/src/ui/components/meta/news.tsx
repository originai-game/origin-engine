import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import "./meta.en.strings.ts";

export interface NewsEntry {
  /** The article's key, reported with choose and open and matched against selected. */
  id: string;
  /** Its headline: huge on the hero banner, clamped to two lines on a card. */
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
  /** Not read yet: an unread light on its card (the hero banner shows none). */
  unread: boolean;
  /** Pinned by the game: a star beside the hero banner's kind (a card shows none). */
  pinned: boolean;
  /** The article's action (Play the event, Open the shop), a button under its body while it is open; empty hides it. */
  actionLabel: string;
}

export interface NewsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses News and updates. */
  title?: string;
  /** Articles in the game's order; the first is the hero banner. Empty says No updates yet. Default []. */
  entries?: ReadonlyArray<NewsEntry>;
  /** Open article id, game-owned: its body shows. A press reports choose with that key; the game may clear it to close. Empty or omitted is none open. */
  selected?: string;
  /** Loading articles: a spinner stands in and no article actions are present. Default false. */
  loading?: boolean;
  /** Disable article presses and actions. Default false. */
  disabled?: boolean;
  /** Failure explanation, shown with Retry in place of the articles; empty or omitted is no error. */
  error?: string;
  /** Fires when the player presses the hero banner or an article card (not while disabled); key is the article's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses the open article's action button; key is the article's id. */
  onOpen?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error; no key. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * The game's news for the player: articles with their kind, date and summary,
 * the first as a banner, one opened to read with its action.
 * A news hub: the first article as a hero banner (its picture or a large
 * emblem over a radial light, its kind on a ribbon, its title huge in the
 * display face over a shade), and beside it the others as a column of
 * article cards entering in turn, each with its picture, kind, date, an
 * unread light and its title; in a narrow container the column moves under
 * the banner. The open article's body and gold action unfold under the
 * banner. The game owns the articles.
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
  return (
    <View class={`@container/news-body @Layout.fill w-full gap-md ${packClass("News", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={title()} busy={props.loading ?? false}>
      <View class={`flex-row items-center w-full gap-md pb-sm ${packClass("News", "header")}`}>
        <Icon class="size-icon-xxl" name="megaphone" />
        <Text class={packClass("News", "title")}>{title()}</Text>
      </View>
      <Show when={!(props.loading ?? false)} fallback={<View class="@Layout.fill items-center justify-center" role="status"><Spinner size="lg" name={t("meta.loading")} /></View>}>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={entries()[0]} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState title={t("meta.news.empty")} icon="megaphone" /></View>}>
            {(hero) => (
              <View class="@Layout.fill flex-row @max-md/news-body:flex-col w-full min-h-0 gap-lg">
                <Scroll class="@Layout.fill min-w-0 mask-scroll-y" contentClass="gap-lg p-xs min-h-full">
                  <Button
                    variant="ghost"
                    class={`relative @Layout.fill w-full p-0 flex-col items-stretch overflow-hidden ${packClass("News", "hero")}`}
                    expanded={hero().id === props.selected}
                    disabled={props.disabled ?? false}
                    label={hero().title}
                    onPress={(e) => props.onChoose?.(e, hero().id)}
                  >
                    <View class="relative @Layout.fill w-full min-h-pane-sm @max-md/news-body:min-h-7xl justify-end normal-case tracking-normal">
                      <View class={`absolute inset-0 ${packClass("News", "hero-light")}`} />
                      <View class="absolute inset-y-0 end-0 w-1/2 items-center justify-center @max-md/news-body:w-full">{picture(hero(), "size-5xl @max-md/news-body:size-3xl")}</View>
                      <View class={`absolute inset-0 ${packClass("News", "hero-shade")}`} />
                      <View class="relative w-full items-start gap-sm p-xl @max-md/news-body:p-md">
                        <View class="flex-row items-center gap-sm">
                          <View class={`px-md py-xxs ${packClass("News", "kind", "hero")}`}><Text class="whitespace-nowrap">{hero().kind}</Text></View>
                          <Show when={hero().pinned}><Icon class={`size-icon-lg ${packClass("News", "pin")}`} name="star" label={t("meta.news.pinned")} /></Show>
                          <Text class={packClass("News", "date")}>{hero().date}</Text>
                        </View>
                        <Text class={`max-w-pane-md text-start ${packClass("News", "hero-title")}`}>{hero().title}</Text>
                        <Show when={hero().summary}><Text class={`max-w-pane-sm text-start ${packClass("News", "hero-summary")}`}>{hero().summary}</Text></Show>
                      </View>
                    </View>
                  </Button>
                  <Show when={open()}>
                    {(a) => (
                      <View class={`w-full gap-md p-lg ${packClass("News", "article")}`} label={a().title} cue="pop" cueKey={a().id}>
                        <Text class={packClass("News", "article-title")}>{a().title}</Text>
                        <Text class={packClass("News", "body")}>{a().body}</Text>
                        <Show when={a().actionLabel}>
                          <Button variant="primary" size="lg" class="self-start" disabled={props.disabled ?? false} onPress={(e) => props.onOpen?.(e, a().id)}>
                            <Text class="whitespace-normal">{a().actionLabel}</Text>
                          </Button>
                        </Show>
                      </View>
                    )}
                  </Show>
                </Scroll>
                <Show when={entries().length > 1}>
                  <Scroll class="@Layout.content w-pane-sm @max-md/news-body:w-full @max-md/news-body:h-6xl mask-scroll-y" contentClass={`gap-md p-xs min-h-full ${packClass("List", "cascade")}`} role="list" label={title()}>
                    <For each={entries().slice(1)} key={(e) => e.id}>
                      {(e) => (
                        <View class={`@Layout.fill min-h-3xl w-full ${packClass("List", "item")}`} role="listitem">
                          <Button
                            variant="ghost"
                            class={`relative @Layout.fill w-full p-0 flex-col items-stretch overflow-hidden ${packClass("News", "card")} ${packClass("News", "card", e().id === props.selected ? "selected" : undefined)}`}
                            expanded={e().id === props.selected}
                            disabled={props.disabled ?? false}
                            label={e().unread ? `${e().title}, ${t("meta.news.unread")}` : e().title}
                            onPress={(ev) => props.onChoose?.(ev, e().id)}
                          >
                            <View class="@Layout.fill flex-row items-stretch w-full normal-case tracking-normal">
                              <View class={`@Layout.content relative w-3xl items-center justify-center overflow-hidden ${packClass("News", "card-art")}`}>
                                {picture(e(), "size-xxl")}
                                <Show when={e().unread}><View class={`absolute top-sm end-sm size-dot-lg ${packClass("News", "unread")}`} /></Show>
                              </View>
                              <View class="@Layout.fill min-w-0 items-start justify-center gap-xs p-md">
                                <View class="flex-row items-center gap-sm">
                                  <View class={`ps-sm pe-md py-xxs ${packClass("News", "kind")}`}><Text class="whitespace-nowrap">{e().kind}</Text></View>
                                  <Text class={packClass("News", "date")}>{e().date}</Text>
                                </View>
                                <Text class={`w-full line-clamp-2 text-start ${packClass("News", "entry-title")}`}>{e().title}</Text>
                                <Show when={e().summary}><Text class={`w-full line-clamp-2 text-start ${packClass("News", "summary")}`}>{e().summary}</Text></Show>
                              </View>
                            </View>
                          </Button>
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
    </View>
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
export const actions = { choose: "Open an article by stable key", open: "Take the article's action by stable key", retry: "Retry loading articles" } as const;
