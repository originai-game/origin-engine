import { Icon, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { HudBar } from "../hud/bar";
import "./world.en.strings.ts";

export interface NameplateProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The unit it sits over, by its bits (0: use at). Default 0. */
  entity?: number;
  /** A world point it sits over without an entity (x y z), in world units; a missing or unreadable part is 0. Default "0 0 0". */
  at?: string;
  /** World units above the point (its head). Default 0. */
  height?: number;
  /** The name, in the reaction's ink; a long one scrolls on one line. */
  name: string;
  /** A line under it in small capitals (a role, a guild); empty is none. */
  title?: string;
  /** Its level on a chip as the game words it (32); empty is none, a boss's empty level draws a skull. */
  level?: string;
  /** Its colour: neutral (empty), friendly, hostile or player; the health bar takes it too (hostile red, neutral amber, a player's in the mana style). */
  reaction?: string;
  /** Health 0 to 1 for a skewed bar cut in quarters under the name; negative draws none (a friendly NPC that cannot be hurt). When it drops, a cream ghost of what was lost holds 400 ms and drains in 300 ms. At 0.25 or less the rim turns danger and breathes, and the percent shows. */
  health?: number;
  /** An absorb after the health, 0 to 1, in cyan; 0 or omitted: none. */
  shield?: number;
  /** The spell it is casting; empty is nothing. A boss or a caster sits above the interaction prompt when plates overlap. */
  castName?: string;
  /** How far the cast is, 0 to 1 (the game's progress, read every tick); interrupted fills it. Default 0. */
  castProgress?: number;
  /** The cast's time left as the game words it (1.2); empty is none. */
  castTime?: string;
  /** The cast: casting (empty), locked (it can't be interrupted: steel grey with a shield mark) or interrupted (a red hatch and the word; the game shows it 600 ms, then clears castName). */
  castState?: string;
  /** A class, quest or role icon before the name; empty is none. */
  icon?: string;
  /** An elite: a gold level chip, gold wings at the bar's ends and a gold rim. Default false. */
  elite?: boolean;
  /** A boss: as an elite, with its name in tracked capitals, a longer bar and the percent. Default false. */
  boss?: boolean;
  /** The player's target: 1.14 times larger, its name and rim white, white brackets that close in 120 ms; drawn over the rest. Default false. */
  targeted?: boolean;
  /** Dead: the name greys and the bars and cast go. Default false. */
  dead?: boolean;
  /** Dead with loot: Lootable in gold under the name; ignored while alive. Default false. */
  lootable?: boolean;
  /** Far or crowded: only the bar (no name, title or cast). Default false. */
  compact?: boolean;
  /** Hidden past this many world units from the camera (80 suits most games); zero or omitted is unlimited. */
  maxDistance?: number;
  /** Distance in world units at which the nameplate is drawn at scale 1 (nearer is larger); zero or omitted turns distance scaling off. */
  scaleAt?: number;
  /** Minimum world-distance scale when `scaleAt` is set. Default 0.5. */
  scaleMin?: number;
  /** Maximum world-distance scale when `scaleAt` is set. Default 1.5. */
  scaleMax?: number;
  /** Behaviour when behind world geometry: fade draws it faint, hide hides it, none leaves it. Default "fade". */
  occlusion?: "fade" | "hide" | "none";
}

function parsePoint(at?: string): [number, number, number] {
  const parts = (at ?? "0 0 0").trim().split(/\s+/).map(Number);
  return [
    Number.isFinite(parts[0]) ? parts[0]! : 0,
    Number.isFinite(parts[1]) ? parts[1]! : 0,
    Number.isFinite(parts[2]) ? parts[2]! : 0,
  ];
}

/**
 * Names a character or creature over its head and shows its health, level
 * and the spell it is casting, from `name`, `health`, `level` and `castName`.
 * A unit's plate over its head: the level chip and the name in its
 * reaction's ink, its title in small capitals, its health as a bar cut in
 * quarters (a bright ghost of a hit, the shield after the fill) and the
 * cast row (the spell and its time over a thin bar), frameless over the
 * scene in large outlined type that reads at a distance (`Hud.text`).
 *
 * Also known as: name tag, enemy health bar, unit frame, overhead name, mob plate, cast bar, floating health bar.
 */
export function Nameplate(props: NameplateProps) {
  const reaction = () => ((props.reaction ?? "") == "" ? "neutral" : (props.reaction ?? ""));
  const level = () => props.level ?? "";
  const title = () => props.title ?? "";
  const icon = () => props.icon ?? "";
  const castName = () => props.castName ?? "";
  const castState = () => ((props.castState ?? "") == "" ? "casting" : (props.castState ?? ""));
  const castTime = () => props.castTime ?? "";
  const health = () => props.health ?? -1;
  const hp = () => Math.min(Math.max(health(), 0), 1);
  const low = () => health() >= 0 && health() <= 0.25 && !props.dead;
  const elite = () => (props.elite || props.boss) === true;
  const castFill = () => (castState() === "interrupted" ? 1 : Math.min(Math.max(props.castProgress ?? 0, 0), 1));
  const healthKind = () => (reaction() === "player" ? "mana" : "health");
  const healthTone = () =>
    reaction() === "hostile"
      ? props.boss
        ? "boss"
        : "low"
      : reaction() === "neutral"
        ? "warn"
        : undefined;
  return (
    <View
      anchor={props.entity ? (props.entity as Entity) : parsePoint(props.at)}
      lift={[0, props.height ?? 0, 0]}
      declutter="stack"
      occlusion={props.occlusion ?? "fade"}
      maxDistance={props.maxDistance}
      scaleAt={props.scaleAt}
      scaleMin={props.scaleMin}
      scaleMax={props.scaleMax}
      class={`@container/nameplate group -translate-x-1/2 -translate-y-full pointer-events-none flex-col items-center gap-y-0.5 w-max max-w-full ${packClass("Nameplate", "root")} ${packClass("Hud", "text")} ${props.class ?? ""}`}
      label={props.name}
      data-boss={props.boss}
      data-compact={props.compact}
      data-targeted={props.targeted}
      data-elite={elite()}
      data-dead={props.dead}
      data-low={low()}
      data-reaction-friendly={reaction() === "friendly"}
      data-reaction-hostile={reaction() === "hostile"}
      data-reaction-player={reaction() === "player"}
    >
      <Show when={!props.compact}>
        <View class="flex-row items-center justify-center gap-x-1.5 max-w-full @Layout.text">
          <Show when={level() !== ""} fallback={
            <Show when={props.boss}>
              <Badge tone="gold" variant="solid" class="px-1 py-0" label={t("world.nameplate.boss")}>
                <Icon class="size-icon-sm" name="skull" />
              </Badge>
            </Show>
          }>
            <Badge
              tone={elite() ? "gold" : "neutral"}
              variant={elite() ? "solid" : "soft"}
              class={`px-1.5 py-0 ${packClass("Nameplate", "level")}`}
              label={t("world.nameplate.level", { level: level() })}
            >
              {level()}
            </Badge>
          </Show>
          <Show when={icon() !== ""}>
            <Icon class="@Layout.content size-icon-lg text-shadow-tag" name={icon()} />
          </Show>
          <Text class={`@Layout.text max-w-6xl whitespace-nowrap truncate group-data-boss:max-w-7xl ${packClass("Nameplate", "name")}`}>{props.name}</Text>
        </View>
        <Show when={title() !== ""}>
          <Text class={`@Layout.text max-w-4xl whitespace-nowrap truncate ${packClass("Nameplate", "title")}`}>{title()}</Text>
        </Show>
        <Show when={props.dead && props.lootable}>
          <Text role="status" class={`whitespace-nowrap ${packClass("Nameplate", "lootable")}`}>{t("world.nameplate.lootable")}</Text>
        </Show>
      </Show>
      <Show when={health() >= 0 && !props.dead}>
        <View class="relative flex-row items-center gap-x-1.25">
          <View class="relative">
            <HudBar
              value={hp()}
              max={1}
              kind={healthKind()}
              tone={healthTone()}
              segment={0.25}
              low={low()}
              shield={props.shield}
              shieldMax={(props.shield ?? 0) > 0 ? 1 : 0}
              name={t("world.nameplate.health")}
              valueText={`${formatNumber(hp() * 100, { decimals: 0 })}%`}
              class={`w-5xl h-meter-thick group-data-boss:w-7xl group-data-compact:h-meter-lg group-data-compact:w-3xl ${props.targeted ? (elite() ? packClass("Nameplate", "health", "targeted-elite") : packClass("Nameplate", "health", "targeted")) : elite() ? packClass("Nameplate", "health", "elite") : ""}`}
            />
            <Show when={low()}>
              <View class={`absolute inset-0 ${packClass("Nameplate", "low")} pointer-events-none`} />
            </Show>
          </View>
          <Show when={(props.boss || low()) && !props.compact}>
            <Text class={`@Layout.content whitespace-nowrap ${packClass("Nameplate", "percent")}`}>{`${formatNumber(hp() * 100, { decimals: 0 })}%`}</Text>
          </Show>
        </View>
      </Show>
      <Show when={castName() !== "" && !props.compact && !props.dead}>
        <View
          class="group/cast flex-col gap-y-0.5 min-w-4xl max-w-6xl mt-0.5"
          role="status"
          label={castState() === "locked" ? t("world.nameplate.uninterruptible", { spell: castName() }) : castState() === "interrupted" ? t("world.nameplate.interrupted") : t("world.nameplate.casting", { spell: castName() })}
          data-state-locked={castState() === "locked"}
          data-state-interrupted={castState() === "interrupted"}
        >
          <View class={`flex-row items-center gap-x-1.5 @Layout.text whitespace-nowrap ${packClass("Nameplate", "cast")}`}>
            <Icon class="@Layout.content size-icon-sm" name={castState() === "locked" ? "shield" : castState() === "interrupted" ? "close" : "bolt"} />
            <Text class="@Layout.viewport max-w-5xl truncate">{castState() === "interrupted" ? t("world.nameplate.interrupted") : castName()}</Text>
            <Show when={castTime() !== "" && castState() !== "interrupted"}>
              <Text class={`@Layout.content ${packClass("Nameplate", "cast-time")}`}>{castTime()}</Text>
            </Show>
          </View>
          <View class={`relative h-meter overflow-hidden ${packClass("Nameplate", "cast-track")}`}>
            <View class={`absolute left-0 top-0 bottom-0 ${packClass("Nameplate", "cast-fill")}`} style={{ width: `${castFill() * 100}%` }} />
          </View>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<NameplateProps>> = {
  default: {"entity":0,"at":"0 0 0","height":2.1,"name":"Vorric the Hollow","title":"Ashbound Ritualist","level":"43","reaction":"hostile","health":0.91,"shield":0.18,"castName":"Shadow Volley","castProgress":0.64,"castTime":"1.2","castState":"","icon":"","elite":true,"boss":false,"targeted":false,"dead":false,"lootable":false,"compact":false,"maxDistance":80},
  friendly: {"name":"Mira Ashgrove","title":"Warden’s Scout","level":"","reaction":"friendly","health":-1,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false},
  neutral: {"name":"Old Tam","title":"Ferryman","level":"12","reaction":"","health":1,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false},
  hostile: {"name":"Ashbound Thrall","title":"","level":"41","reaction":"hostile","health":0.78,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false},
  player: {"name":"Sylvenne","title":"Ninefold Wardens","level":"42","reaction":"player","health":0.86,"shield":0.1,"castName":"","castProgress":0,"castTime":"","elite":false},
  boss: {"name":"Ashen Colossus","title":"Warden of the Ninefold Gate","level":"","reaction":"hostile","health":0.58,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false,"boss":true},
  targeted: {"name":"Ashbound Thrall","title":"","level":"41","reaction":"hostile","health":0.78,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false,"targeted":true},
  low: {"name":"Ashbound Thrall","title":"","level":"41","reaction":"hostile","health":0.22,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false},
  casting: {"castState":""},
  locked: {"name":"Ashen Colossus","title":"Warden of the Ninefold Gate","level":"","health":0.58,"shield":0,"castName":"Cataclysm","castProgress":0.62,"castTime":"2.4","castState":"locked","elite":false,"boss":true,"targeted":true},
  interrupted: {"castProgress":1,"castTime":"","castState":"interrupted"},
  dead: {"name":"Ashbound Thrall","title":"","level":"41","reaction":"hostile","health":0,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false,"dead":true,"lootable":true},
  compact: {"name":"Ashbound Thrall","title":"","level":"41","reaction":"hostile","health":0.62,"shield":0,"castName":"","castProgress":0,"castTime":"","elite":false,"compact":true},
  overflow: {"name":"Ysolde the Unbroken, Warden of the Ninefold Gate","title":"Guardian of the Eastern Marches and the Ninefold Gate","level":"120","reaction":"hostile","health":0.12,"shield":0.15,"castName":"Ritual of the Ninefold Gate Unending","castProgress":0.85,"castTime":"12.4","castState":"","elite":false,"boss":true,"targeted":true},
};
