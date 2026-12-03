import { View, t } from "@origingame/engine/ui";
import { Crosshair } from "../hud/crosshair";
import { DamageDirection, type DamageDirectionHit } from "../hud/damage-direction";
import { Killfeed, type KillfeedRow } from "../hud/killfeed";
import { StatBar } from "../hud/stat-bar";
import { AmmoCounter } from "../hud/ammo-counter";
import { HudDock, HudStage } from "../../layout/hud-stage";
import { HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface CombatHudProps {
  class?: string;
  /** Health now. */
  health?: number;
  /** Most health. Default 1. */
  healthMax?: number;
  /** Shield now, a strip over the health bar. */
  shield?: number;
  /** Most shield; 0 hides the strip. */
  shieldMax?: number;
  /** Crosshair spread, 0 to 1 (Crosshair). */
  spread?: number;
  /** Crosshair hit mark: none, hit, headshot, kill or shieldBreak. Default none. */
  hit?: string;
  /** The hit's id; a new one replays the mark. */
  hitAt?: number;
  /** The aim rests on an enemy. */
  aimed?: boolean;
  /** Crosshair shape: cross, dot or circle. Default cross. */
  shape?: string;
  /** Weapon name (AmmoCounter). */
  weapon?: string;
  /** Fire mode: auto, burst or single. Default auto. */
  mode?: string;
  /** Rounds in the magazine. */
  magazine?: number;
  /** Magazine size. */
  capacity?: number;
  /** Rounds in reserve. */
  reserve?: number;
  /** Reload progress 0 to 1; negative when not reloading. Default -1. */
  reloading?: number;
  /** Incoming hits (DamageDirection). */
  hits?: ReadonlyArray<DamageDirectionHit>;
  /** Killfeed rows, newest first (Killfeed). */
  feed?: ReadonlyArray<KillfeedRow>;
}

/**
 * The shooter's whole HUD: the reticle and incoming hit directions centred
 * over the playfield, with `feed` (Killfeed), `vitals` (StatBar) and `ammo`
 * (AmmoCounter) docked through `<HudStage>` and `<HudDock>` so themes and
 * `file.layout` assets arrange corners, insets and compact reflow per
 * breakpoint.
 */
export function CombatHud(props: CombatHudProps) {
  return (
    <HudStage class={`@container/shooter-combat-hud ${props.class ?? ""}`}>
      <View class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-7xl @max-reflow/shooter-combat-hud:size-5xl pointer-events-none">
        <DamageDirection hits={props.hits ?? []} />
      </View>
      <View class="absolute inset-0 flex-row items-center justify-center pointer-events-none">
        <Crosshair
          spread={props.spread ?? 0}
          hit={props.hit}
          hitAt={props.hitAt}
          aimed={props.aimed}
          shape={props.shape}
        />
      </View>
      <HudDock slot="feed">
        <Killfeed rows={props.feed ?? []} />
      </HudDock>
      <HudDock slot="vitals">
        {(slot) => (
          <HudPlate variant="tactical" accent="start" tone="ally" class={slot().compact ? "w-pane-sm" : "w-pane-md"}>
            <StatBar
              value={props.health ?? 0}
              max={props.healthMax ?? 1}
              kind="health"
              segment={25}
              shield={props.shield ?? 0}
              shieldMax={props.shieldMax ?? 0}
              heal={0}
              recoverable={0}
              label=""
              icon="heart"
              showValue={true}
              valueInside={false}
              valueText=""
              low={0.3}
              critical={0.15}
              bare={true}
              name={t("shooter.hud.health")}
            />
          </HudPlate>
        )}
      </HudDock>
      <HudDock slot="ammo">
        <AmmoCounter
          class="w-pane-sm"
          weapon={props.weapon ?? ""}
          mode={props.mode ?? "auto"}
          magazine={props.magazine ?? 0}
          capacity={props.capacity ?? 0}
          reserve={props.reserve ?? 0}
          reloading={props.reloading ?? -1}
          low={0.25}
        />
      </HudDock>
    </HudStage>
  );
}

export const fixtures: Record<string, Partial<CombatHudProps>> = {
  default: {"health":72,"healthMax":100,"shield":50,"shieldMax":100,"spread":0.25,"hit":"headshot","hitAt":1,"aimed":true,"shape":"cross","weapon":"Halcyon Carbine","mode":"auto","magazine":24,"capacity":28,"reserve":112,"reloading":-1,"hits":[{"id":"h1","angle":0.9,"strength":0.9,"kind":"normal"}],"feed":[{"id":"k1","killer":"Kestrel","victim":"Vanta","weapon":"Halcyon","headshot":true,"self":true,"team":"ally"}]},
};
