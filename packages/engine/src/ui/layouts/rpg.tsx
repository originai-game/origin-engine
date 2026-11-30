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
