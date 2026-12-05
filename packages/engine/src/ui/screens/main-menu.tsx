import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Avatar } from "../components/base/avatar";
import { Art } from "../controls/art";
import { MenuEntry, MenuList } from "../controls/menu-list";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./main-menu.en.strings.ts";

export interface MainMenuPlayer {
  /** The player's name, beside the portrait and its accessible name. */
  name: string;
  /** The level as the game words it (Lv. 24), on a tag at the portrait's foot; empty or absent: none. */
  level?: string;
  /** A loaded portrait texture (og.load.texture); 0 or absent: the fallback icon. */
  avatar?: Texture | 0;
  /** Atlas icon shown when there is no portrait; default "person". */
  icon?: string;
  /** The wallet, each currency in a well under the name: keyed rows of { id, icon (atlas name), amount (preformatted), label (accessible name; default the amount) }; empty or absent: none. */
  currencies?: ReadonlyArray<{ id: string; icon: string; amount: string; label?: string }>;
}

export interface MainMenuScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** A save exists: Continue shows (when `onContinue` is given) and takes the focus; default false. */
  canContinue?: boolean;
  /** Under Continue: where the last save stands (chapter, time played). */
  saveLine: string;
  /** The build's version, shown small at the foot's trailing corner; empty: none. */
  version: string;
  /** A line for the news card (empty: no card). */
  news: string;
  /** A badge over the news card's picture (e.g. "LIVE", "PATCH 2.0"); empty or absent: none. */
  newsBadge?: string | undefined;
  /** Thumbnail texture for the news card (og.load.texture); 0 or absent: `newsIcon`. */
  newsImage?: Texture | 0 | undefined;
  /** Atlas icon in the news thumbnail when there is no `newsImage`; default "star". */
  newsIcon?: string | undefined;
  /** Count of news carousel dots, a count; default 3; 1 or fewer: no dots. */
  newsSlides?: number | undefined;
  /** The lit dot, a 0-based index clamped to the dots; default 0. */
  newsIndex?: number | undefined;
  /** The player plate at the top end (framed portrait, name, level, currencies); absent: none. */
  player?: MainMenuPlayer | undefined;
  /** What the menu stands on: the key art's texture (og.load.texture), 0 for the pack's designed backdrop (Screen.backdrop), or "scene" for the running scene. */
  keyArt: Texture | 0 | "scene";
  /** The game's logo texture (og.load.texture; 0: the name set as a wordmark). */
  logo: Texture | 0;
  /** The game's name, set as a wordmark where there is no logo (empty: the logo slot's placeholder). */
  name: string;
  /** A line under the wordmark, set between the rule's diamonds (Chronicles of the Sunken Reach); empty or absent: the rule alone. */
  tagline?: string | undefined;
  /** Content drawn over the key art, behind the menu; absent: none. */
  background?: (() => JSX.Element) | undefined;
  /** Content at the end of the menu list, after Quit; absent: none. */
  extra?: (() => JSX.Element) | undefined;
  /** Fires on Continue. Continue shows only with this and `canContinue`. */
  onContinue?: ((e: UiEvent) => void) | undefined;
  /** Fires on Credits. Absent: no Credits entry. */
  onCredits?: ((e: UiEvent) => void) | undefined;
  /** Fires on the game modes entry. Absent: no entry. */
  onModes?: ((e: UiEvent) => void) | undefined;
  /** Fires on New Game. Absent: no New Game entry. */
  onNewGame?: ((e: UiEvent) => void) | undefined;
  /** Fires on a press on the news card. Absent: the card is not pressable. */
  onNews?: ((e: UiEvent) => void) | undefined;
  /** Fires on Quit. Absent: no Quit entry. */
  onQuit?: ((e: UiEvent) => void) | undefined;
  /** Fires on Settings. Absent: no Settings entry. */
  onSettings?: ((e: UiEvent) => void) | undefined;
}

/**
 * The hub where the player continues, starts a new game, opens modes,
 * settings or credits, or quits: given the save line, news, player identity
 * and which entries exist.
 * The main menu: the game's name or logo over one list of entries, the
 * first (Continue with its save's line, else New Game) holding the focus.
 * Every entry is a line of the pack's menu type under one gliding cursor:
 * none is a button. Optional player plate at the top end (framed portrait,
 * level, currencies in wells) and a news plate at the bottom end. An entry shows
 * only when its handler is given.
 *
 * Also known as: start menu, home screen, front end menu, lobby menu, game menu, landing menu.
 */
export function MainMenuScreen(props: MainMenuScreenProps) {
  const heroIsContinue = () => Boolean(props.canContinue && props.onContinue);
  const heroIsNewGame = () => !heroIsContinue() && Boolean(props.onNewGame);
  const slideCount = () => Math.max(0, props.newsSlides ?? 3);
  const activeSlide = () => Math.max(0, Math.min(slideCount() - 1, props.newsIndex ?? 0));

  return (
    <ScreenStage
      screen="main-menu"
      measure="lg"
      keyArt={props.keyArt}
      background={props.background}
      veil="side"
      class={props.class}
      stageClass="@container/main-menu-stage"
      mainClass="@container/main-menu-body justify-center-safe gap-md phone-landscape:justify-start phone-landscape:gap-sm transition duration-90 ease-out starting:opacity-0 starting:-translate-x-sm phone-portrait:starting:translate-x-0 phone-portrait:starting:translate-y-sm"
      header={
        props.player
          ? () => (
              <View class="flex-row items-center justify-end w-full gap-sm">
                <View class="items-end gap-xs @Layout.content">
                  <Text class={`whitespace-nowrap ${packClass("MainMenu", "name")}`}>{props.player!.name}</Text>
                  <Show when={(props.player!.currencies ?? []).length > 0}>
                    <View class="flex-row items-center gap-xs">
                      <For each={props.player!.currencies ?? []} key={(c) => c.id}>
                        {(c) => (
                          <View class={`flex-row items-center ${packClass("MainMenu", "wallet")}`} label={c().label ?? c().amount}>
                            <Icon class="size-icon-sm" name={c().icon} />
                            <Text class={`whitespace-nowrap ${packClass("MainMenu", "amount")}`}>{c().amount}</Text>
                          </View>
                        )}
                      </For>
                    </View>
                  </Show>
                </View>
                <View class="relative @Layout.content items-center">
                  <Avatar
                    class="w-xl"
                    frame="gold"
                    showName={false}
                    name={props.player!.name}
                    portrait={props.player!.avatar ?? 0}
                    {...(props.player!.icon ? { icon: props.player!.icon } : {})}
                  />
                  <Show when={props.player!.level}>
                    <Text class={`absolute -bottom-xs whitespace-nowrap ${packClass("MainMenu", "level")}`}>{props.player!.level}</Text>
                  </Show>
                </View>
              </View>
            )
          : undefined
      }
      aside={
        props.news !== ""
          ? () => (
              <View
                role={props.onNews ? "button" : "region"}
                tabIndex={props.onNews ? 0 : -1}
                label={t("screen.main-menu.newsEyebrow")}
                description={props.news}
                class={`flex-col text-start w-pane-sm max-w-full overflow-hidden ${packClass("MainMenu", "news")}`}
                onPress={props.onNews ? (e) => props.onNews?.(e) : undefined}
              >
                <View class={`relative h-3xl w-full items-center justify-center overflow-hidden ${packClass("MainMenu", "news-art")}`}>
                  <Show
                    when={(props.newsImage ?? 0) !== 0}
                    fallback={<Icon class={`size-icon-xl ${packClass("MainMenu", "news-icon")}`} name={props.newsIcon || "star"} />}
                  >
                    <Image class="absolute inset-0 size-full object-cover" src={props.newsImage} />
                  </Show>
                  <View class={`absolute inset-0 ${packClass("MainMenu", "news-shade")}`} />
                  <Show when={props.newsBadge}>
                    <View class={`absolute top-sm start-sm flex-row items-center ${packClass("MainMenu", "news-badge")}`}>
                      <Text class="whitespace-nowrap">{props.newsBadge}</Text>
                    </View>
                  </Show>
                </View>
                <View class="flex-col gap-xs px-md pb-md pt-xs w-full">
                  <View class="flex-row items-center gap-sm w-full">
                    <Text class="@Layout.viewport truncate @Type.kicker">{t("screen.main-menu.newsEyebrow")}</Text>
                    <Show when={props.onNews}>
                      <Icon class={`size-icon-sm @Layout.content rtl:-scale-x-100 rtl:scale-y-100 ${packClass("MainMenu", "news-icon")}`} name="chevronRight" />
                    </Show>
                  </View>
                  <Text class={`line-clamp-2 ${packClass("MainMenu", "news-title")}`}>{props.news}</Text>
                  <Show when={slideCount() > 1}>
                    <View class="flex-row items-center gap-xs pt-xxs w-full">
                      <For each={Array.from({ length: slideCount() }, (_, i) => i)}>
                        {(i) => <View class={`@Layout.fill h-meter-thin ${packClass("MainMenu", "news-dot")}`} data-on={i() === activeSlide() || undefined} />}
                      </For>
                    </View>
                  </Show>
                </View>
              </View>
            )
          : undefined
      }
      footer={() => (
        <ScreenFooter
          hints={[{ action: "confirm", label: t("screen.common.select") }]}
          actions={
            props.version !== ""
              ? () => <Text class={`tabular-nums ${packClass("Screen", "note")}`}>{t("screen.main-menu.version", { version: props.version })}</Text>
              : undefined
          }
        />
      )}
    >
      <Show
        when={props.logo === 0 && props.name !== ""}
        fallback={
          <Art
            class="self-start w-pane-lg max-w-full aspect-12/5 h-auto object-contain @max-md/main-menu-body:self-center @max-md/main-menu-body:w-4/5 phone-landscape:w-pane-sm"
            kind="logo"
            src={props.logo}
          />
        }
      >
        <View class="self-start flex-col gap-md max-w-full @max-md/main-menu-body:self-center @max-md/main-menu-body:items-center">
          <Text
            class={`max-w-full ${packClass("Title", "wordmark")} text-display-3xl @max-md/main-menu-body:text-center @max-md/main-menu-body:text-display-xl phone-landscape:text-display-lg`}
          >
            {props.name}
          </Text>
          <View class="flex-row items-center gap-sm max-w-full phone-landscape:hidden">
            <View class={`w-4xl portrait:hidden ${packClass("Screen", "rule")}`} />
            <View class={packClass("Screen", "mark")} />
            <Show when={props.tagline}>
              <Text class={`@Layout.text truncate ${packClass("Title", "tagline")}`}>{props.tagline}</Text>
              <View class={packClass("Screen", "mark")} />
            </Show>
            <View class={`w-4xl portrait:hidden ${packClass("Screen", "rule", "end")}`} />
          </View>
        </View>
      </Show>

      <View class="flex-col w-pane-md max-w-full gap-sm">
        <MenuList label={t("screen.main-menu.title")} class="w-full">
          <Show when={heroIsContinue()}>
            <MenuEntry id="continue" label={t("screen.main-menu.continue")} line={props.saveLine} autofocus onPress={(e) => props.onContinue?.(e)} />
          </Show>
          <Show when={props.onNewGame}>
            <MenuEntry id="newGame" label={t("screen.main-menu.newGame")} autofocus={heroIsNewGame()} onPress={(e) => props.onNewGame?.(e)} />
          </Show>
          <Show when={props.onModes}>
            <MenuEntry id="modes" label={t("screen.main-menu.modes")} onPress={(e) => props.onModes?.(e)} />
          </Show>
          <Show when={props.onSettings}>
            <MenuEntry id="settings" label={t("screen.main-menu.settings")} onPress={(e) => props.onSettings?.(e)} />
          </Show>
          <Show when={(props.onNewGame || props.onModes || props.onSettings) && (props.onCredits || props.onQuit)}>
            <View class="mt-xs" />
          </Show>
          <Show when={props.onCredits}>
            <MenuEntry id="credits" label={t("screen.main-menu.credits")} onPress={(e) => props.onCredits?.(e)} minor />
          </Show>
          <Show when={props.onQuit}>
            <MenuEntry id="quit" label={t("screen.main-menu.quit")} onPress={(e) => props.onQuit?.(e)} minor danger />
          </Show>
          <Show when={props.extra}>
            <View>{props.extra?.()}</View>
          </Show>
        </MenuList>
      </View>
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<MainMenuScreenProps>> = {
  default: {
    canContinue: true,
    keyArt: 0,
    logo: 0,
    name: "Lantern Coast",
    tagline: "Chronicles of the Sunken Reach",
    news: "Season of Embers is live — claim exclusive storm relics",
    newsBadge: "LIVE",
    newsIcon: "fire",
    newsSlides: 3,
    newsIndex: 0,
    player: {
      name: "Kaelen",
      level: "Lv. 24",
      icon: "crown",
      currencies: [
        { id: "gold", icon: "coin", amount: "12,450", label: "Gold" },
        { id: "gems", icon: "gem", amount: "840", label: "Gems" },
      ],
    },
    saveLine: "Chapter 3 · 4h 12m",
    version: "1.0.0",
    onContinue: press,
    onNewGame: press,
    onModes: press,
    onSettings: press,
    onCredits: press,
    onNews: press,
    onQuit: press,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Select" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "main-menu", layer: "menu", focus: "MenuMenu/Entries/Continue", under: "none", input: "menu", pause: false, capture: true, remember: true, back: "none" } as const;
