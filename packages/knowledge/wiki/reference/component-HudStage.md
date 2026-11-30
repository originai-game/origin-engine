<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-HudStage"></a>
### `HudStage`

Layout-driven HUD stage inside the safe/ultrawide HUD band (`p-hud`). Organises `<HudDock slot="...">` children into nine semantic docking zones plus a `floating` layer and automatically clears on-screen `touch` controls according to `useLayout().hud.touchClearance` (`stack`, `inset`, `overlay`).

`import { HudStage } from "@origingame/engine/ui/components"` (kit `layout`, `packages/engine/src/ui/layout/hud-stage.tsx`).

| Prop | Type | What |
|---|---|---|
| `class?` | `string \| undefined` | Extra classes on the root HUD stage overlay. |
| `touch?` | `(() => UiChild) \| undefined` | Optional on-screen touch controls (`<TouchControls ... />`) positioned according to `useLayout().hud.touchClearance`. |
| `children?` | `UiChild` | `<HudDock slot="...">` entries plus any full-screen playfield overlays (crosshairs, hit indicators). |

Pack slots: `Hud.stage`, `Hud.zone`.
