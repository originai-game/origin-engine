<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="layout-shooter"></a>
### `shooter`

Built-in typed HUD composition (TSX), not a declarative spatial preset. The game supplies every displayed value and gameplay rule. Copy it into the project; optionally compose it into an existing TSX root with --into. This does not change project.ts ui.layout.

```json
{
  "destination": "src/ui/layouts/shooter.tsx",
  "kind": "composition",
  "source": "packages/engine/src/ui/layouts/shooter.tsx",
  "usage": "og add layout @layouts/shooter [--into src/ui/composition.tsx]"
}
```

```tsx
import { AmmoCounter, Crosshair, HudLayout, StatBar, type HudRegion } from "@origingame/engine/ui/components";

/** Presentation only. The game supplies every value and rule to the public components. */
export interface ShooterLayoutProps {
  regions?: ReadonlyArray<HudRegion>;
  health?: Parameters<typeof StatBar>[0];
  crosshair?: Parameters<typeof Crosshair>[0];
  ammo?: Parameters<typeof AmmoCounter>[0];
}

/** Safe-area-relative placements, also accepted by HudEditorScreen. */
export const shooterRegions: ReadonlyArray<HudRegion> = [
  { id: "health", label: "Health", x: 0.14, y: 0.92, width: 0.24 },
  { id: "crosshair", label: "Crosshair", x: 0.5, y: 0.5 },
  { id: "ammo", label: "Ammunition", x: 0.86, y: 0.92, width: 0.24 },
];

/** A project-owned HUD composition; absent component props draw nothing. */
export function ShooterLayout(props: ShooterLayoutProps = {}) {
  return <HudLayout regions={props.regions ?? shooterRegions} render={(region) => {
    switch (region.id) {
      case "health": return props.health ? <StatBar {...props.health} /> : null;
      case "crosshair": return props.crosshair ? <Crosshair {...props.crosshair} /> : null;
      case "ammo": return props.ammo ? <AmmoCounter {...props.ammo} /> : null;
      default: return null;
    }
  }} />;
}
```
