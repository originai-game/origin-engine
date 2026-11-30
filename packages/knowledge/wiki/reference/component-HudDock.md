<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-HudDock"></a>
### `HudDock`

Docks one HUD element into its layout-resolved zone inside `<HudStage>`. Reads `useHudSlot(slot)` for zone, ordering, gap, alignment, direction, compact mode, scale, opacity and visibility so themes and `file.layout` assets rearrange the HUD per breakpoint without editing TSX.

`import { HudDock } from "@origingame/engine/ui/components"` (kit `layout`, `packages/engine/src/ui/layout/hud-stage.tsx`).

| Prop | Type | What |
|---|---|---|
| `slot` | `string` | Named HUD slot key resolved from `useLayout().hud.slots[slot]` (e.g. `"vitals"`, `"minimap"`, `"ammo"`, `"objectives"`). |
| `zone?` | `UiHudZone \| undefined` | Override the docking zone from the active layout. |
| `order?` | `number \| undefined` | Override the sort order within the docking zone. |
| `class?` | `string \| undefined` | Extra classes applied to the docked wrapper. |
| `children?` | `UiChild \| ((slot: Accessor<UiHudSlot>) => UiChild)` | HUD content, or a render callback receiving the reactive resolved `UiHudSlot`. |

Pack slots: `Hud.stage`, `Hud.zone`.
