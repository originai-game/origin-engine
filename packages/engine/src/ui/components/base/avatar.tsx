import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Spinner } from "./spinner";
import "./avatar.en.strings.ts";

export type AvatarSize = "sm" | "md" | "lg";

const BOX: Record<AvatarSize, string> = { sm: "w-slot", md: "w-art", lg: "w-4xl" };
const FRAMES = new Set(["gold", "epic", "legendary", "mythic"]);
const PLACEHOLDER: Record<AvatarSize, string> = { sm: "size-icon-xl", md: "size-icon-display", lg: "size-xxl" };

export interface AvatarProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The displayed and accessible name; empty uses the localized unnamed-player label. */
  name?: string;
  /** Shows the name and presence under the portrait; false keeps the accessible name for composition beside a heading. Default true. */
  showName?: boolean;
  /** A loaded portrait texture; without one the fallback icon shows. */
  portrait?: Texture | 0 | undefined;
  /** Fallback atlas icon when there is no portrait. Default "person". */
  icon?: string;
  /** The game's level, on a tab across the portrait's foot; 0 hides it. Default 0. */
  level?: number;
  /** online, away, busy or offline: a diamond on the rim and the words under the name; any other word reads Offline; empty hides both. */
  status?: string;
  /** The game's wording of presence; empty uses the standard status label. */
  statusText?: string;
  /** A frame the game awards: gold is a gilt rim, epic, legendary and mythic the rarity's rim and its glow; empty or any other word is the steel rim. */
  frame?: string;
  /** sm (a list's portrait), md (default) or lg (a profile's hero portrait). */
  size?: AvatarSize;
  /** Portrait data is loading; shows the loader and keeps the name and layout. Default false. */
  loading?: boolean;
}

/**
 * A player's portrait with their name, level and online presence, from
 * `name`, `portrait`, `level` and `status`, with any frame they have earned
 * as its rim. A portrait sunk in a rim (`Avatar.ring`, steel; `.gold`
 * gilt; `.epic`, `.legendary`, `.mythic` the rarity's), a diamond on the
 * rim for presence (`Avatar.light.<status>`), the level on a tab under its
 * foot and the name in the display face under it, presence in words beside
 * colour.
 *
 * Also known as: profile picture, player portrait, user icon, player avatar, presence indicator, friend portrait.
 */
export function Avatar(props: AvatarProps) {
  const size = () => props.size ?? "md";
  const statusWords = () =>
    props.statusText ||
    (props.status === "online"
      ? t("base.avatar.online")
      : props.status === "away"
        ? t("base.avatar.away")
        : props.status === "busy"
          ? t("base.avatar.busy")
          : t("base.avatar.offline"));
  return (
    <View
      class={`@Layout.content items-center gap-sm ${BOX[size()]} ${(props.showName ?? true) || (props.level ?? 0) <= 0 ? "" : "pb-2.5"} ${packClass("Avatar", "root")} ${props.class ?? ""}`}
      data-frame={props.frame || undefined}
      data-status={props.status || undefined}
      label={props.name || t("base.avatar.unnamed")}
      busy={props.loading ?? false}
    >
      <View class="relative w-full aspect-square">
        <View class={`relative size-full ${packClass("Avatar", "frame", "circle")} ${packClass("Avatar", "ring", FRAMES.has(props.frame ?? "") ? props.frame : undefined)}`}>
          <View class={`size-full justify-center items-center overflow-hidden ${packClass("Avatar", "portrait")}`}>
            <Show
              when={props.loading ?? false}
              fallback={
                <Show when={props.portrait ?? 0} fallback={<Icon class={`${PLACEHOLDER[size()]} ${packClass("Avatar", "placeholder")}`} name={props.icon ?? "person"} />}>
                  <Image class="object-cover object-top size-full" src={props.portrait} />
                </Show>
              }
            >
              <Spinner size={size() === "sm" ? "sm" : "md"} name={t("base.avatar.loading")} />
            </Show>
          </View>
        </View>
        <Show when={props.status && !(props.loading ?? false)}>
          <View class={`absolute top-1/12 end-1/12 size-1/7 ${packClass("Avatar", "light", props.status)}`} />
        </Show>
        <Show when={(props.level ?? 0) > 0}>
          <View
            class={`absolute bottom-0 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 translate-y-1/2 min-w-1/4 px-1.5 py-0.5 items-center justify-center ${packClass("Avatar", "level")}`}
            label={t("base.avatar.level", { level: props.level ?? 0 })}
          >
            <Text class="whitespace-nowrap">{formatNumber(props.level ?? 0)}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.showName ?? true}>
        <View class="items-center w-full gap-1 pt-sm">
          <Text class={`max-w-full text-center line-clamp-2 ${packClass("Avatar", "name")}`}>{props.name || t("base.avatar.unnamed")}</Text>
          <Show
            when={props.loading ?? false}
            fallback={
              <Show when={props.status || props.statusText}>
                <Text class={`text-center ${packClass("Avatar", "status")} ${packClass("Avatar", "status-ink", props.status)}`}>{statusWords()}</Text>
              </Show>
            }
          >
            <Text class={`text-center ${packClass("Avatar", "loading")}`} role="status">{t("base.avatar.loading")}</Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<AvatarProps>> = {
  default: { name: "Brenna Vale", portrait: 0, icon: "person", level: 42, status: "online", statusText: "", frame: "legendary", size: "md", loading: false },
  hero: { name: "Brenna Vale", level: 87, status: "online", statusText: "In the Abbey raid", frame: "mythic", size: "lg" },
  away: { name: "Idris", level: 8, status: "away", frame: "gold" },
  busy: { name: "Sela", level: 23, status: "busy", frame: "epic" },
  offline: { name: "Maren", level: 3, status: "offline", size: "sm" },
  empty: {},
  loading: { name: "Loading companion", loading: true },
  captionless: { name: "Brenna Vale", showName: false, level: 12, status: "online" },
};
