import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Show, Text, View, formatNumber, t, packClass } from "@origingame/engine/ui";
import "./shooter.en.strings.ts";

export interface DamageHit {
  id: string;
  /** The damage dealt. */
  amount: number;
  /** normal, headshot, shield (it struck a shield) or kill. */
  kind?: string;
}

export interface ShooterDamageProps {
  class?: string;
  /**
   * The player's latest hits, newest first. The newest stands largest beside
   * the reticle and the older ones step down and away (a phone shows the
   * newest alone); the game trims the list (three or so) and a new row pops
   * in. Read only.
   */
  hits?: ReadonlyArray<DamageHit>;
}

/**
 * Damage the player deals, beside the reticle: the newest hit's figure
 * largest with its word (Headshot) over it, the older ones stepping down and
 * away from the aim. Read only. The rows' pop-in and fade-out transitions
 * have no TSX surface and are dropped.
 */
export function ShooterDamage(props: ShooterDamageProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-damage @container/shooter-damage flex-col items-start max-w-full pointer-events-none text-fg ${props.class ?? ""}`} role="log" label={t("shooter.dealt.name")} data-compact={dock?.().compact}>
      <For each={props.hits ?? []} key={(h) => h.id}>
        {(h, i) => (
          <View
            class={`flex-col items-start ms-0 animate-pop transition duration-fast exit:opacity-0 data-later:ms-9 data-later:opacity-quiet data-third:ms-16 data-third:opacity-muted @max-reflow/shooter-damage:data-later:hidden group-data-compact/dock-shooter-damage:data-later:hidden`}
            data-later={i() >= 1}
            data-third={i() >= 2}
          >
            <Show when={i() < 1 && h().kind == "headshot"}>
              <Text class={`ps-1 text-xs leading-none font-bold tracking-kicker uppercase italic whitespace-nowrap @max-reflow/shooter-damage:tracking-normal group-data-compact/dock-shooter-damage:tracking-normal ${packClass("Hud", "text")} text-gold`}>
                {t("shooter.dealt.headshot")}
              </Text>
            </Show>
            <Show when={i() < 1 && h().kind == "kill"}>
              <Text class={`ps-1 text-xs leading-none font-bold tracking-kicker uppercase italic whitespace-nowrap @max-reflow/shooter-damage:tracking-normal group-data-compact/dock-shooter-damage:tracking-normal ${packClass("Hud", "text")} text-gold`}>
                {t("shooter.dealt.kill")}
              </Text>
            </Show>
            <Text
              class={`pe-1 font-display text-display-xl leading-none font-bold italic tabular-nums whitespace-nowrap text-fg ${packClass("Hud", "text")} data-headshot:bg-linear-to-b data-headshot:from-gold-hi data-headshot:to-gold data-headshot:bg-clip-text data-kill:bg-linear-to-b data-kill:from-gold-hi data-kill:to-gold data-kill:bg-clip-text data-headshot:text-gold data-kill:text-gold data-shield:text-ally-ink @max-reflow/shooter-damage:text-2xl group-data-compact/dock-shooter-damage:text-2xl`}
              data-headshot={h().kind == "headshot"}
              data-kill={h().kind == "kill"}
              data-shield={h().kind == "shield"}
            >
              {formatNumber(h().amount)}
            </Text>
          </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterDamageProps>> = {
  default: {"hits":[{"id":"d2","amount":86,"kind":"headshot"},{"id":"d1","amount":31,"kind":"normal"}]},
  shield: {"hits":[{"id":"s1","amount":24,"kind":"shield"}]},
  kill: {"hits":[{"id":"k3","amount":112,"kind":"kill"},{"id":"k2","amount":45,"kind":"normal"},{"id":"k1","amount":45,"kind":"normal"}]},
  overflow: {"hits":[{"id":"o1","amount":1234567,"kind":"headshot"},{"id":"o2","amount":99999,"kind":"shield"}]},
};
