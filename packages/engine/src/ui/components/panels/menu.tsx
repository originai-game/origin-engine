import { For, Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import "./menu.en.strings.ts";

/** One entry row: dim type on the pack's row, lit by the hover ground and its leading edge under the pointer, the keys or the focus; a disabled row faint and shadowless. */
const row =
  `group/row w-full h-auto min-h-control px-lg py-xs ${packClass("Menu", "row")} ${packClass("Row", "frame")}`;

export interface MenuProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Its entries, submenus' too, a keyed collection of { id, label, kind, icon, shortcut, checked, danger, disabled, parent, more }: kind item, check, radio, separator or header; icon an icon name before the label (empty: none); shortcut shown at the end (Ctrl+S); checked a check or radio entry is on; danger a destructive command in the danger ink; disabled shown but inert; parent the id of the entry whose submenu it is in (empty: the top level); more it opens a submenu (a chevron at its end). */
  entries: ReadonlyArray<{ id: string; label: string; kind: string; icon: string; shortcut: string; checked: boolean; danger: boolean; disabled: boolean; parent: string; more: boolean }>;
  /** The id of the entry whose submenu shows, its rows in place of the menu's under a back row (set it to an entry with more when choose names that entry; back clears it); empty: the top level. */
  submenu: string;
  /** What a screen reader calls it; empty is Menu. */
  label: string;
  /** The back row pressed, or the `back` action (Escape, pad B) anywhere in the menu, inside a submenu only: the event only. */
  onBack?: (e: UiEvent) => void;
  /** An item, check or radio row pressed (not disabled ones, headers or separators; entries with `more` too): the event and the entry's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * A list of commands the player can choose from, with checks, radio choices,
 * shortcuts and submenus, given as `entries` and the open `submenu`. A dense
 * smoked plate with a lit top edge, its rows dim type that
 * wash in the accent from a lit leading edge under the pointer, the keys
 * or the focus, a shortcut on a dark key chip, a check drawn in the
 * accent, the chosen radio a lit diamond, a destructive command in the
 * danger ink and a disabled row faint. A submenu's rows show in place of
 * the menu's under a back row, and a header or a separator parts the
 * entries. Reports choose (an entry's key) and back.
 *
 * Dropped against the .svelte: the CJK heading size (a lang has no class
 * variant here; the engine's text scale carries it).
 *
 * Also known as: context menu, dropdown menu, popup menu, action menu, right-click menu, command list, options menu.
 */
export function Menu(props: MenuProps) {
  return (
    <View class={`@container/menu-body @Layout.pane w-pane-sm max-w-full ${packClass("Menu", "surface")} gap-xxs py-sm ${packClass("Panel", "frame", "flush")} ${props.class ?? ""}`} role="menu" label={props.label || t("component.menu.name")} onAction={props.submenu !== "" ? { back: (e) => props.onBack?.(e) } : undefined}>
      <Show when={props.submenu !== ""}>
        <View class={row} role="menuitem" label={t("component.menu.back")} onPress={(e) => props.onBack?.(e)}>
          <View class="flex-row items-center w-full gap-md">
            <Icon class="size-icon rtl:-scale-x-100 rtl:scale-y-100" name="chevronLeft" />
            <Text class={`@Layout.viewport text-start ${packClass("Menu", "back-label")}`}>
              {t("component.menu.back")}
            </Text>
          </View>
        </View>
        <View class={`w-auto self-stretch h-line ${packClass("Menu", "rule")} my-1 mx-4`} role="separator" />
      </Show>
      <For each={props.entries}>
        {(e) => (
          <Show when={e().parent === props.submenu}>
            <Show when={e().kind === "separator"} fallback={
              <Show when={e().kind === "header"} fallback={
                <View
                  class={row}
                  role={e().kind === "check" ? "menuitemcheckbox" : e().kind === "radio" ? "menuitemradio" : "menuitem"}
                  checked={e().kind === "check" || e().kind === "radio" ? e().checked : undefined}
                  label={e().label}
                  disabled={e().disabled}
                  onPress={(ev) => props.onChoose?.(ev, e().id)}
                  data-danger={e().danger}
                >
                  <View class="flex-row items-center w-full gap-md">
                    <View class="flex-row items-center justify-center gap-0 size-icon-lg">
                      <Show when={e().icon && e().kind !== "check" && e().kind !== "radio"}>
                        <Icon class="size-full" name={e().icon} />
                      </Show>
                      <Show when={e().kind === "check" && e().checked}>
                        <Icon name="check" class={`${packClass("Menu", "icon")} size-3/4`} />
                      </Show>
                      <Show when={e().kind === "radio" && e().checked}>
                        <View class={`${packClass("Menu", "mark")} size-9/20`} />
                      </Show>
                    </View>
                    <Text class={`@Layout.viewport text-start ${packClass("Menu", "entry-label")} break-words`}>
                      {e().label}
                    </Text>
                    <Show when={e().shortcut}>
                      <Badge tone="neutral" variant="soft" class={packClass("Menu", "key")}>
                        {e().shortcut}
                      </Badge>
                    </Show>
                    <Show when={e().more}>
                      <Icon class="size-icon rtl:-scale-x-100 rtl:scale-y-100" name="chevronRight" />
                    </Show>
                  </View>
                </View>
              }>
                <Text class={`${packClass("Menu", "heading")} pt-sm pb-xxs px-lg`}>
                  {e().label}
                </Text>
              </Show>
            }>
              <View class={`w-auto self-stretch h-line ${packClass("Menu", "rule")} my-1 mx-4`} role="separator" />
            </Show>
          </Show>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<MenuProps>> = {
  default: {"submenu":"","label":"","entries":[{"id":"h","label":"Item","kind":"header","icon":"","shortcut":"","checked":false,"danger":false,"disabled":false,"parent":"","more":false},{"id":"copy","label":"Copy","kind":"item","icon":"plus","shortcut":"Ctrl+C","checked":false,"danger":false,"disabled":false,"parent":"","more":false},{"id":"compare","label":"Compare","kind":"check","icon":"","shortcut":"C","checked":true,"danger":false,"disabled":false,"parent":"","more":false},{"id":"sort","label":"Sort by","kind":"item","icon":"flag","shortcut":"","checked":false,"danger":false,"disabled":false,"parent":"","more":true},{"id":"sell","label":"Sell","kind":"item","icon":"coin","shortcut":"","checked":false,"danger":false,"disabled":true,"parent":"","more":false},{"id":"s1","label":"","kind":"separator","icon":"","shortcut":"","checked":false,"danger":false,"disabled":false,"parent":"","more":false},{"id":"destroy","label":"Destroy","kind":"item","icon":"bomb","shortcut":"Del","checked":false,"danger":true,"disabled":false,"parent":"","more":false},{"id":"name","label":"Name","kind":"radio","icon":"","shortcut":"","checked":true,"danger":false,"disabled":false,"parent":"sort","more":false},{"id":"value","label":"Value","kind":"radio","icon":"","shortcut":"","checked":false,"danger":false,"disabled":false,"parent":"sort","more":false}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Choose","back":"Back"} as const;
