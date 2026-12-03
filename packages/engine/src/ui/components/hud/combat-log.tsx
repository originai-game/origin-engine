import { For, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import "./combat-log.en.strings.ts";

export interface CombatLogLine {
  id: string;
  /** The line as the game words it (Sir Aldric uses Shield Bash on Cultist). */
  text: string;
  /** damage, heal, status, crit or plain inks the line. */
  tone?: string;
  /** Its figure as the game words it (42, +18), large at the line's end; empty for none. */
  detail?: string;
}

export interface CombatLogProps {
  class?: string;
  /** The log, oldest first; only the newest `max` show. */
  lines?: ReadonlyArray<CombatLogLine>;
  /** How many of the newest lines show. Default 6. */
  max?: number;
  /** A small heading over the feed; empty (the default) shows none. */
  title?: string;
}

/**
 * The combat feed: the newest few lines straight over the scene, each on
 * a shade fading into it, its words inked by its tone (damage red, heal
 * green, crit amber and bold, status plain) and its figure large at its
 * end. New lines slide in at the foot; older ones fade as they climb.
 * As wide as a narrow column, never a block over the screen. Read only.
 */
export function RpgCombatLog(props: CombatLogProps) {
  const max = () => Math.max(props.max ?? 6, 1);
  const shown = () => (props.lines ?? []).slice(-max());
  const age = (i: number) => shown().length - 1 - i;
  return (
    <View class={`flex-col items-start gap-y-1 w-pane-xs max-w-full ${props.class ?? ""}`} role="log" live="polite" label={props.title || t("rpg.log.name")}>
      <Show when={props.title}>
        <Text class={`px-2 whitespace-nowrap ${packClass("RpgCombatLog", "title")}`}>{props.title}</Text>
      </Show>
      <For each={shown()} key={(l) => l.id}>
        {(l, i) => (
          <View
            class={`group/line relative flex-row items-center gap-x-3 w-full ps-2.5 pe-3 py-1 ${packClass("RpgCombatLog", "line")} ${packClass("RpgCombatLog", "tone", l().tone === "damage" || l().tone === "heal" || l().tone === "crit" ? l().tone : "plain")}`}
            style={{ opacity: Math.max(1 - age(i()) * 0.14, 0.3) }}
            data-tone-damage={l().tone === "damage"}
            data-tone-heal={l().tone === "heal"}
            data-tone-crit={l().tone === "crit"}
          >
            <View class={`absolute inset-0 pointer-events-none ${packClass("RpgCombatLog", "fade")}`} />
            <View class="absolute inset-y-xs start-0 w-indicator rounded-capsule bg-current pointer-events-none" />
            <Text class={`relative flex-1 min-w-0 ${packClass("RpgCombatLog", "text")}`}>{l().text}</Text>
            <Show when={l().detail}>
              <Text class={`relative shrink-0 whitespace-nowrap ${packClass("RpgCombatLog", "detail")}`} cue={l().tone === "crit" ? "stamp" : "pop"}>{l().detail}</Text>
            </Show>
          </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<CombatLogProps>> = {
  default: {
    lines: [
      { id: "l1", text: "Cultist hits Sir Aldric", tone: "damage", detail: "-18" },
      { id: "l2", text: "Sir Aldric uses Shield Bash", tone: "plain", detail: "42" },
      { id: "l3", text: "Cultist is Stunned", tone: "status", detail: "" },
      { id: "l4", text: "Mira casts Renew on Sir Aldric", tone: "heal", detail: "+36" },
      { id: "l5", text: "Kael lands a critical Backstab", tone: "crit", detail: "184" },
      { id: "l6", text: "Ashbound Thrall burns Mira", tone: "damage", detail: "-27" },
    ],
  },
  titled: {
    title: "Combat",
    max: 4,
    lines: [
      { id: "a", text: "You hit Ashen Colossus", tone: "plain", detail: "312" },
      { id: "b", text: "Ashen Colossus casts Cataclysm", tone: "status", detail: "" },
      { id: "c", text: "Cataclysm hits you", tone: "damage", detail: "-940" },
      { id: "d", text: "Second Wind", tone: "heal", detail: "+420" },
    ],
  },
  empty: { lines: [] },
};
