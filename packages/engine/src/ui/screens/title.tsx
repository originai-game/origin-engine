import type { Texture } from "@origingame/engine";
import { Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Backdrop } from "../controls/backdrop";
import { InputGlyph } from "../controls/input-glyph";
import { ScreenStage } from "../layout/screen-stage";
import "./title.en.strings.ts";

export interface TitleScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The build's version, in a chip at the foot's trailing corner; empty: none. */
  version: string;
  /** The legal line at the foot (copyright, trademarks); empty: none. */
  legal: string;
  /** What the title stands on: the key art's texture (og.load.texture), 0 for the pack's designed ground, or "scene" for the running scene. */
  keyArt: Texture | 0 | "scene";
  /** The game's logo texture (og.load.texture); 0: the name set as a wordmark. A logo hides the name. */
  logo: Texture | 0;
  /** The game's name, set as a wordmark where there is no logo (empty: the logo slot's placeholder). */
  name: string;
  /** Subtitle or tagline beneath the title lockup; empty or absent: none. */
  subtitle?: string | undefined;
  /** Crest above the title lockup: an atlas icon name in a hexagon, or a render function drawn as is; absent: none. */
  emblem?: string | (() => JSX.Element) | undefined;
  /** Content drawn over the key art and under the shading and title; absent: none. */
  background?: (() => JSX.Element) | undefined;
  /** Fires on a press anywhere on the screen or the `confirm` action; the key is never given. Absent: no press-to-start prompt. */
  onStart?: ((e: UiEvent, key?: string) => void) | undefined;
}

/**
 * The first screen of the game, where the player presses to start: given its
 * key art, logo or name, tagline, crest, legal line and version.
 * Commercial console/PC title screen: stage-safe luminous title lockup over
 * cinematic key art (maintaining high contrast across both dark and light
 * themes), optional crest/emblem + tagline lockup, pulsing press-to-start
 * prompt (a tap prompt on touch screens), and full-width corner-anchored
 * legal & version footer.
 *
 * Also known as: start screen, press start screen, attract screen, splash title, front screen, title card.
 */
export function TitleScreen(props: TitleScreenProps) {
  return (
    <ScreenStage
      stageClass="@container/title-stage"
      screen="title"
      measure="xl"
      class={props.class}
      autofocus
      onPress={(e) => props.onStart?.(e)}
      onAction={{ confirm: (e) => props.onStart?.(e) }}
      background={() => (
        <>
          <View class="absolute inset-0 transition-transform duration-orbit ease-out starting:scale-lift">
            <Backdrop art={props.keyArt} />
            <Show when={props.background}>
              <View class="absolute inset-0">{props.background?.()}</View>
            </Show>
          </View>
          <View class="absolute inset-0 bg-linear-to-b from-stage/55 via-transparent via-30% to-transparent pointer-events-none" />
          <View class="absolute inset-0 bg-linear-to-t from-stage via-scrim via-25% to-transparent to-65% pointer-events-none" />
          <View class="absolute inset-0 bg-radial from-stage/70 via-scrim/45 via-45% to-transparent to-85% pointer-events-none" />
        </>
      )}
      mainClass="@container/title-body @Layout.fill @Layout.grid grid-cols-1 grid-rows-[1fr_auto_1fr_auto] justify-items-center w-full"
      footerClass="max-w-full w-full"
      footer={() => (
        <View class="flex-row justify-between items-end w-full self-stretch gap-x-xl transition-opacity duration-90 ease-out starting:opacity-0 @max-md/title-stage:flex-col @max-md/title-stage:items-center @max-md/title-stage:gap-y-xs">
          <Show when={props.legal !== ""} fallback={<View />}>
            <Text class="@max-md/title-stage:text-center text-caption text-stage-muted text-shadow-lift">
              {props.legal}
            </Text>
          </Show>
          <Show when={props.version !== ""}>
            <View class="px-sm py-xxs rounded-control bg-stage-surface/85 border border-stage-border">
              <Text class="tabular-nums text-caption font-semibold text-stage-fg">
                {props.version}
              </Text>
            </View>
          </Show>
        </View>
      )}
    >
      <View class="row-[2] flex-col items-center gap-md max-w-full transition duration-90 ease-out starting:opacity-0 starting:translate-y-sm">
        <Show when={props.emblem !== undefined}>
          <Show
            when={typeof props.emblem === "string"}
            fallback={<View class="@Layout.content">{typeof props.emblem === "function" ? props.emblem() : null}</View>}
          >
            <View class={`size-xxl clip-hex items-center justify-center transition duration-slow ease-out starting:opacity-0 starting:scale-50 ${packClass("Title", "crest")}`}>
              <Icon class="size-lg" name={props.emblem as string} />
            </View>
          </Show>
        </Show>

        <Show
          when={props.logo === 0 && props.name !== ""}
          fallback={
            <Art
              class="w-pane-xl max-w-full aspect-12/5 h-auto object-contain transition duration-slow ease-out starting:opacity-0 starting:scale-110 @max-md/title-body:w-4/5 phone-landscape:w-pane-sm"
              kind="logo"
              src={props.logo}
            />
          }
        >
          <View class="relative flex-col items-center gap-md max-w-full">
            <View class={`absolute inset-x-0 inset-y-md pointer-events-none ${packClass("Title", "halo")}`} />
            <Text class={`relative max-w-full text-center text-stage-fg text-shadow-lift ${packClass("Title", "wordmark")} text-display-4xl leading-none transition duration-slow ease-out starting:opacity-0 starting:scale-110 @max-md/title-body:text-display-xl phone-landscape:text-display-lg`}>
              {props.name}
            </Text>
            <View class="flex-row items-center gap-sm">
              <View class="w-4xl h-line bg-linear-to-r from-transparent to-gold" />
              <View class="size-xs rotate-45 bg-gold shadow-glow-sm shadow-gold" />
              <View class="w-4xl h-line bg-linear-to-l from-transparent to-gold" />
            </View>
          </View>
        </Show>

        <Show when={props.subtitle}>
          <Text class="max-w-pane-md text-center font-display text-xl font-semibold text-stage-fg text-shadow-lift">
            {props.subtitle}
          </Text>
        </Show>
      </View>

      <Show when={props.onStart}>
        <View class="relative row-[4] mb-xl transition duration-90 ease-out starting:opacity-0 starting:translate-y-xs">
          <View class={`absolute inset-0 pointer-events-none ${packClass("Title", "prompt-halo")}`} />
          <View class={`relative ${packClass("Plate", "frame")} ${packClass("Screen", "prompt")}`}>
            <InputGlyph class="pointer-coarse:hidden" action="confirm" size="lg" />
            <Text class="pointer-coarse:hidden">
              {t("screen.title.press")}
            </Text>
            <Text class="hidden pointer-coarse:flex">
              {t("screen.title.tap")}
            </Text>
          </View>
        </View>
      </Show>
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<TitleScreenProps>> = {
  default: {
    keyArt: 0,
    legal: "© Studio. All rights reserved.",
    logo: 0,
    name: "Lantern Coast",
    subtitle: "Chronicles of the Sunken Reach",
    emblem: "crown",
    version: "1.0.0",
    onStart: press,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Start" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "title", layer: "menu", focus: "", under: "none", input: "menu", pause: false, capture: true, remember: true, back: "none" } as const;
