import { Icon, Text, type UiEvent, type ViewportValue, View, packClass, t } from "@origingame/engine/ui";
import { NodeGraph } from "../components/panels/node-graph";
import { Button } from "../controls/button";
import { ScreenStage } from "../layout/screen-stage";
import "./flow-chart.en.strings.ts";

export interface FlowChartScreenProps {
  /** Stable probe target for the chart's viewport group. */
  id?: string | undefined;
  /** Zoom bounds; defaults 0.25 and 4. */
  minZoom?: number | undefined;
  maxZoom?: number | undefined;
  /** One arrow pans this many UI pixels; default 48. */
  panStep?: number | undefined;
  /** Drag, wheel, pinch, keys and semantic pan/zoom request this game-owned viewport. Pass it back as panX/panY/zoom. */
  onViewportChange?: ((event: UiEvent, value: ViewportValue) => void) | undefined;
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** og.flow.chart's nodes as NodeGraph's: keyed rows of { id (the node), x, y, label, icon, state, shape, team }. state: current (where the flow is), done (a segment seen), locked (not seen); an ending's shape diamond, a chapter's square, the rest circle. */
  nodes: ReadonlyArray<{ id: string; x: number; y: number; label: string; icon: string; state: string; shape: string; team: string }>;
  /** og.flow.chart's links as NodeGraph's: keyed rows of { id, points, active }, points the link's FlowChartLink.points, active a choice the player has taken. */
  links: ReadonlyArray<{ id: string; points: readonly number[]; active: boolean }>;
  /** The chart's extent, [0, 0, chart.width, chart.height] from og.flow.chart. */
  view: readonly [number, number, number, number];
  /** NodeGraph's zoom, kept by the game from onViewportChange. */
  zoom: number;
  /** NodeGraph's pan across. */
  panX: number;
  /** NodeGraph's pan down. */
  panY: number;
  /** The node picked (its id); empty is none. */
  selected: string;
  /** What the picked node is, as the game words it (its chapter, or Not seen yet); empty hides the panel. */
  detail: string;
  /** The picked node can be played from (a chapter the player has saved at). */
  canPlay: boolean;
  /** A node was picked: its id. */
  onPick?: (e: UiEvent, id: string) => void;
  /** Play from the picked node. */
  onPlay?: (e: UiEvent) => void;
  onBack?: (e: UiEvent) => void;
}

/**
 * The story so far over the dimmed flow: a band with Back and the title,
 * the chart of flow nodes (seen ones done, the one playing current, the
 * rest locked), and the picked node on a plate lit in the accent, its words
 * beside Play from here, which drops under them where the plate is narrow.
 */
export function FlowChartScreen(props: FlowChartScreenProps) {
  return (
    <ScreenStage stageClass="@container/flow-chart-body"
      screen="flow-chart"
      glass
      class={props.class}
      mainClass="@container/flow-chart-body grow shrink basis-0 min-h-0"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <View class="flex-row items-baseline gap-x-4 p-0 @max-reflow/flow-chart-body:flex-wrap @max-reflow/flow-chart-body:gap-y-1">
          <Button class="@max-reflow/flow-chart-body:-ml-2" onPress={(e) => props.onBack?.(e)}>
            <View class="flex-row items-center gap-x-1">
              <Icon class="size-4 rtl:-scale-x-100 rtl:scale-y-100 shrink" name="chevronLeft" />
              <Text class="shrink">{t("screen.common.back")}</Text>
            </View>
          </Button>
          <Text class={`font-display text-display-lg font-bold leading-tight tracking-xs grow shrink m-0 @max-reflow/flow-chart-body:text-3xl @max-reflow/flow-chart-body:basis-full ${packClass("FlowChart", "heading")}`}>
            {t("screen.flow-chart.title")}
          </Text>
        </View>
      )}
      footer={props.detail !== "" ? () => (
        <View class={`flex-row flex-wrap items-center gap-x-4 gap-y-2 py-3 px-4 shrink-0 ${packClass("Plate", "frame")}`}>
          <View class="grow shrink basis-50 min-w-0 gap-y-0.5">
            <Text class="text-sm font-bold uppercase tracking-wide text-accent-ink">{t("screen.flow-chart.selected")}</Text>
            <Text class="text-xl font-semibold leading-snug">{props.detail}</Text>
          </View>
          <Button variant="primary" class="ml-auto min-w-45 @max-reflow/flow-chart-body:basis-full" disabled={!props.canPlay} onPress={(e) => { if (props.canPlay) props.onPlay?.(e); }}>
            <Text>{t("screen.flow-chart.play")}</Text>
          </Button>
        </View>
      ) : undefined}
    >
      <NodeGraph
        id={props.id}
        nodes={props.nodes}
        links={props.links}
        view={props.view}
        zoom={props.zoom}
        panX={props.panX}
        panY={props.panY}
        selected={props.selected}
        name={t("screen.flow-chart.title")}
        onPick={(e, id) => props.onPick?.(e, id)}
        minZoom={props.minZoom} maxZoom={props.maxZoom} panStep={props.panStep}
        onViewportChange={props.onViewportChange}
      />
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<FlowChartScreenProps>> = {
  default: {"view":[0,0,720,360],"zoom":1,"panX":0,"panY":0,"selected":"hall","detail":"Chapter 2 · The hall","canPlay":true,"links":[{"id":"a","points":[60,60,93.2,60,119.4,60,140.9,60,160,60,179.1,60,200.6,60,226.8,60,260,60],"active":true},{"id":"b","points":[60,60,93.2,65.2,119.4,78.8,140.9,98,160,120,179.1,142,200.6,161.2,226.8,174.8,260,180],"active":false},{"id":"c","points":[260,60,293.2,60,319.4,60,340.9,60,360,60,379.1,60,400.6,60,426.8,60,460,60],"active":true},{"id":"d","points":[260,60,293.2,65.2,319.4,78.8,340.9,98,360,120,379.1,142,400.6,161.2,426.8,174.8,460,180],"active":false},{"id":"e","points":[460,60,493.2,60,519.4,60,540.9,60,560,60,579.1,60,600.6,60,626.8,60,660,60],"active":false}],"nodes":[{"id":"start","x":60,"y":60,"label":"Kitchen","icon":"flag","state":"done","shape":"square","team":""},{"id":"hall","x":260,"y":60,"label":"Hall","icon":"play","state":"done","shape":"square","team":""},{"id":"wait","x":260,"y":180,"label":"Wait","icon":"clock","state":"locked","shape":"circle","team":""},{"id":"brave","x":460,"y":60,"label":"Stairs","icon":"play","state":"current","shape":"circle","team":""},{"id":"shy","x":460,"y":180,"label":"Cellar","icon":"lock","state":"locked","shape":"circle","team":""},{"id":"end","x":660,"y":60,"label":"Dawn","icon":"crown","state":"locked","shape":"diamond","team":""}]},
  unseen: {"view":[0,0,720,360],"zoom":1,"panX":0,"panY":0,"selected":"shy","detail":"Not seen yet","canPlay":false,"links":[],"nodes":[]},
  none: {"view":[0,0,720,360],"zoom":1,"panX":0,"panY":0,"selected":"","detail":"","canPlay":false,"links":[],"nodes":[]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"pick":"Pick a node","play":"Play from here","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-chart","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
