import type { Texture } from "@origingame/engine";
import { Icon, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { MenuEntry, MenuList } from "../controls/menu-list";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./main-menu.en.strings.ts";

export interface MainMenuScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** A save exists: Continue shows and takes the focus. */
  canContinue?: boolean;
  /** Under Continue: where the last save stands (chapter, time played). */
  saveLine: string;
  /** The build's version, shown small in the corner. */
  version: string;
  /** A line for the news card (empty: no card). */
  news: string;
  /** The key art's texture behind the menu (og.load.texture; 0: the pack's designed backdrop, Screen.backdrop). The screen sits over a picture, so it resolves in the dark scheme in both: its veils darken the art instead of washing it pale. */
  keyArt: Texture | 0;
  /** The game's logo texture (og.load.texture; 0: the name set as a wordmark). */
  logo: Texture | 0;
  /** The game's name, set as a wordmark where there is no logo (empty: the logo slot's placeholder). */
  name: string;
  /** Content the caller supplies (was the background snippet). */
  background?: (() => JSX.Element) | undefined;
  /** Content the caller supplies (was the extra snippet). */
  extra?: (() => JSX.Element) | undefined;
  /** The continue event, with the row's key where it comes from a row. */
  onContinue?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The credits event, with the row's key where it comes from a row. */
  onCredits?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The modes event, with the row's key where it comes from a row. */
  onModes?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The newGame event, with the row's key where it comes from a row. */
  onNewGame?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The news event, with the row's key where it comes from a row. */
  onNews?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The quit event, with the row's key where it comes from a row. */
  onQuit?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The settings event, with the row's key where it comes from a row. */
  onSettings?: ((e: UiEvent, key?: string) => void) | undefined;
}

/**
 * The main menu over the key art: the logo or the name as a wordmark,
 * Continue with the last save's line when a save exists, New game, Modes,
 * Settings, Credits and Quit, each drawn only when the game passes its
 * handler, a news card (pressable with onNews) and the version. It resolves in
 * the dark scheme in both schemes.
 */
export function MainMenuScreen(props: MainMenuScreenProps) {
  return (
    <ScreenStage
      screen="main-menu"
      scheme="dark"
      keyArt={props.keyArt}
      background={props.background}
      veil="side"
      class={props.class}
      stageClass="@container/main-menu-stage"
      mainClass="@container/main-menu-body justify-center gap-xxl transition duration-pulse ease-out starting:opacity-0 starting:-translate-x-xl phone-portrait:starting:translate-x-0 phone-portrait:starting:translate-y-xl phone-landscape:gap-3"
      aside={
        props.news !== ""
          ? () => (
              <View
                role={props.onNews ? "button" : "region"}
                tabIndex={props.onNews ? 0 : -1}
                label={t("screen.main-menu.newsEyebrow")}
                description={props.news}
                class={`flex-row items-center justify-between text-start gap-md w-pane-sm max-w-full transition duration-control ${packClass("Plate", "frame")} ${props.onNews ? "hover:bg-surface-hover active:scale-press focus-visible:@Focus.ring" : ""}`}
                onPress={props.onNews ? (e) => props.onNews?.(e) : undefined}
              >
                <View class="gap-y-1 @Layout.viewport">
                  <Text class="text-xs font-bold tracking-kicker uppercase text-hud-accent-ink">
                    {t("screen.main-menu.newsEyebrow")}
                  </Text>
                  <Text class="text-base leading-snug font-semibold text-fg line-clamp-2">
                    {props.news}
                  </Text>
                </View>
                <Show when={props.onNews}>
                  <Icon class="size-icon text-fg-muted @Layout.content rtl:-scale-x-100 rtl:scale-y-100" name="chevronRight" />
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
        <Text
          class={`self-start max-w-full ${packClass("Title", "wordmark")} @max-md/main-menu-body:self-center @max-md/main-menu-body:text-center @max-md/main-menu-body:text-display-xl phone-landscape:text-display-lg`}
        >
          {props.name}
        </Text>
      </Show>
      <MenuList label={t("screen.main-menu.title")} class="w-full">
        <Show when={props.canContinue && props.onContinue}>
          <MenuEntry id="continue" label={t("screen.main-menu.continue")} line={props.saveLine} onPress={(e) => props.onContinue?.(e)} autofocus />
        </Show>
        <Show when={props.onNewGame}>
          <MenuEntry id="newGame" label={t("screen.main-menu.newGame")} onPress={(e) => props.onNewGame?.(e)} autofocus={!props.canContinue} />
        </Show>
        <Show when={props.onModes}>
          <MenuEntry id="modes" label={t("screen.main-menu.modes")} onPress={(e) => props.onModes?.(e)} />
        </Show>
        <Show when={props.onSettings}>
          <MenuEntry id="settings" label={t("screen.main-menu.settings")} onPress={(e) => props.onSettings?.(e)} />
        </Show>
        <Show when={(props.onNewGame || props.onModes || props.onSettings || (props.canContinue && props.onContinue)) && (props.onCredits || props.onQuit)}>
          <View class="mt-4 phone-landscape:mt-1" />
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
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<MainMenuScreenProps>> = {
  default: {"canContinue":true,"keyArt":0,"logo":0,"name":"Lantern Coast","news":"Season 2 is live","saveLine":"Chapter 3 · 4h 12m","version":"1.0.0","onContinue":press,"onNewGame":press,"onModes":press,"onSettings":press,"onCredits":press,"onNews":press,"onQuit":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Select"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"main-menu","layer":"menu","focus":"MenuMenu/Entries/Continue","under":"none","input":"menu","pause":false,"capture":true,"remember":true,"back":"none"} as const;
