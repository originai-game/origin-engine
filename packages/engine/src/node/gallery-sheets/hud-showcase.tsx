// The UI gallery's HUD showcase: four whole in-play screens, each composed only from built-in HUD
// components docked through the real HudStage and HudDock (their zones, gaps, compact rules and
// touch clearance), over the gallery's scene, so a pack is judged on a game's HUD as a player sees
// it rather than one centred control. Every component reads its own `default` fixture. Not shipped:
// the gallery copies it into its project.
import type { UiHudZone } from "@origingame/engine";
import type { UiChild } from "@origingame/engine/ui";
import { HudDock, HudStage } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { HudPlate } from "@origingame/engine/ui/components/hud/hud-plate.tsx";
import { AmmoCounter, fixtures as ammo } from "@origingame/engine/ui/components/hud/ammo-counter.tsx";
import { BossBar, fixtures as boss } from "@origingame/engine/ui/components/hud/boss-bar.tsx";
import { Combo, fixtures as combo } from "@origingame/engine/ui/components/hud/combo.tsx";
import { Crosshair, fixtures as crosshair } from "@origingame/engine/ui/components/hud/crosshair.tsx";
import { Killfeed, fixtures as killfeed } from "@origingame/engine/ui/components/hud/killfeed.tsx";
import { ObjectiveTracker, fixtures as objectives } from "@origingame/engine/ui/components/hud/objective-tracker.tsx";
import { RpgQuestTracker, fixtures as quest } from "@origingame/engine/ui/components/hud/quest-tracker.tsx";
import { ShooterAbilities, fixtures as abilities } from "@origingame/engine/ui/components/shooter/abilities.tsx";
import { ShooterRadar, fixtures as radar } from "@origingame/engine/ui/components/shooter/radar.tsx";
import { ShooterRound, fixtures as round } from "@origingame/engine/ui/components/shooter/round.tsx";
import { ShooterVitals, fixtures as shooterVitals } from "@origingame/engine/ui/components/shooter/vitals.tsx";
import { RpgMinimap, fixtures as rpgMinimap } from "@origingame/engine/ui/components/rpg/minimap.tsx";
import { RpgSkills, fixtures as skills } from "@origingame/engine/ui/components/rpg/skills.tsx";
import { RpgVitals, fixtures as rpgVitals } from "@origingame/engine/ui/components/rpg/vitals.tsx";
import { PromptRenderer } from "@origingame/engine/ui/components/world/prompt-renderer.tsx";
import { Compass, fixtures as compass } from "@origingame/engine/ui/components/world/compass.tsx";
import { RacingBoost, fixtures as boost } from "@origingame/engine/ui/components/racing/boost.tsx";
import { RacingLapHud, fixtures as lap } from "@origingame/engine/ui/components/racing/lap-hud.tsx";
import { RacingStandings, fixtures as standings } from "@origingame/engine/ui/components/racing/standings.tsx";
import { RacingTelemetry, fixtures as telemetry } from "@origingame/engine/ui/components/racing/telemetry.tsx";
import { RhythmJudgement, fixtures as judgement } from "@origingame/engine/ui/components/rhythm/judgement.tsx";
import { RhythmScoreHud, fixtures as score } from "@origingame/engine/ui/components/rhythm/score-hud.tsx";
import { StrategyAlerts, fixtures as alerts } from "@origingame/engine/ui/components/strategy/alerts.tsx";
import { StrategyClock, fixtures as clock } from "@origingame/engine/ui/components/strategy/clock.tsx";
import { StrategyCommands, fixtures as commands } from "@origingame/engine/ui/components/strategy/commands.tsx";
import { StrategyMinimap, fixtures as strategyMinimap } from "@origingame/engine/ui/components/strategy/minimap.tsx";
import { StrategyQueue, fixtures as queue } from "@origingame/engine/ui/components/strategy/queue.tsx";
import { StrategyResources, fixtures as resources } from "@origingame/engine/ui/components/strategy/resources.tsx";
import { StrategySelection, fixtures as selection } from "@origingame/engine/ui/components/strategy/selection.tsx";
import { StrategyWave, fixtures as wave } from "@origingame/engine/ui/components/strategy/wave.tsx";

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
          <Dock slot="radar" zone="top-start"><ShooterRadar {...fx(radar)} /></Dock>
          <Dock slot="round" zone="top-center"><ShooterRound {...fx(round)} /></Dock>
          <Dock slot="killfeed" zone="top-end"><Killfeed {...fx(killfeed)} /></Dock>
          <Dock slot="objectives" zone="center-start"><ObjectiveTracker {...fx(objectives)} /></Dock>
          <Dock slot="crosshair" zone="center"><Crosshair {...fx(crosshair)} /></Dock>
          <Dock slot="vitals" zone="bottom-start"><ShooterVitals {...fx(shooterVitals)} /></Dock>
          <Dock slot="abilities" zone="bottom-center"><ShooterAbilities {...fx(abilities)} /></Dock>
          <Dock slot="ammo" zone="bottom-end"><AmmoCounter {...fx(ammo)} /></Dock>
        </HudStage>
      );
    case "rpg":
      return (
        <HudStage>
          <Dock slot="quest" zone="top-start"><RpgQuestTracker {...fx(quest)} /></Dock>
          <Dock slot="boss" zone="top-center"><BossBar {...fx(boss)} /></Dock>
          <Dock slot="minimap" zone="top-end"><RpgMinimap {...fx(rpgMinimap)} /></Dock>
          <Dock slot="prompt" zone="center"><PromptRenderer text="Open" name="Gilded Chest" keyLabel="E" world progress={0.4} /></Dock>
          <Dock slot="vitals" zone="bottom-start"><RpgVitals {...fx(rpgVitals)} /></Dock>
          <Dock slot="skills" zone="bottom-center"><RpgSkills {...fx(skills)} /></Dock>
        </HudStage>
      );
    case "racing-rhythm":
      return (
        <HudStage>
          <Dock slot="lap" zone="top-start"><RacingLapHud {...fx(lap)} /></Dock>
          <Dock slot="compass" zone="top-center"><Compass {...fx(compass)} /></Dock>
          <Dock slot="standings" zone="top-end"><RacingStandings {...fx(standings)} /></Dock>
          <Dock slot="judgement" zone="center" order={0}><RhythmJudgement {...fx(judgement)} /></Dock>
          <Dock slot="combo" zone="center" order={1}><Combo {...fx(combo)} /></Dock>
          <Dock slot="score" zone="bottom-start"><RhythmScoreHud {...fx(score)} /></Dock>
          <Dock slot="boost" zone="bottom-end" order={0}><RacingBoost {...fx(boost)} /></Dock>
          <Dock slot="telemetry" zone="bottom-end" order={1}><RacingTelemetry {...fx(telemetry)} /></Dock>
        </HudStage>
      );
    case "strategy":
      return (
        <HudStage>
          <Dock slot="resources" zone="top-start"><StrategyResources {...fx(resources)} /></Dock>
          <Dock slot="wave" zone="top-end" order={0}><StrategyWave {...fx(wave)} /></Dock>
          <Dock slot="clock" zone="top-end" order={1}><StrategyClock {...fx(clock)} /></Dock>
          <Dock slot="alerts" zone="center-end"><StrategyAlerts {...fx(alerts)} /></Dock>
          <Dock slot="selection" zone="bottom-start"><HudPlate variant="tactical" class="w-pane-sm"><StrategySelection {...fx(selection)} /></HudPlate></Dock>
          <Dock slot="queue" zone="bottom-center" order={0}><StrategyQueue {...fx(queue)} /></Dock>
          <Dock slot="commands" zone="bottom-center" order={1}><StrategyCommands {...fx(commands)} /></Dock>
          <Dock slot="minimap" zone="bottom-end"><StrategyMinimap {...fx(strategyMinimap)} /></Dock>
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
