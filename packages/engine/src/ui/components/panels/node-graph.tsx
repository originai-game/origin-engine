import { og } from "@origingame/engine";
import { For, Icon, Line, Show, Text, View, ViewportPrimitive, createMemo, createSignal, packClass, t, type UiEvent, type UiNode, type ViewportValue } from "@origingame/engine/ui";
import { Pressable } from "../../controls/pressable";
import "./node-graph.en.strings.ts";

export interface NodeGraphProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Stable probe target for the viewport group. */
  id?: string | undefined;
  /** Game-owned scale about the centre, a multiplier; default 1 (0 is also 1). */
  zoom?: number | undefined;
  /** Game-owned absolute horizontal offset in UI pixels; default 0. */
  panX?: number | undefined;
  /** Game-owned absolute vertical offset in UI pixels; default 0. */
  panY?: number | undefined;
  /** Smallest zoom a request may ask for; default 0.25. */
  minZoom?: number | undefined;
  /** Largest zoom a request may ask for; default 4. */
  maxZoom?: number | undefined;
  /** One arrow pans this many UI pixels; default 48. */
  panStep?: number | undefined;
  /** Drag, wheel, pinch, keys and semantic pan/zoom request this value. Pass it back as panX/panY/zoom. No callback makes the viewport read-only, not its nodes. */
  onViewportChange?: ((event: UiEvent, value: ViewportValue) => void) | undefined;
  /** The nodes: each { id, x, y, label, icon, state, shape, team }, x and y their centres in graph units; label the caption beneath; icon an atlas icon; state available, locked, active, done or current (a rim and a dim as well as a colour); shape circle, square, hex or diamond (anything else is a circle); team ally, enemy or empty (pair a side with a shape, so sides are not told by colour alone). */
  nodes: ReadonlyArray<{ id: string; x: number; y: number; label: string; icon: string; state: string; shape: string; team: string }>;
  /** The links under the nodes: each { id, points, active }, points x, y pairs in graph units (og.flow.chart's link points, or the game's own curve sampled), active a path taken. */
  links: ReadonlyArray<{ id: string; points: readonly number[]; active: boolean }>;
  /** Logical extent [x, y, width, height]. Each axis fits independently, reserving measured node/caption boxes. Oversized graphs pan rather than shrink text. */
  view: readonly [number, number, number, number];
  /** The selected node's id: ringed in the focus colour; omitted or empty is none. */
  selected?: string;
  /** What a screen reader calls it; empty is Graph. */
  name?: string;
  /** A node was pressed (a locked one too: the game says why it is closed): the event and the node's id. */
  onPick?: (e: UiEvent, id: string) => void;
}

/**
 * A map of connected nodes the player can pick from: a skill tree, a route or
 * mission map, a tech tree, given as nodes with states and the links between
 * them. Drawn in a recess: links as lines (gilt where taken) under the nodes,
 * each an outlined slot (locked sunk, available steel, done gilt, the
 * current one pulsing), captioned beneath. The view
 * fits each axis around the measured node and caption boxes. Captions reserve
 * their word-minimum width; a graph too large for readable text pans instead
 * of compressing boxes into each other. Nodes and link samples use the same
 * piecewise coordinate mapping. Zoom and pan are the
 * game's, requested through onViewportChange by drag, wheel, pinch, keys
 * or semantic pan/zoom. Reports pick (a node's id).
 *
 * Also known as: skill tree, tech tree, talent tree, world map, level map, route map, mission map, dialogue tree.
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
      class={`@container/node-graph-body relative @Layout.viewport self-stretch overflow-hidden ${packClass("NodeGraph", "viewport")} ${props.class ?? ""}`}
      label={props.name || t("component.node-graph.name")}
      valueText={t("component.node-graph.zoom", { zoom: props.zoom || 1, x: props.panX ?? 0, y: props.panY ?? 0 })}
    >
      <View class="absolute inset-0 pointer-events-none items-center justify-center overflow-hidden">
        <View class="absolute size-7xl rounded-full border border-border/25" />
        <View class="absolute size-5xl rounded-full border border-border/20" />
      </View>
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
              <Line class={`absolute inset-0 size-full ${packClass("NodeGraph", "link")}`} points={l().points.map((p, i) => i % 2 ? fit().y.project(p) : fit().x.project(p))} viewBox={[fit().x.extent, fit().y.extent]} data-active={l().active} />
            )}
          </For>
          <For each={props.nodes} key={(n) => n.id}>
            {(n) => (
              <View
                class="group/node absolute items-center w-min min-w-art max-w-action px-1 pb-2 gap-y-1"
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
                <View class="size-art @max-reflow/node-graph-body:size-icon-art @Layout.content items-center justify-center" onLayout={(e) => { if (e.bounds) body.set(e.bounds.height); }}>
                  <Pressable
                    class={`relative size-slot p-0 @max-reflow/node-graph-body:size-control @Layout.content flex-row items-center justify-center ${packClass("NodeGraph", "node")}`}
                    label={n().label}
                    valueText={n().state}
                    selected={n().id === props.selected}
                    onPress={(e) => props.onPick?.(e, n().id)}
                  >
                    <Show when={n().shape === "hex"}>
                      <View class={`absolute inset-0 ${packClass("NodeGraph", "hex-fill")}`} />
                      <Line class={`absolute inset-0 size-full ${packClass("NodeGraph", "hex-edge")}`} points={[50, 2, 92, 26, 92, 74, 50, 98, 8, 74, 8, 26]} closed viewBox={[100, 100]} />
                    </Show>
                    <Icon class={`size-icon-xl @max-reflow/node-graph-body:size-icon ${packClass("NodeGraph", "node-icon", n().team ? undefined : "locked")}`} name={n().icon} />
                  </Pressable>
                </View>
                <Text class={`self-stretch text-center ${packClass("NodeGraph", "label")} break-words ${packClass("NodeGraph", "caption")}`}>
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
  default: {"view":[0,0,600,320],"zoom":1,"panX":0,"panY":0,"selected":"sunder","name":"","links":[{"id":"a","points":[40,180,105,180,105,80,170,80],"active":true},{"id":"b","points":[40,180,105,180,105,280,170,280],"active":true},{"id":"c","points":[170,80,235,80,235,30,300,30],"active":false},{"id":"d","points":[170,80,235,80,235,140,300,140],"active":false},{"id":"e","points":[170,280,235,280,235,280,300,280],"active":true},{"id":"f","points":[300,30,365,30,365,80,430,80],"active":false},{"id":"g","points":[300,140,365,140,365,80,430,80],"active":false},{"id":"h","points":[300,280,365,280,365,280,430,280],"active":false},{"id":"i","points":[430,80,495,80,495,180,560,180],"active":false},{"id":"j","points":[430,280,495,280,495,180,560,180],"active":false}],"nodes":[{"id":"root","x":40,"y":180,"label":"Strength","icon":"sword","state":"done","shape":"circle","team":""},{"id":"cleave","x":170,"y":80,"label":"Cleave","icon":"bolt","state":"done","shape":"hex","team":""},{"id":"guard","x":170,"y":280,"label":"Guard","icon":"shield","state":"active","shape":"square","team":"ally"},{"id":"whirl","x":300,"y":30,"label":"Whirlwind","icon":"fire","state":"available","shape":"hex","team":""},{"id":"sunder","x":300,"y":140,"label":"Sunder","icon":"sword","state":"available","shape":"circle","team":""},{"id":"bulwark","x":300,"y":280,"label":"Bulwark","icon":"shield","state":"current","shape":"square","team":"ally"},{"id":"rage","x":430,"y":80,"label":"Berserk","icon":"fire","state":"locked","shape":"diamond","team":"enemy"},{"id":"aegis","x":430,"y":280,"label":"Aegis","icon":"crown","state":"locked","shape":"circle","team":""},{"id":"ascend","x":560,"y":180,"label":"Ascendant","icon":"star","state":"locked","shape":"hex","team":""}]},
  zoomed: {"view":[0,0,360,240],"zoom":1.6,"panX":-120,"panY":40,"selected":"","name":"","links":[{"id":"a","points":[40,120,180,60],"active":true},{"id":"c","points":[180,60,320,120],"active":false}],"nodes":[{"id":"root","x":40,"y":120,"label":"Strength","icon":"sword","state":"current","shape":"circle","team":""},{"id":"cleave","x":180,"y":60,"label":"Cleave","icon":"bolt","state":"available","shape":"circle","team":""},{"id":"rage","x":320,"y":120,"label":"Rage","icon":"fire","state":"locked","shape":"circle","team":""}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"pick":"Pick a node","zoom":"Zoom","pan":"Pan"} as const;
