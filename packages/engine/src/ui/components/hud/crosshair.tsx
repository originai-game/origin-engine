import { Show, View, packClass, t } from "@origingame/engine/ui";
import "./crosshair.en.strings.ts";

export interface CrosshairProps {
  /** Extra classes on the reticle, after its own (a placement). */
  class?: string;
  /** The weapon's current spread, 0 (settled) to 1 (widest), clamped: the arms (or the ring) move out from the centre. */
  spread: number;
  /** The last hit to confirm: none, hit, headshot, kill or shieldBreak. The game clears it to none when its mark should go; any other value shows plain ticks. Default none. */
  hit?: string | undefined;
  /** The id of that hit (its tick): a new id plays the mark again. Default 0. */
  hitAt?: number | undefined;
  /** The aim rests on an enemy: the reticle takes the target ink. Default false. */
  aimed?: boolean | undefined;
  /** cross (four arms and a dot), dot (the dot alone), or circle (a ring and a dot). Default cross. */
  shape?: string | undefined;
  /** Optional reload progress (0 to 1); draws a subtle progress ring around the reticle while reloading; 0, 1 or absent draws none. */
  reload?: number | undefined;
}

/**
 * Shows the player where they aim, how far shots spread, when the aim is on
 * an enemy, reload progress and which hits landed (headshot, kill, shield
 * break). The reticle: four arms and a dot (or a ring and a dot), opening with
 * the weapon's spread, the target's ink when the aim rests on an enemy,
 * an optional reload progress ring, and four symmetric diagonal ticks
 * confirming the last hit (red with a glow for a headshot and a kill,
 * the shield's blue for a broken one).
 *
 * Also known as: reticle, aim point, hit marker, hitmarker, cursor, sight, aiming reticle.
 */
export function Crosshair(props: CrosshairProps) {
  const gap = () => 0.571 + Math.min(Math.max(props.spread, 0), 1) * 2.286;
  const tickOffset = () => gap() + 0.45;
  const hitKey = () => ((props.hit ?? "none") !== "none" ? `${props.hit}:${props.hitAt ?? 0}` : false);
  const reload = () => (typeof props.reload === "number" && props.reload > 0 && props.reload < 1 ? props.reload : 0);
  const tickClass = `absolute w-icon-xxs h-indicator rounded-capsule ring-hairline ring-stage/90 shadow-raise ${packClass("Crosshair", "tick")} data-kill:h-dot-xs data-headshot:bg-critical data-kill:bg-critical data-shieldbreak:bg-ally`;
  const armClass = `absolute rounded-capsule ring-hairline ring-stage/90 shadow-raise ${packClass("Crosshair", "arm")} data-dot:hidden data-circle:hidden`;
  return (
    <View class={`relative size-xxl pointer-events-none ${props.class ?? ""}`} role="image" label={t("shooter.crosshair.name")} data-aimed={props.aimed} data-dot={(props.shape ?? "cross") == "dot"} data-circle={(props.shape ?? "cross") == "circle"}>
      <View class={`${armClass} left-1/2 -translate-x-1/2 w-line-thick h-dot-lg`} data-aimed={props.aimed} data-dot={(props.shape ?? "cross") == "dot"} data-circle={(props.shape ?? "cross") == "circle"} style={{ bottom: `calc(50% + ${gap()}rem)` }} />
      <View class={`${armClass} left-1/2 -translate-x-1/2 w-line-thick h-dot-lg`} data-aimed={props.aimed} data-dot={(props.shape ?? "cross") == "dot"} data-circle={(props.shape ?? "cross") == "circle"} style={{ top: `calc(50% + ${gap()}rem)` }} />
      <View class={`${armClass} top-1/2 -translate-y-1/2 w-dot-lg h-line-thick`} data-aimed={props.aimed} data-dot={(props.shape ?? "cross") == "dot"} data-circle={(props.shape ?? "cross") == "circle"} style={{ right: `calc(50% + ${gap()}rem)` }} />
      <View class={`${armClass} top-1/2 -translate-y-1/2 w-dot-lg h-line-thick`} data-aimed={props.aimed} data-dot={(props.shape ?? "cross") == "dot"} data-circle={(props.shape ?? "cross") == "circle"} style={{ left: `calc(50% + ${gap()}rem)` }} />
      <View
        class={`absolute rounded-full ring-hairline ring-stage/85 ${packClass("Crosshair", "circle")} hidden data-circle:block`}
        data-circle={(props.shape ?? "cross") == "circle"}
        data-aimed={props.aimed}
        style={{ left: `calc(50% - ${gap()}rem - 0.357rem)`, top: `calc(50% - ${gap()}rem - 0.357rem)`, width: `calc(${gap() * 2}rem + 0.714rem)`, height: `calc(${gap() * 2}rem + 0.714rem)` }}
      />
      <Show when={reload() > 0}>
        <View class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-control">
          <View class={`absolute inset-0 ${packClass("Crosshair", "reload-track")}`} />
          <View class={`absolute inset-0 ${packClass("Crosshair", "reload-fill")}`} wipe={reload()} />
        </View>
      </Show>
      <View
        class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-dot-xs rounded-full ring-hairline ring-stage/95 shadow-raise ${packClass("Crosshair", "dot")}`}
        data-aimed={props.aimed}
      />
      <Show when={hitKey()} keyed>
        <View class="absolute inset-0" data-headshot={(props.hit ?? "") == "headshot"} data-kill={(props.hit ?? "") == "kill"} data-shieldbreak={(props.hit ?? "") == "shieldBreak"}>
          <View class={tickClass} data-headshot={(props.hit ?? "") == "headshot"} data-kill={(props.hit ?? "") == "kill"} data-shieldbreak={(props.hit ?? "") == "shieldBreak"} style={{ left: `calc(50% + ${tickOffset()}rem - 0.4375rem)`, top: `calc(50% - ${tickOffset()}rem - 0.09375rem)`, rotate: "-45deg" }} />
          <View class={tickClass} data-headshot={(props.hit ?? "") == "headshot"} data-kill={(props.hit ?? "") == "kill"} data-shieldbreak={(props.hit ?? "") == "shieldBreak"} style={{ left: `calc(50% + ${tickOffset()}rem - 0.4375rem)`, top: `calc(50% + ${tickOffset()}rem - 0.09375rem)`, rotate: "45deg" }} />
          <View class={tickClass} data-headshot={(props.hit ?? "") == "headshot"} data-kill={(props.hit ?? "") == "kill"} data-shieldbreak={(props.hit ?? "") == "shieldBreak"} style={{ left: `calc(50% - ${tickOffset()}rem - 0.4375rem)`, top: `calc(50% + ${tickOffset()}rem - 0.09375rem)`, rotate: "-45deg" }} />
          <View class={tickClass} data-headshot={(props.hit ?? "") == "headshot"} data-kill={(props.hit ?? "") == "kill"} data-shieldbreak={(props.hit ?? "") == "shieldBreak"} style={{ left: `calc(50% - ${tickOffset()}rem - 0.4375rem)`, top: `calc(50% - ${tickOffset()}rem - 0.09375rem)`, rotate: "45deg" }} />
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CrosshairProps>> = {
  default: {"spread":0.2,"hit":"none","hitAt":0,"aimed":false,"shape":"cross"},
  headshot: {"spread":0.45,"hit":"headshot","hitAt":12,"aimed":true,"shape":"cross"},
  kill: {"spread":0,"hit":"kill","hitAt":30,"aimed":false,"shape":"dot"},
  circle: {"spread":0.6,"hit":"shieldBreak","hitAt":4,"aimed":false,"shape":"circle"},
};
