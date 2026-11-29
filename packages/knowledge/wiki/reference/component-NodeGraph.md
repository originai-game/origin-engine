<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-NodeGraph"></a>
### `NodeGraph`

A graph on the HUD's smoked glass: links as lines (lit where taken) under nodes on plates, each captioned beneath on a chip of the well. The view fits each axis around the measured node and caption boxes. Captions reserve their word-minimum width; a graph too large for readable text pans instead of compressing boxes into each other. Nodes and link samples use the same piecewise coordinate mapping. Zoom and pan are the game's, requested through onViewportChange by drag, wheel, pinch, keys or semantic pan/zoom. Reports pick (a node's id).

`import { NodeGraph } from "@origingame/engine/ui/components"` (kit `panels`, `packages/engine/src/ui/components/panels/node-graph.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | Stable probe target for the viewport group. |
| `zoom?` | `number \| undefined` | Game-owned scale about the centre; default 1. |
| `panX?` | `number \| undefined` | Game-owned absolute offsets in UI pixels; default 0. |
| `panY?` | `number \| undefined` |  |
| `minZoom?` | `number \| undefined` | Zoom bounds; defaults 0.25 and 4. |
| `maxZoom?` | `number \| undefined` |  |
| `panStep?` | `number \| undefined` | One arrow pans this many UI pixels; default 48. |
| `onViewportChange?` | `((event: UiEvent, value: ViewportValue) => void) \| undefined` | Drag, wheel, pinch, keys and semantic pan/zoom request this value. Pass it back as panX/panY/zoom. No callback makes the viewport read-only, not its nodes. |
| `nodes` | `ReadonlyArray<{ id: string; x: number; y: number; label: string; icon: string; state: string; shape: string; team: string }>` | The nodes: each { id, x, y, label, icon, state, shape, team }, x and y their centres in graph units; state available, locked, active, done or current (a rim and a dim as well as a colour); shape circle, square, hex or diamond; team ally, enemy or empty (pair a side with a shape, so sides are not told by colour alone). |
| `links` | `ReadonlyArray<{ id: string; points: readonly number[]; active: boolean }>` | The links under the nodes: each { id, points, active }, points x, y pairs in graph units (og.flow.chart's link points, or the game's own curve sampled), active a path taken. |
| `view` | `readonly [number, number, number, number]` | Logical extent [x, y, width, height]. Each axis fits independently, reserving measured node/caption boxes. Oversized graphs pan rather than shrink text. |
| `selected?` | `string` | The selected node's id: ringed in the focus colour. |
| `name?` | `string` | What a screen reader calls it; empty is Graph. |
| `onPick?` | `(e: UiEvent, id: string) => void` | A node was pressed (a locked one too: the game says why it is closed). |

Pack slots: `NodeGraph.caption`.

Fixtures: `default`, `zoomed`.

Actions: `pick` (Pick a node), `zoom` (Zoom), `pan` (Pan).
