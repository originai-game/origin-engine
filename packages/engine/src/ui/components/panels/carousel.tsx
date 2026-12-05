import { For, Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { IconButton } from "../../controls/icon-button";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import "./carousel.en.strings.ts";

export interface CarouselProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The pages: each { id, title, body, image }, image a texture handle (0: a placeholder crest); an empty title or body is omitted. Empty shows an empty state. */
  pages: ReadonlyArray<{ id: string; title: string; body: string; image: Texture | 0 }>;
  /** The current page, a 0-based index (its dot lit); truncated and clamped to the pages, non-finite is 0. */
  index: number;
  /** What a screen reader calls it; empty falls back to "Carousel". */
  label: string;
  /** The next arrow pressed or the `next` action: the event only, no key. The arrow is disabled with fewer than 2 pages. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** The previous arrow pressed or the `prev` action: the event only, no key. The arrow is disabled with fewer than 2 pages. */
  onPrev?: (e: UiEvent, key?: string) => void;
}

/**
 * Pages the player flips through one at a time, each a picture, title and
 * line: characters, rewards, tips or a season pass, given as `pages` and the
 * current `index`. The current page large in the middle (its art on a radial
 * glow, the title in display type, its line beneath), its neighbours set back
 * and dimmed on either side (hidden on narrow screens), big arrow plates at
 * the edges and a row of pips, the current one long and lit. Reports prev and
 * next; the game owns the index and whether it wraps.
 *
 * Also known as: slideshow, gallery, slider, showcase, pager, featured banner, image rotator.
 */
export function Carousel(props: CarouselProps) {
  const active = () => {
    const n = props.pages.length;
    if (n === 0) return -1;
    const raw = Number.isFinite(props.index) ? Math.trunc(props.index) : 0;
    return Math.min(Math.max(raw, 0), n - 1);
  };
  const page = (i: number) => (i >= 0 && i < props.pages.length ? props.pages[i] : undefined);
  const art = (p: { image: Texture | 0 }, big: boolean) => (
    <Show when={p.image} fallback={
      <View class={`relative size-full overflow-hidden items-center justify-center ${packClass("Carousel", "stage")}`}>
        <View class={`absolute inset-0 ${packClass("Carousel", "glow")} pointer-events-none`} />
        <View class={`relative ${big ? "size-3xl" : "size-xxl"} clip-hex items-center justify-center ${packClass("Carousel", "crest")}`}>
          <Icon class={`${big ? "size-icon-display" : "size-icon-art"} ${packClass("Carousel", "placeholder")}`} name="star" />
        </View>
      </View>
    }>
      <Image class={`object-cover size-full ${packClass("Carousel", "image")}`} src={p.image} />
    </Show>
  );
  const side = (i: () => number) => (
    <View class={`w-4xl h-5xl @Layout.content flex-col overflow-hidden corner-cut @max-lg/carousel-body:hidden ${packClass("Carousel", "side")}`}>
      <Show when={page(i())}>
        {(p) => (
          <>
            <View class="@Layout.fill w-full">{art(p(), false)}</View>
            <Show when={p().title}>
              <Text class={`px-md py-sm truncate ${packClass("Carousel", "side-title")}`}>{p().title}</Text>
            </Show>
          </>
        )}
      </Show>
    </View>
  );
  return (
    <View
      class={`@container/carousel-body @Layout.pane w-pane-xl max-w-full items-center gap-lg ${props.class ?? ""}`}
      role="region"
      label={props.label || t("component.carousel.name")}
      onAction={{ prev: (e) => props.onPrev?.(e), next: (e) => props.onNext?.(e) }}
    >
      <Show when={props.pages.length} fallback={<EmptyState icon="star" title={t("component.carousel.empty")} />}>
        <View class="w-full flex-row items-center justify-center gap-md">
          <IconButton size="lg" variant="neutral" icon="chevronLeft" label={t("component.carousel.prev")} disabled={props.pages.length < 2} onPress={(e) => props.onPrev?.(e)} />
          {side(() => active() - 1)}
          <For each={props.pages} key={(p) => p.id}>
            {(p, i) => (
              <Show when={i() === active()}>
                <View class={`@Layout.fill max-w-pane-md min-w-0 overflow-hidden corner-cut ${packClass("Carousel", "page")}`} cue="pop" cueKey={p().id}>
                  <View class="w-full h-6xl @max-md/carousel-body:h-5xl">{art(p(), true)}</View>
                  <View class="px-lg py-md gap-xs">
                    <Show when={p().title}>
                      <Text class={packClass("Carousel", "title")}>{p().title}</Text>
                    </Show>
                    <Show when={p().body}>
                      <Text class={packClass("Carousel", "body")}>{p().body}</Text>
                    </Show>
                  </View>
                </View>
              </Show>
            )}
          </For>
          {side(() => active() + 1)}
          <IconButton size="lg" variant="neutral" icon="chevronRight" label={t("component.carousel.next")} disabled={props.pages.length < 2} onPress={(e) => props.onNext?.(e)} />
        </View>
        <Toolbar class="flex-row items-center justify-center gap-sm" label={props.label || t("component.carousel.name")}>
          <For each={props.pages} key={(p) => p.id}>
            {(_, i) => <View class={`w-md h-line-thick rounded-capsule transition duration-control ${packClass("Carousel", "dot")}`} data-active={i() === active()} />}
          </For>
        </Toolbar>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CarouselProps>> = {
  default: {"index":1,"label":"Season pass","pages":[{"id":"a","title":"Ember Knight","body":"A blade forged in the first fire.","image":0},{"id":"b","title":"Frost Warden","body":"Holds the northern gate against the long winter. Unlocks at pass tier 20.","image":0},{"id":"c","title":"Storm Caller","body":"Lightning answers her.","image":0},{"id":"d","title":"Tide Witch","body":"The sea keeps her secrets.","image":0}]},
  empty: {"index":0,"label":"Season pass","pages":[]},
  first: {"index":0,"label":"Season pass","pages":[{"id":"a","title":"Ember Knight","body":"A blade forged in the first fire.","image":0},{"id":"b","title":"Frost Warden","body":"Holds the northern gate.","image":0}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"prev":"Previous","next":"Next"} as const;
