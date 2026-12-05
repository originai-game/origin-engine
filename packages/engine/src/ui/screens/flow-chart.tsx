import { Show, Text, type UiEvent, type ViewportValue, View, packClass, t } from "@origingame/engine/ui";
import { NodeGraph } from "../components/panels/node-graph";
import { Button } from "../controls/button";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./flow-chart.en.strings.ts";

export interface FlowChartScreenProps {
  /** Stable probe target for the chart's viewport group. */
  id?: string | undefined;
  /** Smallest zoom a request may ask for, a multiplier; default 0.25. */
  minZoom?: number | undefined;
  /** Largest zoom a request may ask for, a multiplier; default 4. */
  maxZoom?: number | undefined;
  /** One arrow pans this many UI pixels; default 48. */
  panStep?: number | undefined;
  /** Drag, wheel, pinch, keys and semantic pan/zoom request this game-owned viewport. Pass it back as panX/panY/zoom. Absent: the chart cannot be moved. */
  onViewportChange?: ((event: UiEvent, value: ViewportValue) => void) | undefined;
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** og.flow.chart's nodes as NodeGraph's: keyed rows of { id (the node), x, y, label, icon, state, shape, team }. state: current (where the flow is), done (a segment seen), locked (not seen); an ending's shape diamond, a chapter's square, the rest circle. */
  nodes: ReadonlyArray<{ id: string; x: number; y: number; label: string; icon: string; state: string; shape: string; team: string }>;
  /** og.flow.chart's links as NodeGraph's: keyed rows of { id, points, active }, points the link's FlowChartLink.points, active a choice the player has taken. */
  links: ReadonlyArray<{ id: string; points: readonly number[]; active: boolean }>;
  /** The chart's extent, [0, 0, chart.width, chart.height] from og.flow.chart. */
  view: readonly [number, number, number, number];
  /** NodeGraph's zoom, a multiplier about the centre (0 reads as 1), kept by the game from onViewportChange. */
  zoom: number;
  /** NodeGraph's pan across, in UI pixels. */
  panX: number;
  /** NodeGraph's pan down, in UI pixels. */
  panY: number;
  /** The node picked (its id); empty is none. */
  selected: string;
  /** What the picked node is, as the game words it (its chapter, or Not seen yet); empty hides the panel. */
  detail: string;
  /** The picked node can be played from (a chapter the player has saved at): Play from here takes presses. */
  canPlay: boolean;
  /** Fires when a node is pressed, with its id; the game writes `selected` and `detail` back. */
  onPick?: (e: UiEvent, id: string) => void;
  /** Fires on Play from here while `canPlay`: play from the picked node. */
  onPlay?: (e: UiEvent) => void;
  /** Fires on the Back hint or the `back` action. */
  onBack?: (e: UiEvent) => void;
}

/**
 * Maps the story's branches so the player can see what they have seen and
 * replay from a node: given og.flow.chart's nodes and links, the pick and its detail.
 * The story so far over the dimmed flow: a band with Back and the title,
 * the chart of flow nodes (seen ones done, the one playing current, the
 * rest locked), and the picked node on a plate lit in the accent, its words
 * beside Play from here, which drops under them where the plate is narrow.
 *
 * Also known as: story map, branch map, flowchart, story tree, route map, decision tree, scene select.
 */
export function FlowChartScreen(props: FlowChartScreenProps) {
  return (
    <ScreenStage stageClass="@container/flow-chart-stage"
      screen="flow-chart"
      glass
      class={props.class}
      mainClass="@container/flow-chart-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <ScreenHeader
          title={t("screen.flow-chart.title")}
        />
      )}
      footer={() => (
        <View class="flex-col w-full gap-sm">
        <Show when={props.detail !== ""}>
        <View class={`flex-row flex-wrap items-center gap-x-lg gap-y-sm @Layout.content ${packClass("Plate", "frame")}`}>
          <View class="@Layout.viewport w-4xl gap-y-0.5">
            <Text class="text-sm font-bold text-accent-ink">{t("screen.flow-chart.selected")}</Text>
            <Text class="text-xl font-semibold leading-snug">{props.detail}</Text>
          </View>
          <Button variant="primary" class="ms-auto min-w-action @max-reflow/flow-chart-body:@Layout.break" disabled={!props.canPlay} onPress={(e) => { if (props.canPlay) props.onPlay?.(e); }}>
            <Text>{t("screen.flow-chart.play")}</Text>
          </Button>
        </View>
        </Show>
        <ScreenFooter hints={[{ action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) }]} />
        </View>
      )}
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
  default: {"view":[0,0,720,360],"zoom":1,"panX":0,"panY":0,"selected":"hall","detail":"Chapter 2 \u00b7 The hall","canPlay":true,"links":[{"id":"a","points":[60,60,93.2,60,119.4,60,140.9,60,160,60,179.1,60,200.6,60,226.8,60,260,60],"active":true},{"id":"b","points":[60,60,93.2,65.2,119.4,78.8,140.9,98,160,120,179.1,142,200.6,161.2,226.8,174.8,260,180],"active":false},{"id":"c","points":[260,60,293.2,60,319.4,60,340.9,60,360,60,379.1,60,400.6,60,426.8,60,460,60],"active":true},{"id":"d","points":[260,60,293.2,65.2,319.4,78.8,340.9,98,360,120,379.1,142,400.6,161.2,426.8,174.8,460,180],"active":false},{"id":"e","points":[460,60,493.2,60,519.4,60,540.9,60,560,60,579.1,60,600.6,60,626.8,60,660,60],"active":false},{"id":"f","points":[260,180,285,185.2,310,198.8,335,218,360,240,385,262,410,281.2,435,294.8,460,300],"active":false},{"id":"g","points":[460,180,485,185.2,510,198.8,535,218,560,240,585,262,610,281.2,635,294.8,660,300],"active":false},{"id":"h","points":[460,180,485,180,510,180,535,180,560,180,585,180,610,180,635,180,660,180],"active":false}],"nodes":[{"id":"start","x":60,"y":60,"label":"Kitchen","icon":"flag","state":"done","shape":"square","team":""},{"id":"hall","x":260,"y":60,"label":"Hall","icon":"play","state":"done","shape":"square","team":""},{"id":"wait","x":260,"y":180,"label":"Wait","icon":"clock","state":"locked","shape":"circle","team":""},{"id":"brave","x":460,"y":60,"label":"Stairs","icon":"play","state":"current","shape":"circle","team":""},{"id":"shy","x":460,"y":180,"label":"Cellar","icon":"lock","state":"locked","shape":"circle","team":""},{"id":"end","x":660,"y":60,"label":"Dawn","icon":"crown","state":"locked","shape":"diamond","team":""},{"id":"tide","x":460,"y":300,"label":"Low tide","icon":"drop","state":"locked","shape":"circle","team":""},{"id":"drowned","x":660,"y":300,"label":"Drowned","icon":"skull","state":"locked","shape":"diamond","team":""},{"id":"keeper","x":660,"y":180,"label":"Keeper","icon":"key","state":"locked","shape":"diamond","team":""}]},
  unseen: {"view":[0,0,720,360],"zoom":1,"panX":0,"panY":0,"selected":"shy","detail":"Not seen yet","canPlay":false,"links":[],"nodes":[]},
  none: {"view":[0,0,720,360],"zoom":1,"panX":0,"panY":0,"selected":"","detail":"","canPlay":false,"links":[],"nodes":[]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"pick":"Pick a node","play":"Play from here","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"flow-chart","layer":"menu","focus":"","under":"dim","input":"menu","pause":true,"capture":true,"remember":true,"back":"pop"} as const;
