// The UI gallery's HUD showcase: four whole in-play screens, each composed only from built-in HUD
// components docked through the real HudStage and HudDock (their zones, gaps, compact rules and
// touch clearance), over the gallery's scene, so a pack is judged on a game's HUD as a player sees
// it rather than one centred control. Every component reads its own `default` fixture. Not shipped:
// the gallery copies it into its project.
import type { UiHudZone } from "@origingame/engine";
import type { UiChild } from "@origingame/engine/ui";
import { HudDock, HudStage } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { HudPlate } from "@origingame/engine/ui/components/hud/hud-plate.tsx";
import { AbilityBar, fixtures as abilities } from "@origingame/engine/ui/components/hud/ability-bar.tsx";
import { AmmoCounter, fixtures as ammo } from "@origingame/engine/ui/components/hud/ammo-counter.tsx";
import { BossBar, fixtures as boss } from "@origingame/engine/ui/components/hud/boss-bar.tsx";
import { Combo, fixtures as combo } from "@origingame/engine/ui/components/hud/combo.tsx";
import { Crosshair, fixtures as crosshair } from "@origingame/engine/ui/components/hud/crosshair.tsx";
import { HudTimer, fixtures as timer } from "@origingame/engine/ui/components/hud/hud-timer.tsx";
import { Killfeed, fixtures as killfeed } from "@origingame/engine/ui/components/hud/killfeed.tsx";
import { PickupFeed, fixtures as pickups } from "@origingame/engine/ui/components/hud/pickup-feed.tsx";
import { QuestTracker, fixtures as quest } from "@origingame/engine/ui/components/hud/quest-tracker.tsx";
import { StatusGrid, fixtures as statuses } from "@origingame/engine/ui/components/hud/status-grid.tsx";
import { VitalsPanel, fixtures as vitals } from "@origingame/engine/ui/components/hud/vitals-panel.tsx";
import { RoundHud, fixtures as round } from "@origingame/engine/ui/components/hud/round-hud.tsx";
import { Currency, fixtures as currency } from "@origingame/engine/ui/components/base/currency.tsx";
import { PromptRenderer } from "@origingame/engine/ui/components/world/prompt-renderer.tsx";
import { Compass, fixtures as compass } from "@origingame/engine/ui/components/world/compass.tsx";
import { MinimapView, fixtures as minimap } from "@origingame/engine/ui/components/world/minimap-view.tsx";
import { LapHud, fixtures as lap } from "../../../../../templates/ui-recipes/racing/lap-hud.tsx";
import { VehicleTelemetry, fixtures as telemetry } from "../../../../../templates/ui-recipes/racing/vehicle-telemetry.tsx";
import { TrackMap, fixtures as track } from "../../../../../templates/ui-recipes/racing/track-map.tsx";
import { Judgement, fixtures as judgement } from "../../../../../templates/ui-recipes/rhythm/judgement.tsx";
import { CommandCard, fixtures as commands } from "@origingame/engine/ui/components/hud/command-card.tsx";
import { TacticalMap, fixtures as strategyMinimap } from "../../../../../templates/ui-recipes/strategy/tactical-map.tsx";
import { ProductionQueue, fixtures as queue } from "../../../../../templates/ui-recipes/strategy/production-queue.tsx";
import { UnitSelection, fixtures as selection } from "../../../../../templates/ui-recipes/strategy/unit-selection.tsx";

export interface HudShowcaseProps {
  /** Which game's HUD the screen shows. */
  scene: "shooter" | "rpg" | "racing-rhythm" | "strategy";
}

/** A component's own fixture (its `default`, or `name` over it) as its whole props. */
function fx<P>(table: Record<string, Partial<P>>, name = "default"): P {
  return { ...table.default, ...table[name] } as P;
}

/** One docked readout in an explicit zone, so the screen reads the same under every layout. */
function Dock(props: { slot: string; zone: UiHudZone; order?: number; children: UiChild }) {
  return <HudDock slot={props.slot} zone={props.zone} order={props.order}>{props.children}</HudDock>;
}

/** A whole in-play screen of one genre's built-in HUD. */
export function HudShowcase(props: HudShowcaseProps): UiChild {
  switch (props.scene) {
    case "shooter":
      return (
        <HudStage>
          <Dock slot="radar" zone="top-start"><MinimapView {...fx(minimap)} /></Dock>
          <Dock slot="round" zone="top-center"><RoundHud {...fx(round)} /></Dock>
          <Dock slot="killfeed" zone="top-end"><Killfeed {...fx(killfeed)} /></Dock>
          <Dock slot="pickups" zone="center-start"><PickupFeed {...fx(pickups)} /></Dock>
          <Dock slot="crosshair" zone="center"><Crosshair {...fx(crosshair)} /></Dock>
          <Dock slot="vitals" zone="bottom-start"><VitalsPanel {...fx(vitals, "shooter")} /></Dock>
          <Dock slot="abilities" zone="bottom-center"><AbilityBar {...fx(abilities)} /></Dock>
          <Dock slot="ammo" zone="bottom-end"><AmmoCounter {...fx(ammo)} /></Dock>
        </HudStage>
      );
    case "rpg":
      return (
        <HudStage>
          <Dock slot="quest" zone="top-start"><QuestTracker {...fx(quest)} /></Dock>
          <Dock slot="boss" zone="top-center"><BossBar {...fx(boss)} /></Dock>
          <Dock slot="minimap" zone="top-end"><MinimapView {...fx(minimap)} detail="06:40" /></Dock>
          <Dock slot="prompt" zone="center"><PromptRenderer text="Open" name="Gilded Chest" keyLabel="E" world progress={0.4} /></Dock>
          <Dock slot="vitals" zone="bottom-start" order={0}><VitalsPanel {...fx(vitals)} /></Dock>
          <Dock slot="statuses" zone="bottom-start" order={1}><StatusGrid {...fx(statuses)} /></Dock>
          <Dock slot="skills" zone="bottom-center"><AbilityBar {...fx(abilities)} /></Dock>
        </HudStage>
      );
    case "racing-rhythm":
      return (
        <HudStage>
          <Dock slot="lap" zone="top-start"><LapHud {...fx(lap)} /></Dock>
          <Dock slot="compass" zone="top-center"><Compass {...fx(compass)} /></Dock>
          <Dock slot="track" zone="top-end"><TrackMap {...fx(track)} /></Dock>
          <Dock slot="judgement" zone="center" order={0}><Judgement {...fx(judgement)} /></Dock>
          <Dock slot="combo" zone="center" order={1}><Combo {...fx(combo)} /></Dock>
          <Dock slot="telemetry" zone="bottom-end"><VehicleTelemetry {...fx(telemetry)} /></Dock>
        </HudStage>
      );
    case "strategy":
      return (
        <HudStage>
          <Dock slot="resources" zone="top-start" order={0}><Currency {...fx(currency)} /></Dock>
          <Dock slot="gems" zone="top-start" order={1}><Currency {...fx(currency, "gems")} /></Dock>
          <Dock slot="clock" zone="top-end"><HudTimer {...fx(timer)} /></Dock>
          <Dock slot="selection" zone="bottom-start"><HudPlate variant="tactical" class="w-pane-sm"><UnitSelection {...fx(selection)} /></HudPlate></Dock>
          <Dock slot="queue" zone="bottom-center" order={0}><ProductionQueue {...fx(queue)} /></Dock>
          <Dock slot="commands" zone="bottom-center" order={1}><CommandCard {...fx(commands)} /></Dock>
          <Dock slot="minimap" zone="bottom-end"><TacticalMap {...fx(strategyMinimap)} /></Dock>
        </HudStage>
      );
  }
}

export const fixtures: Record<string, HudShowcaseProps> = {
  shooter: { scene: "shooter" },
  rpg: { scene: "rpg" },
  "racing-rhythm": { scene: "racing-rhythm" },
  strategy: { scene: "strategy" },
};
