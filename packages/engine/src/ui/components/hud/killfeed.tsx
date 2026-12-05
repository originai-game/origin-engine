import { For, Icon, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import "./killfeed.en.strings.ts";
import { HudPlate } from "./hud-plate";

export interface KillfeedRow {
  /** A stable key for the row, unique in the feed. */
  id: string;
  /** The killer's name. */
  killer: string;
  /** The victim's name. */
  victim: string;
  /** The weapon's name, written after its glyph; empty is none. */
  weapon?: string;
  /** The weapon's class, drawn as a glyph before its name: rifle, smg, pistol, shotgun or sniper (a crosshair), launcher (a bomb) or melee (a sword); empty or any other value draws no glyph, leaving the weapon's name in words. */
  kind?: string;
  /** A headshot: an HS tag after the victim. */
  headshot?: boolean;
  /** The player took part (the row's edge is lit and the player's name takes the HUD's accent). */
  self?: boolean;
  /** Ally or enemy, the killer's side (the victim takes the other); empty for FFA neutral ink. */
  team?: string;
}

export interface KillfeedProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The eliminations to show, newest first. The game trims old rows (a phone shows the two newest upright, three on its side); a new row slides in and an old one stays whole until it fades out over its last 300 ms. */
  rows?: ReadonlyArray<KillfeedRow>;
}

const KIND_ICON: Record<string, string> = {
  rifle: "crosshair",
  smg: "crosshair",
  pistol: "crosshair",
  shotgun: "crosshair",
  sniper: "crosshair",
  launcher: "bomb",
  melee: "sword",
};

/**
 * Who eliminated whom and with what: a feed of kill rows (killer, weapon,
 * victim, headshot), newest first. At the screen's top corner: each row
 * the killer, the weapon icon and name, and the victim, a headshot tag,
 * names in their side's colour, each row its own compact translucent
 * capsule (HudPlate ribbon) with a start mark in the killer's side's
 * colour (the HUD's accent for the player's own rows). Read only.
 *
 * Also known as: kill log, elimination feed, frag feed, death feed, kill ticker.
 */
export function Killfeed(props: KillfeedProps) {
  return (
    <View class={`flex-col items-end max-w-full gap-y-1 ${packClass("Killfeed", "root")} ${props.class ?? ""}`} role="log" label={t("shooter.killfeed.name")}>
      <For each={props.rows ?? []} key={(r) => r.id}>
        {(r) => {
          const team = () => r().team ?? "";
          const kindIcon = () => KIND_ICON[r().kind ?? ""] ?? "";
          const killerTone = () =>
            team() === "ally"
              ? r().self ? packClass("Killfeed", "ink", "self") : packClass("Killfeed", "ink", "ally")
              : team() === "enemy"
                ? packClass("Killfeed", "ink", "foe")
                : r().self ? packClass("Killfeed", "ink", "self") : packClass("Killfeed", "ink", "neutral");
          const victimTone = () =>
            team() === "ally"
              ? packClass("Killfeed", "ink", "foe")
              : team() === "enemy"
                ? r().self ? packClass("Killfeed", "ink", "self") : packClass("Killfeed", "ink", "ally")
                : packClass("Killfeed", "ink", "victim");
          return (
            <HudPlate
              variant="ribbon"
              accent="start"
              tone={r().self ? "accent" : team() === "ally" ? "ally" : team() === "enemy" ? "foe" : "accent"}
              compact
              class={`items-center @Layout.text max-w-full overflow-hidden ps-3 ${packClass("Feed", "row")} ${r().self ? packClass("Feed", "row", "self") : ""}`}
              label={t("shooter.killfeed.row", { killer: r().killer, victim: r().victim, weapon: r().weapon ?? "" })}
            >
              <Text class={`@Layout.text whitespace-nowrap truncate ${packClass("Feed", "name")} ${killerTone()}`}>
                {r().killer}
              </Text>
              <Show when={kindIcon() !== ""}>
                <Icon class={`@Layout.content size-icon-xl ${packClass("Killfeed", "weapon")}`} name={kindIcon()} />
              </Show>
              <Show when={(r().weapon ?? "") !== ""}>
                <Text class={`@Layout.text whitespace-nowrap truncate ${packClass("Feed", "weapon")}`}>{r().weapon ?? ""}</Text>
              </Show>
              <Text class={`@Layout.text whitespace-nowrap truncate ${packClass("Feed", "name")} ${victimTone()}`}>
                {r().victim}
              </Text>
              <Show when={r().headshot}>
                <Text class={`@Layout.content ${packClass("Killfeed", "headshot")} whitespace-nowrap ${packClass("Chip", "frame")}`}>
                  {t("shooter.killfeed.hs")}
                </Text>
              </Show>
            </HudPlate>
          );
        }}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<KillfeedProps>> = {
  default: {"rows":[{"id":"k3","killer":"You","victim":"Vanta","weapon":"VK-7 Carbine","kind":"rifle","headshot":true,"self":true,"team":"ally"},{"id":"k2","killer":"Quill","victim":"Okonkwo-Reyes","weapon":"Hollow SMG","kind":"smg","headshot":false,"self":false,"team":"ally"},{"id":"k1","killer":"Vanta","victim":"Moraine","weapon":"Talon AR","kind":"rifle","headshot":false,"self":false,"team":"enemy"}]},
  words: {"rows":[{"id":"w2","killer":"Halden","victim":"Kestrel","weapon":"Brace-12","kind":"","headshot":true,"self":true,"team":"enemy"},{"id":"w1","killer":"Sable","victim":"Quill","weapon":"Pike .50","kind":"sniper","headshot":false,"self":false,"team":"ally"}]},
  long: {"rows":[{"id":"l1","killer":"AVeryLongPlayerNameThatOverflows","victim":"AnotherExtremelyLongName_42","weapon":"Lancet DMR Extended Marksman Rifle","kind":"","headshot":true,"self":false,"team":"enemy"}]},
};
