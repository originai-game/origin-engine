import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Show, Text, View, formatNumber, t, packClass } from "@origingame/engine/ui";
import "./shooter.en.strings.ts";

export interface DamageHit {
  /** The hit's key; a new key is a new row. */
  id: string;
  /** The damage dealt, the figure. */
  amount: number;
  /** normal, headshot, shield (it struck a shield) or kill; on the newest hit, headshot and kill put their word (Headshot, Kill) over the figure. Any other value or absent is normal. */
  kind?: string;
}

export interface ShooterDamageProps {
  /** Classes after its own on the column (a placement). */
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
 * The damage the player just dealt, newest first, with headshots and kills
 * called out. Beside the reticle: the newest hit's figure largest with its
 * word (Headshot) over it, the older ones stepping down and away from the
 * aim. Read only. The rows' pop-in and fade-out transitions have no TSX
 * surface and are dropped.
 *
 * Also known as: damage numbers, hit numbers, floating damage, damage popups, combat text, hit feedback.
 */
export function ShooterDamage(props: ShooterDamageProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-damage @container/shooter-damage flex-col items-start max-w-full pointer-events-none ${packClass("ShooterDamage", "root")} ${props.class ?? ""}`} role="log" label={t("shooter.dealt.name")} data-compact={dock?.().compact}>
      <For each={props.hits ?? []} key={(h) => h.id}>
        {(h, i) => (
          <View
            class={`flex-col items-start ms-0 ${packClass("ShooterDamage", "hit")} data-later:ms-9 data-third:ms-16 group-data-compact/dock-shooter-damage:data-later:hidden`}
            data-later={i() >= 1}
            data-third={i() >= 2}
          >
            <Show when={i() < 1 && h().kind == "headshot"}>
              <Text class={`ps-1 ${packClass("ShooterDamage", "tag")} whitespace-nowrap ${packClass("Hud", "text")} ${packClass("ShooterDamage", "tag-ink")}`}>
                {t("shooter.dealt.headshot")}
              </Text>
            </Show>
            <Show when={i() < 1 && h().kind == "kill"}>
              <Text class={`ps-1 ${packClass("ShooterDamage", "tag")} whitespace-nowrap ${packClass("Hud", "text")} ${packClass("ShooterDamage", "tag-ink")}`}>
                {t("shooter.dealt.kill")}
              </Text>
            </Show>
            <Text
              class={`pe-1 ${packClass("ShooterDamage", "amount")} whitespace-nowrap ${packClass("Hud", "text")} ${packClass("ShooterDamage", "amount-hit")}`}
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
