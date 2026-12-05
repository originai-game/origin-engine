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
  /** Classes after its own on the HUD stage. */
  class?: string;
  /** Health now; the bar is cut into cells of 25, low at 30 % and critical at 15 % of the most. Default 0. */
  health?: number;
  /** Most health. Default 1. */
  healthMax?: number;
  /** Shield now, a strip over the health bar. Default 0. */
  shield?: number;
  /** Most shield; 0 hides the strip. Default 0. */
  shieldMax?: number;
  /** Crosshair spread, 0 (settled) to 1 (widest) (Crosshair). Default 0. */
  spread?: number;
  /** Crosshair hit mark: none, hit, headshot, kill or shieldBreak. Default none. */
  hit?: string;
  /** The hit's id; a new one replays the mark. */
  hitAt?: number;
  /** The aim rests on an enemy. */
  aimed?: boolean;
  /** Crosshair shape: cross, dot or circle. Default cross. */
  shape?: string;
  /** Weapon name (AmmoCounter). Default empty. */
  weapon?: string;
  /** Fire mode: auto, burst or single. Default auto. */
  mode?: string;
  /** Rounds in the magazine, a count; low at a quarter of capacity. Default 0. */
  magazine?: number;
  /** Magazine size, a count. Default 0. */
  capacity?: number;
  /** Rounds in reserve, a count. Default 0. */
  reserve?: number;
  /** Reload progress 0 to 1; negative when not reloading. Default -1. */
  reloading?: number;
  /** Incoming hits, each a wedge round the reticle pointing where it came from (DamageDirection). */
  hits?: ReadonlyArray<DamageDirectionHit>;
  /** Killfeed rows, newest first (Killfeed). */
  feed?: ReadonlyArray<KillfeedRow>;
}

/**
 * A shooter's whole HUD in one: health and shield, ammunition and fire mode,
 * the crosshair with its hit marks, where incoming damage comes from and the
 * killfeed. The reticle and incoming hit directions centred over the
 * playfield, with `feed` (Killfeed), `vitals` (StatBar) and `ammo`
 * (AmmoCounter) docked through `<HudStage>` and `<HudDock>` so themes and
 * `file.layout` assets arrange corners, insets and compact reflow per
 * breakpoint.
 *
 * Also known as: fps hud, shooter hud, heads-up display, combat overlay, crosshair and ammo, battle hud.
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
