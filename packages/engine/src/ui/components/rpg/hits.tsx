import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, formatNumber, packClass, Show, t, Text, View } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgHitsProps {
  /** Classes after its own on the column (a placement). */
  class?: string;
  /** The latest damage and healing figures, newest first, keyed rows of { id, amount, kind, call, word }: amount the figure; kind normal, critical (gold and slanted, the largest), burn (damage over time in an ember ink, its word beside it), heal (green with a plus) or miss (no figure, only its call and word), on data-kind; call the words over a critical as the game words them (Critical · Weak point), empty for none; word the figure's kind as the game words it (burn), empty for none. The newest stands largest; when there are older ones it keeps room before it, where they step down and away (a phone shows the newest alone); the game trims the list and places it. Empty draws nothing. */
  hits?: ReadonlyArray<{ id: string; amount: number; kind: string; call: string; word: string }>;
}

/**
 * The damage and healing the fight just dealt, as figures: hits, critical
 * hits, burns, heals and misses, newest first. Beside the fight: a
 * critical hit's figure largest, gold and slanted under its call, older
 * figures stepping down and away, a burn in an ember ink with its word, a
 * heal in green. The game owns every figure and where the page puts them;
 * read only.
 *
 * Also known as: damage numbers, floating combat text, hit numbers, crit numbers, damage popups, heal numbers.
 */
export function RpgHits(props: RpgHitsProps) {
  const dock = useDockedHudSlot();
  return (
    <Show when={(props.hits ?? []).length > 0}>
      <View class={`group/dock-rpg-hits @container/rpg-hits @Layout.content flex-col items-start max-w-full pointer-events-none ${packClass("Hud", "text")} p-2 ${props.class ?? ""}`} role="log" label={t("rpg.hits.name")} data-compact={dock?.().compact}>
        <For each={props.hits ?? []} key={(h) => h.id}>
          {(h, i) => (
          <View class={`group/hits flex-col items-start max-w-full @Layout.text ${packClass("RpgHits", "hit")} data-later:mt-8 data-third:ms-55 data-third:mt-0 data-lead:ms-37.5 group-data-compact/dock-rpg-hits:data-lead:ms-0 group-data-compact/dock-rpg-hits:data-later:hidden`}
            data-lead={i() === 0 && (props.hits ?? []).length > 1}
            data-later={i() >= 1}
            data-third={i() >= 2}
            data-normal={h().kind === "normal"}
            data-burn={h().kind === "burn"}
            data-critical={h().kind === "critical"}
            data-heal={h().kind === "heal"}
            data-miss={h().kind === "miss"}>
            <Show when={h().call}>
              <Text class={`max-w-full @Layout.text ${packClass("RpgHits", "call")} whitespace-normal`}>
                {h().call}
              </Text>
            </Show>
            <View class="flex-row items-baseline @Layout.text max-w-full gap-1">
              <Show when={h().kind !== "miss"}>
                <Text data-critical={h().kind === "critical"} class={`${packClass("RpgHits", "amount")} whitespace-nowrap`}>
                  {h().kind === "heal" ? t("rpg.hits.heal", { amount: formatNumber(h().amount) }) : formatNumber(h().amount)}
                </Text>
              </Show>
              <Show when={h().word}>
                <Text class={`@Layout.text ${packClass("RpgHits", "word")} whitespace-nowrap overflow-hidden`}>
                  {h().word}
                </Text>
              </Show>
            </View>
          </View>
          )}
        </For>
      </View>
    </Show>
  );
}

export const fixtures: Record<string, Partial<RpgHitsProps>> = {
  default: {"hits":[{"id":"h3","amount":2481,"kind":"critical","call":"Critical · Weak point","word":""},{"id":"h2","amount":642,"kind":"normal","call":"","word":""},{"id":"h1","amount":118,"kind":"burn","call":"","word":"burn"}]},
  heal: {"hits":[{"id":"r1","amount":320,"kind":"heal","call":"","word":""}]},
  miss: {"hits":[{"id":"m1","amount":0,"kind":"miss","call":"","word":"Miss"}]},
  overflow: {"hits":[{"id":"o1","amount":12345678,"kind":"critical","call":"Critical · Weak point · Overkill · Backstab","word":""},{"id":"o2","amount":999999,"kind":"burn","call":"","word":"searing flame"}]},
};
