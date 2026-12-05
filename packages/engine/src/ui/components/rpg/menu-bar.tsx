import { For, Icon, packClass, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import { IconButton } from "../../controls/icon-button";
import { InputGlyph } from "../../controls/input-glyph";
import { Tab, Tabs } from "../../controls/tabs";
import "./rpg.en.strings.ts";

export interface RpgMenuBarProps {
  /** Classes after its own on the bar (a placement). */
  class?: string;
  /** The menu's screens, keyed rows of { id, label, icon, alert }: label as the game words it (Character, Inventory, Skills, Quests, Map); icon its glyph; alert something new waits there (a lit dot), default false. */
  tabs?: ReadonlyArray<{ id: string; label: string; icon: string; alert?: boolean }>;
  /** The id of the screen shown; its tab is lit. */
  tab: string;
  /** A figure at the bar's end as the game words it (12,480 gold), with a coin; empty or absent hides it, as does a narrow bar. */
  purse?: string;
  /** Choose a screen: fires when the player picks a tab, with its key. */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Previous screen: fires on the tabPrev input action (a shoulder). */
  onTabPrev?: (e: UiEvent) => void;
  /** Next screen: fires on the tabNext input action (a shoulder). */
  onTabNext?: (e: UiEvent) => void;
  /** Close (the button, Escape or B: the back input action). */
  onClose?: (e: UiEvent) => void;
}

/**
 * The game menu's screens (Character, Inventory, Map) with the one shown,
 * new things waiting and the player's gold; the player switches screens or
 * closes the menu. The game menu's top bar: a full-width band of big icon
 * tabs between the previous and next shoulder glyphs, the shown screen lit
 * with an accent underline and glow, a dot on a tab with something new, the
 * purse at the end and a close button. Narrow, the tabs keep their icons
 * only. Reports choose (a screen's key), tabPrev, tabNext and close (the
 * button, or the tabPrev, tabNext and back input actions).
 *
 * Also known as: menu tabs, pause menu tabs, game menu header, tab bar, inventory tabs, menu navigation.
 */
export function RpgMenuBar(props: RpgMenuBarProps) {
  return (
    <View class={`@container/menu-bar-body @Layout.content flex-row items-center w-full gap-3 px-4 ${packClass("RpgMenuBar", "frame")} ${props.class ?? ""}`} role="navigation" label={t("rpg.menu.name")}
      onAction={{ tabPrev: (e) => props.onTabPrev?.(e), tabNext: (e) => props.onTabNext?.(e), back: (e) => props.onClose?.(e) }}>
      <InputGlyph class="@Layout.content @max-reflow/menu-bar-body:hidden" action="tabPrev" size="lg" />
      <Tabs variant="underline" bumpers={false} scrollable={false} class="@Layout.fill flex-row items-stretch justify-center gap-2" label={t("rpg.menu.name")} value={props.tab} onValueChange={(value, details) => { if (details.event) props.onChoose?.(details.event, value); }}>
        <For each={props.tabs ?? []} key={(c) => c.id}>
          {(c) => (
            <Tab class={`group/tab relative @Layout.fill min-w-0 min-h-xxl px-3 ${packClass("RpgMenuBar", "tab")}`} value={c().id} label={c().label} data-selected={c().id === props.tab}>
              <View class="flex-col items-center justify-center gap-1 w-full">
                <Icon class={`size-icon-xxl ${packClass("RpgMenuBar", "icon")}`} name={c().icon} />
                <Text class={`whitespace-nowrap overflow-hidden text-ellipsis max-w-full @max-reflow/menu-bar-body:hidden ${packClass("RpgMenuBar", "label")}`}>{c().label}</Text>
              </View>
              <Show when={c().alert}>
                <View class={`absolute top-xs end-xs size-dot-lg ${packClass("RpgMenuBar", "alert")}`} />
              </Show>
            </Tab>
          )}
        </For>
      </Tabs>
      <InputGlyph class="@Layout.content @max-reflow/menu-bar-body:hidden" action="tabNext" size="lg" />
      <Show when={props.purse}>
        <View class={`@Layout.content flex-row items-center gap-1.5 @max-reflow/menu-bar-body:hidden ${packClass("RpgMenuBar", "purse")}`}>
          <Icon class="size-icon-lg text-gold" name="coin" />
          <Text class="whitespace-nowrap">{props.purse}</Text>
        </View>
      </Show>
      <IconButton icon="close" variant="neutral" label={t("rpg.menu.close")} onPress={(e) => props.onClose?.(e)} />
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgMenuBarProps>> = {
  default: {
    tabs: [
      { id: "char", label: "Character", icon: "person" },
      { id: "inv", label: "Inventory", icon: "bag", alert: true },
      { id: "skills", label: "Skills", icon: "star", alert: true },
      { id: "quests", label: "Quests", icon: "flag" },
      { id: "map", label: "Map", icon: "map" },
      { id: "feats", label: "Feats", icon: "trophy" },
    ],
    tab: "inv", purse: "12,480",
  },
  few: { tabs: [{ id: "char", label: "Character", icon: "person" }, { id: "inv", label: "Inventory", icon: "bag" }], tab: "char", purse: "" },
};
