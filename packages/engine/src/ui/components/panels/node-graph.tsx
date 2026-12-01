import { og } from "@origingame/engine";
import { For, Icon, Line, Show, Text, View, ViewportPrimitive, createMemo, createSignal, packClass, t, type UiEvent, type UiNode, type ViewportValue } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import "./node-graph.en.strings.ts";

export interface NodeGraphProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Stable probe target for the viewport group. */
  id?: string | undefined;
  /** Game-owned scale about the centre; default 1. */
  zoom?: number | undefined;
  /** Game-owned absolute offsets in UI pixels; default 0. */
  panX?: number | undefined;
  panY?: number | undefined;
  /** Zoom bounds; defaults 0.25 and 4. */
  minZoom?: number | undefined;
  maxZoom?: number | undefined;
  /** One arrow pans this many UI pixels; default 48. */
  panStep?: number | undefined;
  /** Drag, wheel, pinch, keys and semantic pan/zoom request this value. Pass it back as panX/panY/zoom. No callback makes the viewport read-only, not its nodes. */
  onViewportChange?: ((event: UiEvent, value: ViewportValue) => void) | undefined;
  /** The nodes: each { id, x, y, label, icon, state, shape, team }, x and y their centres in graph units; state available, locked, active, done or current (a rim and a dim as well as a colour); shape circle, square, hex or diamond; team ally, enemy or empty (pair a side with a shape, so sides are not told by colour alone). */
  nodes: ReadonlyArray<{ id: string; x: number; y: number; label: string; icon: string; state: string; shape: string; team: string }>;
  /** The links under the nodes: each { id, points, active }, points x, y pairs in graph units (og.flow.chart's link points, or the game's own curve sampled), active a path taken. */
  links: ReadonlyArray<{ id: string; points: readonly number[]; active: boolean }>;
  /** Logical extent [x, y, width, height]. Each axis fits independently, reserving measured node/caption boxes. Oversized graphs pan rather than shrink text. */
  view: readonly [number, number, number, number];
  /** The selected node's id: ringed in the focus colour. */
  selected?: string;
  /** What a screen reader calls it; empty is Graph. */
  name?: string;
  /** A node was pressed (a locked one too: the game says why it is closed). */
  onPick?: (e: UiEvent, id: string) => void;
}

/**
 * A graph on the HUD's smoked glass: links as lines (lit where taken) under
 * nodes on plates, each captioned beneath on a chip of the well. The view
 * fits each axis around the measured node and caption boxes. Captions reserve
 * their word-minimum width; a graph too large for readable text pans instead
 * of compressing boxes into each other. Nodes and link samples use the same
 * piecewise coordinate mapping. Zoom and pan are the
 * game's, requested through onViewportChange by drag, wheel, pinch, keys
 * or semantic pan/zoom. Reports pick (a node's id).
 */
export function NodeGraph(props: NodeGraphProps) {
  let node: UiNode | undefined;
  const v = () => props.view;
  const room = createSignal({ width: 0, height: 0 });
  const body = createSignal(0);
  const sizes = createSignal<ReadonlyMap<string, { width: number; height: number }>>(new Map());
  const fit = createMemo(() => {
    const boxes = props.nodes.map(n => ({ ...n, width: sizes().get(n.id)?.width ?? 0, height: sizes().get(n.id)?.height ?? 0 }));
    const x = fitAxis(boxes.map(n => ({ at: n.x, before: n.width / 2, after: n.width / 2 })), v()[0], v()[2], room().width);
    const y = fitAxis(boxes.map(n => ({ at: n.y, before: body() / 2, after: n.height - body() / 2 })), v()[1], v()[3], room().height);
    return { x, y };
  });
  const measure = (id: string, e: UiEvent) => {
    const b = e.bounds;
    const old = sizes().get(id);
    if (b && (b.width !== old?.width || b.height !== old?.height)) {
      sizes.set(new Map(sizes()).set(id, { width: b.width, height: b.height }));
    }
  };
  return (
    <ViewportPrimitive.Root
      id={props.id} panX={props.panX} panY={props.panY} zoom={props.zoom}
      minZoom={props.minZoom} maxZoom={props.maxZoom} panStep={props.panStep}
      onViewportChange={props.onViewportChange}
      ref={(value) => { node = value; }}
      origin={(world) => {
        const rect = node && og.ui.nodeRect(world, node.id);
        return rect ? [rect.x + rect.width / 2, rect.y + rect.height / 2] : [0, 0];
      }}
      class={`@container/node-graph-body relative @Layout.viewport self-stretch overflow-hidden rounded-panel bg-glass inset-ring-hairline inset-ring-border ${props.class ?? ""}`}
      label={props.name || t("component.node-graph.name")}
      valueText={t("component.node-graph.zoom", { zoom: props.zoom || 1, x: props.panX ?? 0, y: props.panY ?? 0 })}
    >
      <View class="absolute inset-section @max-reflow/node-graph-body:inset-xl items-center justify-center" onLayout={(e) => {
        const b = e.bounds;
        if (b && (b.width !== room().width || b.height !== room().height)) room.set({ width: b.width, height: b.height });
      }}>
        <View
          class="relative @Layout.content"
          style={{ width: `${fit().x.extent}px`, height: `${fit().y.extent}px`, translate: `${props.panX ?? 0}px ${props.panY ?? 0}px`, scale: `${props.zoom || 1}` }}
        >
          <For each={props.links} key={(l) => l.id}>
            {(l) => (
              <Line class="absolute inset-0 size-full stroke-2 stroke-rim data-active:stroke-hud-accent data-active:stroke-3" points={l().points.map((p, i) => i % 2 ? fit().y.project(p) : fit().x.project(p))} viewBox={[fit().x.extent, fit().y.extent]} data-active={l().active} />
            )}
          </For>
          <For each={props.nodes} key={(n) => n.id}>
            {(n) => (
              <View
                class="group/node absolute items-center w-min min-w-slot max-w-action px-1 pb-2 gap-y-1"
                style={{ left: `${fit().x.project(n().x) - (sizes().get(n().id)?.width ?? 0) / 2}px`, top: `${fit().y.project(n().y) - body() / 2}px` }}
                onLayout={(e) => measure(n().id, e)}
                data-locked={n().state === "locked"}
                data-active={n().state === "active"}
                data-done={n().state === "done"}
                data-current={n().state === "current"}
                data-selected={n().id === props.selected}
                data-ringed={n().id === props.selected && n().shape !== "hex"}
                data-ally={n().team === "ally"}
                data-enemy={n().team === "enemy"}
                data-diamond={n().shape === "diamond"}
                data-square={n().shape === "square"}
                data-hex={n().shape === "hex"}
              >
                <View class="size-slot @max-reflow/node-graph-body:size-icon-art @Layout.content items-center justify-center" onLayout={(e) => { if (e.bounds) body.set(e.bounds.height); }}>
                  <Button variant="ghost"
                    class="relative size-icon-art p-0 @max-reflow/node-graph-body:size-control @Layout.content items-center justify-center rounded-full bg-well border-regular border-border text-fg group-data-square/node:rounded-field group-data-diamond/node:rounded-control group-data-diamond/node:rotate-45 group-data-hex/node:rounded-none group-data-hex/node:bg-transparent group-data-hex/node:border-transparent group-data-done/node:border-success group-data-active/node:border-hud-accent group-data-current/node:border-hud-accent group-data-locked/node:text-fg-subtle group-data-ally/node:bg-info group-data-ally/node:text-info-fg group-data-enemy/node:bg-danger group-data-enemy/node:text-danger-fg group-data-ringed/node:border-focus group-data-ringed/node:border-thick"
                    label={n().label}
                    valueText={n().state}
                    selected={n().id === props.selected}
                    onPress={(e) => props.onPick?.(e, n().id)}
                  >
                    <Show when={n().shape === "hex"}>
                      <View class="absolute inset-0 rounded-full bg-well group-data-ally/node:bg-info group-data-enemy/node:bg-danger" />
                      <Line class="absolute inset-0 size-full stroke-2 stroke-rim group-data-done/node:stroke-success group-data-active/node:stroke-hud-accent group-data-current/node:stroke-hud-accent group-data-selected/node:stroke-focus group-data-selected/node:stroke-3" points={[50, 2, 92, 26, 92, 74, 50, 98, 8, 74, 8, 26]} closed viewBox={[100, 100]} />
                    </Show>
                    <Icon class={`size-icon-lg @max-reflow/node-graph-body:size-icon group-data-diamond/node:-rotate-45 ${n().team ? "" : "group-data-locked/node:opacity-dim"}`} name={n().icon} />
                  </Button>
                </View>
                <Text class={`self-stretch text-center text-xs font-semibold break-words ${packClass("NodeGraph", "caption")}`}>
                  {n().label}
                </Text>
              </View>
            )}
          </For>
        </View>
      </View>
    </ViewportPrimitive.Root>
  );
}

/** Reserve the largest before/after footprint at each logical coordinate,
 * then distribute only spare room by graph distance. Link samples take the
 * same monotone mapping as node centres, including curves between rows. */
function fitAxis(boxes: readonly { at: number; before: number; after: number }[], start: number, span: number, available: number) {
  const groups = new Map<number, { at: number; before: number; after: number; position: number }>();
  for (const box of boxes) {
    const old = groups.get(box.at);
    groups.set(box.at, { at: box.at, before: Math.max(old?.before ?? 0, box.before), after: Math.max(old?.after ?? 0, box.after), position: 0 });
  }
  const tracks = [...groups.values()].sort((a, b) => a.at - b.at);
  const minimum = tracks.reduce((sum, b) => sum + b.before + b.after, 0);
  const extent = Math.max(available, minimum, 1);
  const scale = (extent - minimum) / Math.max(span, 1);
  let edge = 0, previous = start;
  for (const track of tracks) {
    track.position = edge + track.before + Math.max(track.at - previous, 0) * scale;
    edge = track.position + track.after;
    previous = track.at;
  }
  const project = (value: number): number => {
    const next = tracks.findIndex(b => b.at >= value);
    const right = tracks[next];
    const left = tracks[next < 0 ? tracks.length - 1 : next - 1];
    if (!left) return right ? right.position + (value - right.at) * scale : (value - start) * scale;
    if (!right) return left.position + (value - left.at) * scale;
    return left.position + (right.position - left.position) * (value - left.at) / (right.at - left.at);
  };
  return { extent, project };
}

export const fixtures: Record<string, Partial<NodeGraphProps>> = {
  default: {"view":[0,0,360,240],"zoom":1,"panX":0,"panY":0,"selected":"cleave","name":"","links":[{"id":"a","points":[40,120,70,118,100,108,130,86,155,68,180,60],"active":true},{"id":"b","points":[40,120,70,122,100,132,130,154,155,172,180,180],"active":false},{"id":"c","points":[180,60,320,120],"active":false}],"nodes":[{"id":"root","x":40,"y":120,"label":"Strength","icon":"sword","state":"done","shape":"circle","team":""},{"id":"cleave","x":180,"y":60,"label":"Cleave","icon":"bolt","state":"available","shape":"hex","team":""},{"id":"guard","x":180,"y":180,"label":"Guard","icon":"shield","state":"active","shape":"square","team":"ally"},{"id":"rage","x":320,"y":120,"label":"Rage","icon":"fire","state":"locked","shape":"diamond","team":"enemy"}]},
  zoomed: {"view":[0,0,360,240],"zoom":1.6,"panX":-120,"panY":40,"selected":"","name":"","links":[{"id":"a","points":[40,120,180,60],"active":true},{"id":"c","points":[180,60,320,120],"active":false}],"nodes":[{"id":"root","x":40,"y":120,"label":"Strength","icon":"sword","state":"current","shape":"circle","team":""},{"id":"cleave","x":180,"y":60,"label":"Cleave","icon":"bolt","state":"available","shape":"circle","team":""},{"id":"rage","x":320,"y":120,"label":"Rage","icon":"fire","state":"locked","shape":"circle","team":""}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"pick":"Pick a node","zoom":"Zoom","pan":"Pan"} as const;
