<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-RpgWorldMap"></a>
### `RpgWorldMap`

A map with its markers, a one-line legend and an optional caption. The map's art is the screen: no panel lies over it, only each marker's name on a small cut plate, the legend and the caption. A marker's kind is its shape as well as its colour (a quest a gold diamond, a waypoint a cyan ring, danger a red triangle, the player a cyan disc with an arrow); its name is white at any kind. The chosen marker is ringed and larger. The map is drawn to cover the box it is given, times zoom and moved by panX and panY; markers sit at fractions of it, keep their size at any zoom and report choose (a marker's key). The player's marker is not a button target. Drag, wheel, pinch, keys and semantic pan/zoom request one onViewportChange value. The game owns that value; zoom is about the map's start corner, or the focal point during a pinch.

`import { RpgWorldMap } from "@origingame/engine/ui/components"` (kit `rpg`, `packages/engine/src/ui/components/rpg/world-map.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | Stable probe target for the viewport group. |
| `zoom?` | `number \| undefined` | Game-owned scale about the start corner; default 1. |
| `panX?` | `number \| undefined` | Game-owned absolute offsets in UI pixels; default 0. |
| `panY?` | `number \| undefined` |  |
| `minZoom?` | `number \| undefined` | Zoom bounds; defaults 0.25 and 4. |
| `maxZoom?` | `number \| undefined` |  |
| `panStep?` | `number \| undefined` | One arrow pans this many UI pixels; default 48. |
| `onViewportChange?` | `((event: UiEvent, value: ViewportValue) => void) \| undefined` | Drag, wheel, pinch, keys and semantic pan/zoom request this value. Pass it back as panX/panY/zoom. No callback makes the viewport read-only, not its markers. |
| `map` | `Texture \| 0` | The map's texture (og.load.texture); markers sit on it in fractions of its size. |
| `markers?` | `ReadonlyArray<{ id: string; kind: string; x: number; y: number; label: string }>` | Keyed rows of { id, kind, x, y, label }: kind is quest, waypoint, danger or player; x and y 0 to 1 across and down the map. |
| `selected` | `string` | The marker selected; empty is none. |
| `legend?` | `ReadonlyArray<{ id: string; kind: string; label: string }>` | The legend, keyed rows of { id, kind, label }, one line along the map's foot; empty hides it. |
| `here` | `string` | A caption pinned to the map's top corner (Current location); empty hides it. |
| `onChoose?` | `(e: UiEvent, id: string) => void` | Choose a marker; the marker's key. The player's marker is not a button target. |

Pack slots: `Chip.frame`, `Plate.frame`.

Fixtures: `default`, `places`.
