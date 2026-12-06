import type { Texture } from "@origingame/engine";
import { Icon, Show, Text, View, packClass } from "@origingame/engine/ui";
import { Art } from "../../controls/art";

export interface WordmarkProps {
  /** Classes on the root wrapper. */
  class?: string | undefined;
  /** The game's title, set in the pack's display face when `logo` is 0 or absent. */
  name?: string | undefined;
  /** The game's logo texture (`og.load.texture`); 0 or absent renders `name` as display type. */
  logo?: Texture | 0 | undefined;
  /** Optional icon name placed in a hex crest above the wordmark (e.g. `"crown"`, `"sword"`). */
  emblem?: string | undefined;
  /** Short subtitle or tagline shown under the wordmark between ruled diamonds. */
  tagline?: string | undefined;
  /** Horizontal alignment of the emblem, title and tagline; default `"center"`. */
  align?: "center" | "start" | undefined;
  /** Typographic scale: `"hero"` for title screens, `"menu"` for front-end menus, `"compact"` for headers and rolls. Default `"hero"`. */
  size?: "hero" | "menu" | "compact" | undefined;
}

const TITLE_SIZE: Record<NonNullable<WordmarkProps["size"]>, string> = {
  hero: "text-display-4xl @max-md/stage:text-display-xl phone-landscape:text-display-lg",
  menu: "text-display-3xl @max-md/stage:text-display-xl phone-landscape:text-display-lg",
  compact: "text-display-2xl @max-md/stage:text-display-lg",
};

const LOGO_SIZE: Record<NonNullable<WordmarkProps["size"]>, string> = {
  hero: "w-full max-w-pane-sm aspect-12/5 h-auto object-contain",
  menu: "w-full max-w-pane-xs aspect-12/5 h-auto object-contain",
  compact: "w-full max-w-7xl aspect-12/5 h-auto object-contain",
};

/**
 * Displays a game's logo texture or display wordmark with an optional crest
 * emblem and ruled tagline: the reusable typographic centerpiece for title,
 * main menu, loading and credits compositions.
 *
 * Also known as: game title, logo lockup, brand mark, title lockup, masthead.
 */
export function Wordmark(props: WordmarkProps) {
  const start = () => props.align === "start";
  const size = () => props.size ?? "hero";
  return (
    <View class={`max-w-full ${start() ? "items-start text-start" : "items-center text-center"} gap-y-md ${props.class ?? ""}`}>
      <Show when={props.emblem}>
        <View class={`size-xxl clip-hex items-center justify-center transition duration-slow ease-out starting:opacity-0 starting:scale-50 ${packClass("Title", "crest")}`}>
          <Icon class="size-icon-lg" name={props.emblem!} />
        </View>
      </Show>
      <Show
        when={!props.logo}
        fallback={<Art class={LOGO_SIZE[size()]} kind="logo" src={props.logo ?? 0} />}
      >
        <Show when={props.name}>
          <View class="relative max-w-full items-center justify-center">
            <View class={`absolute inset-x-0 inset-y-md pointer-events-none ${packClass("Title", "halo")}`} />
            <Text
              role="heading"
              level={1}
              class={`relative max-w-full ${start() ? "text-start" : "text-center"} ${packClass("Title", "wordmark")} ${TITLE_SIZE[size()]} transition duration-slow ease-out starting:opacity-0 starting:scale-105`}
            >
              {props.name}
            </Text>
          </View>
        </Show>
      </Show>
      <Show when={props.tagline}>
        <View class={`flex-row items-center gap-x-md max-w-full ${start() ? "justify-start" : "justify-center"}`}>
          <Show when={!start()}>
            <View class={`w-xxl ${packClass("Screen", "rule")}`} />
            <View class={packClass("Screen", "mark")} />
          </Show>
          <Text class={`@Layout.text ${start() ? "text-start" : "text-center"} ${packClass("Title", "tagline")}`}>{props.tagline}</Text>
          <Show when={!start()}>
            <View class={packClass("Screen", "mark")} />
            <View class={`w-xxl ${packClass("Screen", "rule", "end")}`} />
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<WordmarkProps>> = {
  default: { name: "Lantern Coast", emblem: "crown", tagline: "Chapter IV · The Last Beacon", size: "hero" },
  menu: { name: "Iron & Ash", tagline: "Season Two", align: "start", size: "menu" },
  compact: { name: "Lantern Coast", size: "compact" },
};
