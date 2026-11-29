<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-StrategyMinimap"></a>
### `StrategyMinimap`

A square map on the pack's plate: named unit/building dots, a camera rectangle and alert rings. Click/drag navigates; a long press pings. The probe's `navigate` and `ping` take `"x y"` normalized map coordinates, clamped to 0..1; only actions with callbacks are published. The game owns camera and ping state. Its semantic group keeps markers readable.

`import { StrategyMinimap } from "@origingame/engine/ui/components"` (kit `strategy`, `packages/engine/src/ui/components/strategy/minimap.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable probe target, `#id`, for this minimap. |
| `map` | `Texture \| 0` | The whole map's picture (og.load.texture), drawn square; 0 draws the dark well alone. |
| `dots?` | `ReadonlyArray<{ id: string; kind: string; x: number; y: number; base: boolean; label: string }>` | What the minimap shows, keyed rows of { id, kind, x, y, base, label }: kind own, ally, foe or neutral (a resource, a relic; on data-kind, each its colour, a neutral a diamond); x and y on the map, 0 to 1; base marks a building or a town, drawn larger (data-base); label names it for a reader. |
| `viewX` | `number` | The camera's view on the map: its left edge, 0 to 1. |
| `viewY` | `number` | The camera's view: its top edge, 0 to 1. |
| `viewWidth` | `number` | The camera's view: its width, 0 to 1; 0 hides the frame. |
| `viewHeight` | `number` | The camera's view: its height, 0 to 1. |
| `pings?` | `ReadonlyArray<{ id: string; x: number; y: number; label: string }>` | Alerts on the map, keyed rows of { id, x, y, label }: a red ring round the place (x and y, 0 to 1); label names it for a reader. |
| `onNavigate?` | `((e: UiEvent, at: { x: number; y: number }) => void) \| undefined` | A click, drag or semantic navigate requests this normalized map point (0 to 1). |
| `onPing?` | `((e: UiEvent, at: { x: number; y: number }) => void) \| undefined` | A long press or semantic ping requests a ping at this normalized map point (0 to 1). |

Pack slots: `Plate.frame`, `StrategyMinimap.marker`, `StrategyMinimap.viewport`.

Fixtures: `default`, `allies`, `empty`, `overflow`.
