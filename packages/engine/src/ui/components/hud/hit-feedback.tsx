import { For, Show, View, packClass } from "@origingame/engine/ui";
import { DamageDirection, type DamageDirectionHit } from "./damage-direction";

export interface HitFeedbackProps {
  /** Extra classes on the full-screen layer, after its own. */
  class?: string;
  /** The latest hit's id: each new id flashes the screen's edges once. Empty is none. */
  flash?: string;
  /** The latest parry/perfect-guard id: each new id flashes a crisp accent edge burst once. Empty is none. */
  parryFlash?: string;
  /** The player is critical, as the game decides: the edges pulse red until it clears. Default false. */
  critical?: boolean;
  /** Smooth cinematic top/bottom cutscene letterbox bars. Default false. */
  letterbox?: boolean;
  /** Recent hits, each drawn as an arc toward where it came from (DamageDirection). Default none. */
  hits?: ReadonlyArray<DamageDirectionHit>;
  /** Optional auto-expiry seconds for directional hit arcs; omitted keeps them caller-controlled. */
  life?: number;
}

/**
 * Tells the player they were hit, parried, from where, and that they are near
 * death, as screen-edge flashes, heartbeat low-HP pulse, direction arcs, and
 * optional cutscene letterbox bars. Read only.
 *
 * Also known as: damage vignette, hurt flash, blood screen, low health vignette, damage indicator, screen flash, parry flash, letterbox.
 */
export function HitFeedback(props: HitFeedbackProps) {
  return (
    <View class={`absolute inset-0 pointer-events-none ${props.class ?? ""}`}>
      <Show when={props.critical}>
        <View class={`absolute inset-0 animate-pulse ${packClass("Hit", "vignette", "critical")}`} />
      </Show>
      <For each={props.flash ? [props.flash] : []} key={(id) => id}>
        {() => <View class={`absolute inset-0 ${packClass("Hit", "vignette")}`} />}
      </For>
      <For each={props.parryFlash ? [props.parryFlash] : []} key={(id) => id}>
        {() => <View class="absolute inset-0 border-4 border-accent/80 bg-accent/15 starting:opacity-100 opacity-0 transition-opacity duration-200 mix-blend-screen" />}
      </For>
      <DamageDirection hits={props.hits ?? []} life={props.life} />
      <Show when={props.letterbox}>
        <View class="absolute inset-x-0 top-0 h-[10%] bg-black starting:-translate-y-full exit:-translate-y-full transition-transform duration-300" />
        <View class="absolute inset-x-0 bottom-0 h-[10%] bg-black starting:translate-y-full exit:translate-y-full transition-transform duration-300" />
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<HitFeedbackProps>> = {
  default: { flash: "", critical: true, hits: [{ id: "h1", angle: 0.9, strength: 0.9, kind: "normal" }, { id: "h2", angle: -2.2, strength: 1, kind: "critical" }] },
  calm: { flash: "", critical: false, hits: [{ id: "h1", angle: 0.9, strength: 0.9, kind: "normal" }] },
  critical: { flash: "", critical: true, hits: [{ id: "h1", angle: -2.4, strength: 1, kind: "critical" }] },
};
