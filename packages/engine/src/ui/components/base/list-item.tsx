import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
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
  /** Refreshing this row; prevents choosing and shows a single trailing spinner without hiding its content. Default false. */
  loading?: boolean;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * One line of a list: leading icon/image, title over subtitle, trailing value
 * and badge, and selection/loading state. Preserves `Row.frame` pack art and
 * renders only a single trailing spinner when loading.
 */
export function ListItem(props: ListItemProps) {
  return (
    <View class={`@container/listitem @Layout.content w-full max-w-full gap-2 ${props.class ?? ""}`} busy={props.loading || undefined}>
      <Button
        class={`group/listitem flex-row items-center justify-center gap-1 ${packClass("ListItem", "row")} w-full min-h-control text-start py-2 px-3 ${props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("ListItem", "row-state")}`}
        variant="ghost"
        label={props.title}
        description={props.subtitle}
        pressed={props.selected ?? false}
        disabled={(props.disabled ?? false) || (props.loading ?? false)}
        onPress={(e) => props.onChoose?.(e)}
      >
        <View class="flex-row items-center w-full min-w-0 gap-x-3 gap-y-2 @max-sm/listitem:flex-col @max-sm/listitem:items-stretch">
          <View class="flex-row items-center @Layout.viewport @max-sm/listitem:@Layout.content gap-3">
            <Show when={(props.image ?? 0) || props.icon}>
              <View class={`${packClass("Well", "frame")} @Layout.content p-0 justify-center items-center self-start gap-2 size-control ${packClass("ListItem", "image")} overflow-hidden`}>
                <Show
                  when={props.image ?? 0}
                  fallback={<Icon class="size-icon-lg" name={props.icon ?? ""} />}
                >
                  <Image class="object-cover size-full" src={props.image} />
                </Show>
              </View>
            </Show>
            <View class="@Layout.viewport gap-0.5">
              <Text class={packClass("ListItem", "title")}>
                {props.title}
              </Text>
              <Show when={props.subtitle}>
                <Text class={`${packClass("ListItem", "subtitle", props.selected ? undefined : "muted")}`}>
                  {props.subtitle}
                </Text>
              </Show>
            </View>
          </View>
          <Show when={props.value || props.badge || (props.loading ?? false) || (props.selected ?? false)}>
            <View class="@Layout.content flex-row items-center ms-auto max-w-full gap-3">
              <Show when={props.value || props.badge}>
                <View class="items-end text-end gap-0.5">
                  <Show when={props.value}>
                    <Text class={packClass("ListItem", "value")}>
                      {props.value}
                    </Text>
                  </Show>
                  <Show when={props.badge}>
                    <Badge tone="neutral" variant="soft">{props.badge}</Badge>
                  </Show>
                </View>
              </Show>
              <Show
                when={props.loading ?? false}
                fallback={
                  <Show when={props.selected ?? false}>
                    <Icon class={`${packClass("ListItem", "check")} size-icon-sm`} name="check" />
                  </Show>
                }
              >
                <Spinner size="sm" name={t("base.loading")} />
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
  default: { title: "Ember Blade", subtitle: "Legendary sword · Equipped by Mira", icon: "sword", value: "1,250", badge: "New", selected: true },
  disabled: { title: "Northern expedition", subtitle: "Reach level 12 to unlock this destination.", icon: "lock", disabled: true },
  loading: { title: "Shared build", subtitle: "Retrieving equipment…", icon: "bag", loading: true },
  overflow: { title: "The Ember Blade of the Last Watcher of the Ninefold Gate", subtitle: "A two-handed legendary sword with an unusually long description that must remain readable on a phone.", icon: "sword", value: "1,250,000 gold", badge: "Recommended", selected: true },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { choose: "Choose this row (the enclosing collection's stable key)" } as const;
