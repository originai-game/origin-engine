import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Spinner } from "./spinner";
import "./states.en.strings.ts";

export interface ListItemProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The entry's name, in the display face; also its accessible name. */
  title?: string;
  /** Optional secondary text, wrapping below the title; empty omits it. */
  subtitle?: string;
  /** Optional icon in the entry's portrait socket, used when image is zero; with neither there is no socket. */
  icon?: string;
  /** Optional loaded portrait or item texture; 0 uses the icon. */
  image?: Texture | 0 | undefined;
  /** common, uncommon, rare, epic, legendary or mythic: the socket's frame and the entry's edge light; empty or any other word is plain. */
  rarity?: string;
  /** The game's formatted figure, large at the entry's end; empty omits it. */
  value?: string;
  /** Optional tag beside the figure, such as New or 3; empty omits it. */
  badge?: string;
  /** Chosen by the game: a lit edge, a check and aria-pressed. Default false. */
  selected?: boolean;
  /** Unavailable; cannot choose. Default false. */
  disabled?: boolean;
  /** Refreshing this entry; prevents choosing and shows the loader without hiding its content. Default false. */
  loading?: boolean;
  /** Fires when the player presses the entry, with the press event (no key is passed). */
  onChoose?: (e: UiEvent, key?: string) => void;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

/**
 * One choosable entry in a list, such as an item, quest, server or friend:
 * its `title`, subtitle, art, rarity and a figure such as a price or count.
 * One entry of a game list: a bevelled plate with a rarity-framed portrait
 * socket at its start, the name in the display face over its subtitle,
 * then a tag and a large figure at its end. Selected lights the
 * plate's edge in gold with a check; loading shows the loader in place of
 * the check.
 *
 * Also known as: list row, menu row, table row, entry, list entry, selectable row.
 */
export function ListItem(props: ListItemProps) {
  const tier = () => (props.rarity && RARITIES.has(props.rarity) ? props.rarity : undefined);
  return (
    <View class={`@container/listitem @Layout.content w-full max-w-full ${props.class ?? ""}`} busy={props.loading || undefined}>
      <Button
        variant="ghost"
        class={`group/listitem relative w-full min-h-xl p-0 flex-col items-stretch text-start ${packClass("ListItem", "row")} ${packClass("ListItem", "row", props.selected ? "selected" : undefined)}`}
        label={props.title}
        description={props.subtitle}
        pressed={props.selected ?? false}
        disabled={(props.disabled ?? false) || (props.loading ?? false)}
        onPress={(e) => props.onChoose?.(e)}
        data-rarity={tier()}
      >
        <View class={`absolute inset-y-0 start-0 w-xs pointer-events-none ${packClass("ListItem", "edge", tier())}`} />
        <View class="flex-row items-center w-full min-w-0 gap-md py-sm ps-md pe-lg normal-case tracking-normal @max-sm/listitem:flex-wrap">
          <Show when={(props.image ?? 0) || props.icon}>
            <View class={`relative @Layout.content justify-center items-center size-xl overflow-hidden ${packClass("Tile", "frame")} ${tier() ? packClass("Tile", "rarity", tier()) : ""} ${packClass("ListItem", "image")}`}>
              <Show when={props.image ?? 0} fallback={<Icon class="size-icon-xxl" name={props.icon ?? ""} />}>
                <Image class="object-cover size-full" src={props.image} />
              </Show>
            </View>
          </Show>
          <View class="@Layout.fill gap-xxs">
            <Text class={`text-start ${packClass("ListItem", "title")}`}>{props.title}</Text>
            <Show when={props.subtitle}>
              <Text class={`text-start ${packClass("ListItem", "subtitle")}`}>{props.subtitle}</Text>
            </Show>
          </View>
          <Show when={props.badge}>
            <View class={`@Layout.content px-sm py-xxs ${packClass("ListItem", "badge")}`}>
              <Text class="whitespace-nowrap">{props.badge}</Text>
            </View>
          </Show>
          <Show when={props.value}>
            <Text class={`@Layout.content whitespace-nowrap ${packClass("ListItem", "value")}`}>{props.value}</Text>
          </Show>
          <Show
            when={props.loading ?? false}
            fallback={
              <Show when={props.selected ?? false}>
                <View class={`@Layout.content items-center justify-center size-md ${packClass("ListItem", "check")}`}>
                  <Icon class="size-icon" name="check" />
                </View>
              </Show>
            }
          >
            <Spinner size="sm" name={t("base.loading")} />
          </Show>
        </View>
      </Button>
    </View>
  );
}

/** The gallery mounts it inside a panel, where a list stands. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ListItemProps>> = {
  default: { class: "w-pane-md", title: "Ember Blade", subtitle: "Legendary sword · Equipped by Mira", icon: "sword", rarity: "legendary", value: "1,250", badge: "New", selected: true },
  plain: { class: "w-pane-md", title: "Healing draught", subtitle: "Restores 40 health", icon: "potion", rarity: "uncommon", value: "×12" },
  disabled: { class: "w-pane-md", title: "Northern expedition", subtitle: "Reach level 12 to unlock this destination.", icon: "lock", disabled: true },
  loading: { class: "w-pane-md", title: "Shared build", subtitle: "Retrieving equipment…", icon: "bag", loading: true },
  overflow: { class: "w-pane-md", title: "The Ember Blade of the Last Watcher of the Ninefold Gate", subtitle: "A two-handed legendary sword with an unusually long description that must remain readable on a phone.", icon: "sword", rarity: "mythic", value: "1,250,000 gold", badge: "Recommended", selected: true },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { choose: "Choose this row (the enclosing collection's stable key)" } as const;
