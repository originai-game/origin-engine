import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Avatar } from "../components/base/avatar";
import { Art } from "../controls/art";
import { Badge } from "../controls/badge";
import { MenuEntry, MenuList } from "../controls/menu-list";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./main-menu.en.strings.ts";

export interface MainMenuPlayer {
  /** The player's name, beside the portrait and its accessible name. */
  name: string;
  /** The level as the game words it (Lv. 24), under the name; empty or absent: none. */
  level?: string;
  /** A loaded portrait texture (og.load.texture); 0 or absent: the fallback icon. */
  avatar?: Texture | 0;
  /** Atlas icon shown when there is no portrait; default "person". */
  icon?: string;
  /** Wallet chips, keyed rows of { id, icon (atlas name), amount (preformatted), label (accessible name; default the amount) }; empty or absent: none. */
  currencies?: ReadonlyArray<{ id: string; icon: string; amount: string; label?: string }>;
}

export interface MainMenuScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** A save exists: Continue shows (when `onContinue` is given) and takes the focus; default false. */
  canContinue?: boolean;
  /** Under Continue: where the last save stands (chapter, time played). */
  saveLine: string;
  /** The build's version, shown small in the corner. */
  version: string;
  /** A line for the news card (empty: no card). */
  news: string;
  /** Badge beside the news eyebrow (e.g. "EVENT", "PATCH 2.0"); empty or absent: none. */
  newsBadge?: string | undefined;
  /** Thumbnail texture for the news card (og.load.texture); 0 or absent: `newsIcon`. */
  newsImage?: Texture | 0 | undefined;
  /** Atlas icon in the news thumbnail when there is no `newsImage`; default "star". */
  newsIcon?: string | undefined;
  /** Count of news carousel dots, a count; default 3; 1 or fewer: no dots. */
  newsSlides?: number | undefined;
  /** The lit dot, a 0-based index clamped to the dots; default 0. */
  newsIndex?: number | undefined;
  /** The player identity strip at the top right (portrait, name, level, currencies); absent: none. */
  player?: MainMenuPlayer | undefined;
  /** What the menu stands on: the key art's texture (og.load.texture), 0 for the pack's designed backdrop (Screen.backdrop), or "scene" for the running scene. */
  keyArt: Texture | 0 | "scene";
  /** The game's logo texture (og.load.texture; 0: the name set as a wordmark). */
  logo: Texture | 0;
  /** The game's name, set as a wordmark where there is no logo (empty: the logo slot's placeholder). */
  name: string;
  /** Content drawn over the key art, behind the menu; absent: none. */
  background?: (() => JSX.Element) | undefined;
  /** Content at the end of the menu list, after Quit; absent: none. */
  extra?: (() => JSX.Element) | undefined;
  /** Fires on Continue; the key is never given. Continue shows only with this and `canContinue`. */
  onContinue?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Credits; the key is never given. Absent: no Credits entry. */
  onCredits?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on the game modes entry; the key is never given. Absent: no entry. */
  onModes?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on New Game; the key is never given. Absent: no New Game entry. */
  onNewGame?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on a press on the news card; the key is never given. Absent: the card is not pressable. */
  onNews?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Quit; the key is never given. Absent: no Quit entry. */
  onQuit?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Settings; the key is never given. Absent: no Settings entry. */
  onSettings?: ((e: UiEvent, key?: string) => void) | undefined;
}

/**
 * The hub where the player continues, starts a new game, opens modes,
 * settings or credits, or quits: given the save line, news, player identity
 * and which entries exist.
 * The main menu: the game's name or logo over one list of entries, the
 * first (Continue with its save's line, else New Game) holding the focus.
 * Every entry is a line of the pack's menu type under one gliding cursor:
 * none is a button. Optional top-right player identity strip (avatar,
 * level, currencies) and a news banner beside the list. An entry shows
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
                <View class={`flex-row flex-wrap items-center gap-md px-md py-xs ${packClass("Plate", "frame", "tight")}`}>
                  <View class="flex-row items-center gap-sm">
                    <Avatar
                      class="w-control"
                      showName={false}
                      name={props.player!.name}
                      portrait={props.player!.avatar ?? 0}
                      {...(props.player!.icon ? { icon: props.player!.icon } : {})}
                    />
                    <View class="flex-col gap-0">
                      <Text class="text-sm font-bold text-fg leading-tight whitespace-nowrap">
                        {props.player!.name}
                      </Text>
                      <Show when={props.player!.level}>
                        <Text class="text-xs font-semibold text-gold tabular-nums whitespace-nowrap">
                          {props.player!.level}
                        </Text>
                      </Show>
                    </View>
                  </View>
                  <Show when={(props.player!.currencies ?? []).length > 0}>
                    <View class="flex-row items-center gap-xs">
                      <For each={props.player!.currencies ?? []} key={(c) => c.id}>
                        {(c) => (
                          <View class={`flex-row items-center gap-xs ${packClass("Chip", "frame")}`} label={c().label ?? c().amount}>
                            <Icon class="size-icon-xs text-gold" name={c().icon} />
                            <Text class="text-xs font-bold tabular-nums text-fg whitespace-nowrap">
                              {c().amount}
                            </Text>
                          </View>
                        )}
                      </For>
                    </View>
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
                class={`flex-col text-start gap-sm p-sm w-pane-sm max-w-full transition duration-control ${packClass("Plate", "frame")} ${props.onNews ? "hover:bg-surface-hover active:scale-press focus-visible:@Focus.ring" : ""}`}
                onPress={props.onNews ? (e) => props.onNews?.(e) : undefined}
              >
                <View class="flex-row items-center gap-md w-full">
                  <View class={`relative size-xl @Layout.content rounded-card overflow-hidden items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", "epic")}`}>
                    <Show
                      when={(props.newsImage ?? 0) !== 0}
                      fallback={<Icon class="size-icon-xl text-gold" name={props.newsIcon || "star"} />}
                    >
                      <Image class="absolute inset-0 size-full object-cover" src={props.newsImage} />
                    </Show>
                  </View>
                  <View class="gap-xs @Layout.viewport">
                    <View class="flex-row flex-wrap items-center gap-xs">
                      <Text class="text-sm font-bold text-hud-accent-ink">
                        {t("screen.main-menu.newsEyebrow")}
                      </Text>
                      <Show when={props.newsBadge}>
                        <Badge tone="gold" variant="solid">
                          <Text class="whitespace-nowrap">{props.newsBadge}</Text>
                        </Badge>
                      </Show>
                    </View>
                    <Text class="text-base leading-snug font-semibold text-fg line-clamp-2">
                      {props.news}
                    </Text>
                  </View>
                  <Show when={props.onNews}>
                    <Icon class="size-icon text-fg-muted @Layout.content rtl:-scale-x-100 rtl:scale-y-100" name="chevronRight" />
                  </Show>
                </View>
                <Show when={slideCount() > 1}>
                  <View class="flex-row items-center justify-center gap-xs pt-xxs">
                    <For each={Array.from({ length: slideCount() }, (_, i) => i)}>
                      {(i) => (
                        <View
                          class={`h-dot-xs rounded-capsule transition duration-control ${
                            i() === activeSlide() ? "w-md bg-gold" : "w-dot-xs bg-border-strong"
                          }`}
                        />
                      )}
                    </For>
                  </View>
                </Show>
              </View>
            )
          : undefined
      }
      footer={() => (
        <ScreenFooter
          hints={[{ action: "confirm", label: t("screen.common.select") }]}
          meta={
            props.version !== ""
              ? () => (
                  <Text class={`tabular-nums text-caption font-semibold ${packClass("Plate", "frame", "tag")}`}>
                    {props.version}
                  </Text>
                )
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
        <View class="self-start flex-col gap-sm max-w-full @max-md/main-menu-body:self-center @max-md/main-menu-body:items-center">
          <Text
            class={`max-w-full ${packClass("Title", "wordmark")} text-display-3xl leading-none @max-md/main-menu-body:text-center @max-md/main-menu-body:text-display-xl phone-landscape:text-display-lg`}
          >
            {props.name}
          </Text>
          <View class="flex-row items-center gap-sm phone-landscape:hidden">
            <View class="size-xs rotate-45 bg-gold shadow-glow-sm shadow-gold" />
            <View class="w-5xl max-w-full h-line bg-linear-to-r from-gold to-transparent" />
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
