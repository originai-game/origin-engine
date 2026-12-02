import { For, packClass, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import { IconButton } from "../../controls/icon-button";
import { Tab, Tabs } from "../../controls/tabs";
import { HudPlate } from "../hud/hud-plate";
import "./rpg.en.strings.ts";

export interface RpgMenuBarProps {
  class?: string;
  /** The menu's screens, keyed rows of { id, label } (Character, Inventory, Skills, Quests, Map). */
  tabs?: ReadonlyArray<{ id: string; label: string }>;
  /** The screen shown. */
  tab: string;
  /** Choose a screen (its key). */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Previous screen. */
  onTabPrev?: (e: UiEvent) => void;
  /** Next screen. */
  onTabNext?: (e: UiEvent) => void;
  /** Close (the button, Escape or B). */
  onClose?: (e: UiEvent) => void;
}

/**
 * The menu's top bar: its screens as tabs and a close button. Reports
 * choose (a screen's key), tabPrev, tabNext and close (the button, or the
 * tabPrev, tabNext and back input actions).
 */
export function RpgMenuBar(props: RpgMenuBarProps) {
  return (
    <View class={`@container/menu-bar-body @Layout.content flex-row items-center w-full text-fg gap-x-2 ${props.class ?? ""}`} role="navigation" label={t("rpg.menu.name")}
      onAction={{ tabPrev: (e) => props.onTabPrev?.(e), tabNext: (e) => props.onTabNext?.(e), back: (e) => props.onClose?.(e) }}>
      <HudPlate variant="tactical" accent="top" class="@Layout.fill">
        <Tabs class="flex-row flex-wrap w-full" label={t("rpg.menu.name")} value={props.tab} onValueChange={(value, details) => { if (details.event) props.onChoose?.(details.event, value); }}>
          <For each={props.tabs ?? []} key={(c) => c.id}>
            {(c) => (
            <Tab class={`group/tab @Layout.fill @max-reflow/menu-bar-body:@Layout.content flex-row items-center justify-center min-h-control whitespace-nowrap text-base @max-reflow/menu-bar-body:text-caption font-bold tracking-wide @max-reflow/menu-bar-body:tracking-sm uppercase focus-visible:inset-ring-regular focus-visible:inset-ring-knob ${packClass("Tab", "item")}`} value={c().id} label={c().label} data-selected={c().id === props.tab}>
              <Text class="whitespace-nowrap overflow-hidden">
                {c().label}
              </Text>
            </Tab>
            )}
          </For>
        </Tabs>
      </HudPlate>
      <IconButton icon="close" variant="neutral" label={t("rpg.menu.close")} onPress={(e) => props.onClose?.(e)} />
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgMenuBarProps>> = {
  default: {"tabs":[{"id":"char","label":"Character"},{"id":"inv","label":"Inventory"}],"tab":"char"},
};
