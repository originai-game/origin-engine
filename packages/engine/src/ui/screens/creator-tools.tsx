import { For, Icon, Scroll, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { SegmentedControlPrimitive } from "../controls/segmented-control";
import { Tabs, Tab } from "../controls/tabs";
import { Toolbar } from "../controls/toolbar";
import { ScreenStage } from "../layout/screen-stage";
import "./creator-tools.en.strings.ts";

export interface CreatorToolsScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** select, move, rotate or scale. */
  tool: string;
  /** The world is playing. */
  playing?: boolean;
  /** The selected object's name (empty: none). */
  selected: string;
  /** On a phone, the open panel: hierarchy, inspector or catalogue. */
  panel: string;
  /** Unsaved changes. */
  dirty?: boolean;
  /** Content the caller supplies (was the cataloguePanelCatalogue snippet). */
  cataloguePanelCatalogue?: (() => JSX.Element) | undefined;
  /** Content the caller supplies (was the scrollInspector snippet). */
  scrollInspector?: (() => JSX.Element) | undefined;
  /** Content the caller supplies (was the treePanelHierarchy snippet). */
  treePanelHierarchy?: (() => JSX.Element) | undefined;
  /** Content the caller supplies (was the view snippet). */
  view?: (() => JSX.Element) | undefined;
  /** The play event, with the row's key where it comes from a row. */
  onPlay?: (e: UiEvent, key?: string) => void;
  /** The redo event, with the row's key where it comes from a row. */
  onRedo?: (e: UiEvent, key?: string) => void;
  /** The save event, with the row's key where it comes from a row. */
  onSave?: (e: UiEvent, key?: string) => void;
  /** The undo event, with the row's key where it comes from a row. */
  onUndo?: (e: UiEvent, key?: string) => void;
  /** A tool pressed, with its key (select, move, rotate or scale): the game sets `tool`. */
  onTool?: (e: UiEvent, key?: string) => void;
  /** A panel tab pressed on a phone, with its key (hierarchy, inspector or catalogue): the game sets `panel`. */
  onPanel?: (e: UiEvent, key?: string) => void;
}

/**
 * The creator's tools on the HUD's smoked glass: the four tools a
 * segmented switch lit in the accent, the panels plates with tracked
 * capital titles. On a phone the panel tabs wrap above the chosen panel,
 * leaving the scene visible above it.
 */
export function CreatorToolsScreen(props: CreatorToolsScreenProps) {
  return (
    <ScreenStage screen="creator-tools" measure="full" arrangement="center" class={props.class} mainClass="@Layout.fill gap-md" header={() => (
      <Toolbar class={`flex-row flex-wrap items-center gap-sm ${packClass("Panel", "frame", "tight")}`} label={t("screen.creator-tools.select")}>
        <SegmentedControlPrimitive.Root value={props.tool} class="flex flex-row flex-wrap" onValueChange={(value, details) => { if (details.event) props.onTool?.(details.event, value); }}>
          <For each={["select", "move", "rotate", "scale"]}>
            {(tool) => <SegmentedControlPrimitive.Item value={tool()}><Text>{t(`screen.creator-tools.${tool()}`)}</Text></SegmentedControlPrimitive.Item>}
          </For>
        </SegmentedControlPrimitive.Root>
        <Button size="sm" class="ms-auto" onPress={(e) => props.onUndo?.(e)}><Text>{t("screen.creator-tools.undo")}</Text></Button>
        <Button size="sm" onPress={(e) => props.onRedo?.(e)}><Text>{t("screen.creator-tools.redo")}</Text></Button>
        <Button size="sm" pressed={props.playing} onPress={(e) => props.onPlay?.(e)}><Text>{t("screen.creator-tools.play")}</Text></Button>
        <Button size="sm" variant="primary" disabled={!props.dirty} onPress={(e) => props.onSave?.(e)}><Text>{t("screen.common.save")}</Text></Button>
      </Toolbar>
    )}>
      <View class={`@Layout.fill ${packClass("CreatorTools", "workspace")}`}>
        <View class={`@Layout.pane w-full phone-portrait:order-2 phone-landscape:order-2 phone-portrait:max-h-1/2 phone-landscape:max-h-1/2 phone-portrait:hidden phone-landscape:hidden phone-portrait:data-chosen:flex phone-landscape:data-chosen:flex gap-sm ${packClass("Panel", "frame", "tight")}`} data-chosen={props.panel === 'hierarchy'}>
          <View class={packClass("CreatorTools", "pane-title")}>
            <Icon class="size-icon text-gold" name="tree" />
            <Text>{t("screen.creator-tools.hierarchy")}</Text>
          </View>
          <View class="@Layout.fill">{props.treePanelHierarchy?.()}</View>
        </View>
        <View class="@Layout.fill phone-portrait:order-0 phone-landscape:order-0">{props.view?.()}</View>
        <Tabs value={props.panel} onValueChange={(value, details) => { if (details.event) props.onPanel?.(details.event, value); }} class="hidden phone-portrait:flex phone-landscape:flex phone-portrait:order-1 phone-landscape:order-1 flex-row flex-wrap gap-xs" label={t("screen.creator-tools.inspector")}>
          <For each={["hierarchy", "inspector", "catalogue"]}>
            {(panel) => <Tab value={panel()}><Text>{t(`screen.creator-tools.${panel()}`)}</Text></Tab>}
          </For>
        </Tabs>
        <View class={`@Layout.pane w-full phone-portrait:order-2 phone-landscape:order-2 phone-portrait:max-h-1/2 phone-landscape:max-h-1/2 phone-portrait:hidden phone-landscape:hidden phone-portrait:data-chosen:flex phone-landscape:data-chosen:flex gap-sm ${packClass("Panel", "frame", "tight")}`} data-chosen={props.panel === 'inspector'}>
          <View class={packClass("CreatorTools", "pane-title")}>
            <Icon class="size-icon text-gold" name="gear" />
            <Text class="line-clamp-1 text-ellipsis">{props.selected}</Text>
          </View>
          <Scroll class="mask-scroll-y">
            <View class="pb-4">{props.scrollInspector?.()}</View>
          </Scroll>
        </View>
        <View class={`@Layout.pane col-span-full phone-portrait:order-2 phone-landscape:order-2 phone-portrait:max-h-1/2 phone-landscape:max-h-1/2 phone-portrait:hidden phone-landscape:hidden phone-portrait:data-chosen:flex phone-landscape:data-chosen:flex gap-sm ${packClass("Panel", "frame", "tight")}`} data-chosen={props.panel === 'catalogue'}>
          <View class={packClass("CreatorTools", "pane-title")}>
            <Icon class="size-icon text-gold" name="bag" />
            <Text>{t("screen.creator-tools.catalogue")}</Text>
          </View>
          <View class="@Layout.fill">{props.cataloguePanelCatalogue?.()}</View>
        </View>
      </View>
    </ScreenStage>
  );
}

/** The fixture's scene: what a game's editor passes into the panes. */
const scene = [
  { name: "Lighthouse", depth: 0, icon: "home" },
  { name: "Lantern_03", depth: 1, icon: "fire", selected: true },
  { name: "Beam_Light", depth: 1, icon: "bolt" },
  { name: "Keeper's House", depth: 0, icon: "home" },
  { name: "Dock", depth: 0, icon: "map" },
  { name: "Ship_Gull", depth: 1, icon: "flag" },
  { name: "Crate_Stack", depth: 1, icon: "bag" },
  { name: "Cliff_Rocks", depth: 0, icon: "gem" },
];
const fields = [
  { section: "Transform", rows: [["Position", "12.0  4.5  -3.2"], ["Rotation", "0  90  0"], ["Scale", "1.0  1.0  1.0"]] },
  { section: "Light", rows: [["Colour", "Warm amber"], ["Intensity", "3.2"], ["Range", "18 m"]] },
];
const catalogue = ["Lantern", "Torch", "Crate", "Barrel", "Fence", "Tree", "Rock", "Banner"];
const propIcons = ["fire", "fire", "bag", "drop", "shield", "tree", "gem", "flag"];

export const fixtures: Record<string, Partial<CreatorToolsScreenProps>> = {
  default: {
    dirty: true,
    panel: "inspector",
    playing: false,
    selected: "Lantern_03",
    tool: "move",
    treePanelHierarchy: () => (
      <View class="flex-col gap-xxs">
        <For each={scene}>
          {(n) => (
            <View class={`flex-row items-center gap-sm py-xs px-sm rounded-control ${n().selected ? "bg-accent/20 inset-ring-hairline inset-ring-accent" : ""} ${n().depth ? "ms-lg" : ""}`}>
              <Icon class={`size-icon-sm ${n().selected ? "text-accent" : "text-fg-muted"}`} name={n().icon} />
              <Text class={`text-sm ${n().selected ? "font-bold text-fg" : "text-fg-muted"}`}>{n().name}</Text>
            </View>
          )}
        </For>
      </View>
    ),
    scrollInspector: () => (
      <View class="flex-col gap-md pt-sm">
        <For each={fields}>
          {(f) => (
            <View class="flex-col gap-xs">
              <Text class="text-sm font-bold text-gold">{f().section}</Text>
              <For each={f().rows}>
                {(r) => (
                  <View class="flex-row items-center justify-between gap-sm">
                    <Text class="text-sm text-fg-muted">{r()[0]}</Text>
                    <View class={`px-sm py-xxs rounded-control ${packClass("Well", "frame")}`}>
                      <Text class="text-sm tabular-nums text-fg">{r()[1]}</Text>
                    </View>
                  </View>
                )}
              </For>
            </View>
          )}
        </For>
      </View>
    ),
    cataloguePanelCatalogue: () => (
      <View class="flex-row flex-wrap gap-sm pt-sm">
        <For each={catalogue}>
          {(name, i) => (
            <View class={`flex-col items-center justify-center gap-xs size-xxl ${packClass("Tile", "frame")}`}>
              <Icon class="size-lg text-gold" name={propIcons[i()]!} />
              <Text class="text-sm text-fg">{name()}</Text>
            </View>
          )}
        </For>
      </View>
    ),
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Exit"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"creator-tools","layer":"menu","focus":"","under":"none","input":"all","pause":false,"capture":true,"remember":true,"back":"exit"} as const;
