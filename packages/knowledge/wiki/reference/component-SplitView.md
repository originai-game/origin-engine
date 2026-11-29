<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-SplitView"></a>
### `SplitView`

Two game-owned panes on the pack's HUD plate. Drag the divider, use arrows/Home/End/Page keys, or set its normalized ratio through the probe.

`import { SplitView } from "@origingame/engine/ui/components"` (kit `panels`, `packages/engine/src/ui/components/panels/split-view.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable probe target for the divider. |
| `ratio?` | `number \| undefined` | The start pane's share of the room excluding the divider, 0 to 1; the game owns it. Default 0.5. |
| `column?` | `boolean \| undefined` | One pane over the other; false is side by side. |
| `label` | `string` | What a screen reader calls the divider; empty is Resize. |
| `end?` | `(() => JSX.Element) \| undefined` | Content the caller supplies (was the end snippet). |
| `start?` | `(() => JSX.Element) \| undefined` | Content the caller supplies (was the start snippet). |
| `onResize?` | `((e: UiEvent, ratio: number) => void) \| undefined` | Requests the start pane's share, 0 to 1, from drag, keys or semantic actions. The game passes it back as ratio. Keys and agent steps move by 0.01. |

Pack slots: `Panel.body`, `Panel.frame`, `SplitView.divider`, `SplitView.grip`.

Fixtures: `default`.

Actions: `resize` (Resize).
