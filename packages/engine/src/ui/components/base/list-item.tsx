import { Button } from "../../controls/button";
import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Spinner } from "./spinner";
import "./states.en.strings.ts";

export interface ListItemProps {
  class?: string;
  /** The row's primary text. */
  title?: string;
  /** Optional secondary text, wrapping below the title. */
  subtitle?: string;
  /** Optional leading icon, used when image is zero. */
  icon?: string;
  /** Optional loaded portrait or item texture. */
  image?: Texture | 0 | undefined;
  /** The game's formatted trailing value. */
  value?: string;
  /** Optional trailing badge, such as New or 3. */
  badge?: string;
  /** Chosen by the game; marked with a check and aria-pressed. Default false. */
  selected?: boolean;
  /** Unavailable; cannot choose. Default false. */
  disabled?: boolean;
  /** Refreshing this row; prevents choosing and shows a spinner without hiding its content. Default false. */
  loading?: boolean;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * One line of a list: what it is, its name over a supporting line, then
 * what the game says about it at the trailing end (a value over a
 * badge), then its state (chosen or refreshing). The trailing end stays
 * on the row while the words keep a measure beside it; a long value on a
 * narrow row drops under the words instead, with its state, so the name
 * is not squeezed into a column.
 */
export function ListItem(props: ListItemProps) {
  return (
    <View class={`@Layout.fill max-w-full h-auto gap-2 ${props.class ?? ""}`}>
      <Button class={`group/listitem flex-row items-center justify-center gap-1 text-fg transition duration-control w-full min-h-control text-start py-2 px-3 rounded-control ${props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} hover:bg-surface-hover hover:bg-none active:bg-raised-pressed active:bg-none disabled:bg-transparent disabled:bg-none disabled:text-fg-subtle data-done:text-fg-subtle data-down:opacity-dim`} variant="ghost" label={props.title} description={props.subtitle} pressed={(props.selected ?? false)} busy={(props.loading ?? false)} disabled={(props.disabled ?? false) || (props.loading ?? false)} onPress={(e) => props.onChoose?.(e)}>
        <View class="flex-row flex-wrap items-center w-full gap-3">
          <Show when={(props.image ?? 0) || props.icon}>
            <View class={`bg-tile shadow-sunk justify-center items-center self-start gap-2 size-control rounded-control overflow-hidden`}>
              <Show when={(props.image ?? 0)} fallback={
                  <Icon class={`size-icon-lg`} name={props.icon ?? ""} />
              }>
                <Image class={`object-cover size-full`} src={props.image} />
              </Show>
            </View>
          </Show>
          <View class={`@Layout.viewport w-3xl min-w-3xl gap-0.5`}>
            <Text class={`font-semibold text-lg text-fg group-disabled/listitem:text-fg-subtle`}>
              {props.title}
            </Text>
            <Show when={props.subtitle}>
              <Text class={`text-caption ${props.selected ? "" : "text-fg-muted"} group-disabled/listitem:text-fg-subtle`}>
                {props.subtitle}
              </Text>
            </Show>
          </View>
          <Show when={props.value || props.badge || (props.loading ?? false) || (props.selected ?? false)}>
            <View class="flex-row items-center ms-auto max-w-full gap-3">
              <Show when={props.value || props.badge}>
                <View class={` items-end text-end gap-0.5`}>
                  <Show when={props.value}>
                    <Text class={`font-semibold tabular-nums text-fg group-disabled/listitem:text-fg-subtle`}>
                      {props.value}
                    </Text>
                  </Show>
                  <Show when={props.badge}>
                    <Text class={`text-caption tabular-nums bg-raised-lo inset-ring-hairline inset-ring-border text-fg group-disabled/listitem:text-fg-subtle transition duration-control py-0 px-2 rounded-capsule`}>
                      {props.badge}
                    </Text>
                  </Show>
                </View>
              </Show>
              <Show when={(props.loading ?? false)} fallback={
                  <Show when={(props.selected ?? false)}>
                    <Icon class={`text-accent-ink size-icon-sm animate-pop`} name="check" />
                  </Show>
              }>
                <Spinner size={20} name={t("base.loading")} />
              </Show>
            </View>
          </Show>
        </View>
      </Button>
    </View>
  );
}

/** The gallery mounts it inside a panel, where a list stands. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ListItemProps>> = {
  default: {"title":"Ember Blade","subtitle":"Legendary sword · Equipped by Mira","icon":"sword","value":"1,250","badge":"New","selected":true},
  disabled: {"title":"Northern expedition","subtitle":"Reach level 12 to unlock this destination.","icon":"lock","disabled":true},
  loading: {"title":"Shared build","subtitle":"Retrieving equipment…","icon":"bag","loading":true},
  overflow: {"title":"The Ember Blade of the Last Watcher of the Ninefold Gate","subtitle":"A two-handed legendary sword with an unusually long description that must remain readable on a phone.","icon":"sword","value":"1,250,000 gold","badge":"Recommended","selected":true},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Choose this row (the enclosing collection's stable key)"} as const;
