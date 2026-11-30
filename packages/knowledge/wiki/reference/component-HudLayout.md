<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-HudLayout"></a>
### `HudLayout`

The gameplay HUD laid out from the anchor-based regions a player saved in the HudEditorScreen. The stage is the HUD safe band (`p-hud-4`), the same frame the editor shows, so every anchored region keeps its corner or edge across desktop, ultrawide and 9:16 portrait viewports.

`import { HudLayout } from "@origingame/engine/ui/components"` (kit `hud`, `packages/engine/src/ui/components/hud/hud-layout.tsx`).

| Prop | Type | What |
|---|---|---|
| `regions?` | `ReadonlyArray<HudRegion> \| undefined` | The regions as the player placed them (the HudEditorScreen's output). |
| `render?` | `((region: HudRegion) => JSX.Element) \| undefined` | Draws the HUD element a region holds; a region with no element draws nothing. |
| `class?` | `string \| undefined` | Classes after its own. |

Pack slots: `HudLayout.region`.

Functions beside it, imported by name from `@origingame/engine/ui/components`:

- `deserializeHudLayout(text: string, defaults: ReadonlyArray<HudRegion>): HudRegion[]`: Regions read back from `serializeHudLayout` text, merged over `defaults`: a saved region whose id is no longer in `defaults` is dropped, and a default the save lacks keeps its default placement. Malformed text returns `defaults`.
- `serializeHudLayout(regions: ReadonlyArray<HudRegion>): string`: The regions as text for a save or a settings file: a JSON array of the fields that matter.
