import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import "../hud/rpg.en.strings.ts";

export interface RpgLockOnProps {
  /** Classes after its own on the root (the page's placement over the target). */
  class?: string;
  /** The locked target's name, on the plate under the reticle; empty hides everything (nothing is locked). */
  target: string;
  /** The target's level or rank as the game words it (Lv 34 · Elite), before the name; empty hides it. */
  level: string;
  /** The target's health as a share, 0 to 1 (clamped), as the bar under the name; negative hides the bar. */
  health: number;
  /** A counter the game bumps when the lock moves to a new target or the target is hit: the reticle snaps. A new target snaps it too. Default 0. */
  pulse?: number;
}

const CORNERS = [
  { id: "ts", h: "top-0 start-0", v: "top-0 start-0" },
  { id: "te", h: "top-0 end-0", v: "top-0 end-0" },
  { id: "bs", h: "bottom-0 start-0", v: "bottom-0 start-0" },
  { id: "be", h: "bottom-0 end-0", v: "bottom-0 end-0" },
];

/**
 * The target the player has locked on to: its name, level or rank and
 * health, under a reticle the page centres on it. Four lit corner brackets
 * round a turning ring of arcs and a centre diamond, snapping in when the
 * lock lands, and under it a plate with the target's level, name and health
 * bar. The game decides what is locked, where it stands on screen and its
 * health; read only.
 *
 * Also known as: target lock, lock-on reticle, targeting reticle, target marker, z-targeting, soft lock.
 */
export function RpgLockOn(props: RpgLockOnProps) {
  const dock = useDockedHudSlot();
  const share = () => Math.min(Math.max(props.health, 0), 1);
  return (
    <View class={`group/dock-rpg-lock-on relative flex-col items-center gap-2 @Layout.content pointer-events-none ${props.class ?? ""}`} role="status" label={props.target !== "" ? t("rpg.lock.target", { name: props.target }) : t("rpg.lock.none")} data-locked={props.target !== ""} data-compact={dock?.().compact}>
      <Show when={props.target !== ""}>
        <View class={`relative size-4xl group-data-compact/dock-rpg-lock-on:size-art ${packClass("RpgLockOn", "reticle")}`} cue="stamp" cueKey={`${props.target}:${props.pulse ?? 0}`}>
          <For each={CORNERS} key={(c) => c.id}>
            {(c) => (
              <>
                <View class={`absolute ${c().h} w-1/4 h-dot-xs ${packClass("RpgLockOn", "bracket")}`} />
                <View class={`absolute ${c().v} h-1/4 w-dot-xs ${packClass("RpgLockOn", "bracket")}`} />
              </>
            )}
          </For>
          <View class={`absolute inset-1/4 ${packClass("RpgLockOn", "ring")}`} />
          <View class="absolute inset-0 items-center justify-center">
            <View class={`size-dot-lg ${packClass("RpgLockOn", "core")}`} />
          </View>
        </View>
        <View class={`flex-col items-stretch gap-1 w-6xl group-data-compact/dock-rpg-lock-on:w-4xl ${packClass("RpgLockOn", "plate")}`}>
          <Show when={props.level}>
            <Text class={`max-w-full text-center whitespace-nowrap overflow-hidden text-ellipsis ${packClass("RpgLockOn", "level")}`}>{props.level}</Text>
          </Show>
          <Text class={`max-w-full text-center whitespace-nowrap overflow-hidden text-ellipsis ${packClass("RpgLockOn", "name")}`}>{props.target}</Text>
          <Show when={props.health >= 0}>
            <View class={`relative w-full h-meter-lg overflow-hidden ${packClass("RpgLockOn", "track")}`} role="progressbar" label={t("rpg.lock.health")} valueMin={0} valueMax={100} valueNow={share() * 100}>
              <View class={`absolute inset-y-0 start-0 ${packClass("RpgLockOn", "fill")}`} style={{ width: `${share() * 100}%` }} />
            </View>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgLockOnProps>> = {
  default: { target: "Ashen Colossus", level: "Lv 34 · Elite", health: 0.62 },
  low: { target: "Grave Hound", level: "Lv 12", health: 0.14, pulse: 3 },
  nameOnly: { target: "Training Dummy", level: "", health: -1 },
  empty: { target: "", level: "", health: -1 },
};
