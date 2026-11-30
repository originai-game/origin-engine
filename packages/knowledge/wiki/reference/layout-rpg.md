<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="layout-rpg"></a>
### `rpg`

Built-in typed HUD composition (TSX), not a declarative spatial preset. The game supplies every displayed value and gameplay rule. Copy it into the project; optionally compose it into an existing TSX root with --into. This does not change project.ts ui.layout.

```json
{
  "destination": "src/ui/layouts/rpg.tsx",
  "kind": "composition",
  "source": "packages/engine/src/ui/layouts/rpg.tsx",
  "usage": "og add layout @layouts/rpg [--into src/ui/composition.tsx]"
}
```

```tsx
import { AbilityBar, HudLayout, RpgQuestTracker, StatBar, type HudRegion } from "@origingame/engine/ui/components";

/** Presentation only. The game supplies stats, tracked quests and ability rules. */
export interface RpgLayoutProps {
  regions?: ReadonlyArray<HudRegion>;
  health?: Parameters<typeof StatBar>[0];
  mana?: Parameters<typeof StatBar>[0];
  abilities?: Parameters<typeof AbilityBar>[0];
  quest?: Parameters<typeof RpgQuestTracker>[0];
}

/** Semantic safe-area anchors, also accepted by HudEditorScreen. */
export const rpgRegions: ReadonlyArray<HudRegion> = [
  { id: "health", label: "Health", zone: "top-start", width: 0.24 },
  { id: "mana", label: "Mana", zone: "top-start", offsetY: 48, width: 0.24 },
  { id: "abilities", label: "Abilities", zone: "bottom-center", width: 0.6 },
  { id: "quest", label: "Quest", zone: "top-end", width: 0.28 },
];

/** A project-owned HUD composition; absent component props draw nothing. */
export function RpgLayout(props: RpgLayoutProps = {}) {
  return <HudLayout regions={props.regions ?? rpgRegions} render={(region) => {
    switch (region.id) {
      case "health": return props.health ? <StatBar {...props.health} /> : null;
      case "mana": return props.mana ? <StatBar {...props.mana} /> : null;
      case "abilities": return props.abilities ? <AbilityBar {...props.abilities} /> : null;
      case "quest": return props.quest ? <RpgQuestTracker {...props.quest} /> : null;
      default: return null;
    }
  }} />;
}
```
