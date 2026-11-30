import { For, Icon, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import "./world.en.strings.ts";

export interface NameplateProps {
  class?: string;
  /** The unit it sits over, by its bits (0: use at). */
  entity?: number;
  /** A world point it sits over without an entity (x y z). */
  at?: string;
  /** World units above the point (its head). */
  height?: number;
  /** The name, in the reaction's ink; a long one scrolls on one line. */
  name: string;
  /** A line under it in small capitals (a role, a guild); empty is none. */
  title?: string;
  /** Its level on a chip as the game words it (32); empty is none, a boss's empty level draws a skull. */
  level?: string;
  /** Its colour: neutral (empty), friendly, hostile or player. */
  reaction?: string;
  /** Health 0 to 1 for a skewed bar cut in quarters under the name; negative draws none (a friendly NPC that cannot be hurt). When it drops, a cream ghost of what was lost holds 400 ms and drains in 300 ms. At 0.25 or less the rim turns danger and breathes, and the percent shows. */
  health?: number;
  /** An absorb after the health, 0 to 1, in cyan. */
  shield?: number;
  /** The spell it is casting; empty is nothing. A boss or a caster sits above the interaction prompt when plates overlap. */
  castName?: string;
  /** How far the cast is, 0 to 1 (the game's progress, read every tick). */
  castProgress?: number;
  /** The cast's time left as the game words it (1.2); empty is none. */
  castTime?: string;
  /** The cast: casting (empty), locked (it can't be interrupted: steel grey with a shield mark) or interrupted (a red hatch and the word; the game shows it 600 ms, then clears castName). */
  castState?: string;
  /** A class, quest or role icon before the name; empty is none. */
  icon?: string;
  /** An elite: a gold level chip, gold wings at the bar's ends and a gold rim. */
  elite?: boolean;
  /** A boss: as an elite, with its name in tracked capitals, a longer bar and the percent. */
  boss?: boolean;
  /** The player's target: 1.14 times larger, its name and rim white, white brackets that close in 120 ms; drawn over the rest. */
  targeted?: boolean;
  /** Dead: the name greys and the bars go. */
  dead?: boolean;
  /** Dead with loot: Lootable in gold under the name. */
  lootable?: boolean;
  /** Far or crowded: only the bar (no name, title or cast). */
  compact?: boolean;
  /** Hidden past this many world units (80). */
  maxDistance?: number;
  /** Distance at which the nameplate is drawn at scale 1. */
  scaleAt?: number;
  /** Minimum world-distance scale. */
  scaleMin?: number;
  /** Maximum world-distance scale. */
  scaleMax?: number;
  /** Behaviour when behind world geometry. Default "fade". */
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
 * A unit's plate over its head: the level chip and the name in its
 * reaction's ink, its title in small capitals, its health as a bar cut in
 * quarters (a cream ghost of a hit, the shield after the fill) and the
 * cast row (the spell and its time over a thin bar), all on a HUD plate
 * (compact, the bar alone, has none).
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
      class={`@container/nameplate group -translate-x-1/2 -translate-y-full pointer-events-none flex-col items-center gap-y-0.5 w-max max-w-full leading-tight ${props.compact ? "" : packClass("Plate", "frame", "tight")} ${props.class ?? ""}`}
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
        <View class="flex-row items-center justify-center gap-x-1 max-w-full @Layout.text">
          <Show when={level() !== ""} fallback={
            <Show when={props.boss}>
              <View class="@Layout.content flex-row items-center justify-center h-icon-xs w-icon-sm rounded-control bg-raised-pressed" label={t("world.nameplate.boss")}>
                <Icon class="size-icon-xxs text-fg" name="skull" />
              </View>
            </Show>
          }>
            <View class="@Layout.content flex-row items-center justify-center h-icon-xs min-w-icon-sm px-1 rounded-control bg-raised-pressed group-data-elite:bg-gold group-data-elite:text-gold-fg group-data-dead:grayscale" label={t("world.nameplate.level", { level: level() })}>
              <Text class="text-2xs leading-none font-bold tabular-nums">{level()}</Text>
            </View>
          </Show>
          <Show when={icon() !== ""}>
            <Icon class="@Layout.content size-icon-sm" name={icon()} />
          </Show>
          <Text class="@Layout.text max-w-4xl text-reading font-semibold whitespace-nowrap truncate text-gold group-data-reaction-hostile:text-danger group-data-reaction-friendly:text-success group-data-reaction-player:text-hud-accent-ink group-data-boss:max-w-5xl group-data-boss:text-base group-data-boss:font-bold group-data-boss:tracking-md group-data-boss:uppercase group-data-targeted:text-fg group-data-dead:text-fg-muted">{props.name}</Text>
        </View>
        <Show when={title() !== ""}>
          <Text class="@Layout.text max-w-4xl text-2xs font-semibold tracking-wide uppercase whitespace-nowrap truncate text-fg-muted">{title()}</Text>
        </Show>
        <Show when={props.dead && props.lootable}>
          <Text role="status" class="text-2xs font-bold tracking-wide uppercase whitespace-nowrap text-gold">{t("world.nameplate.lootable")}</Text>
        </Show>
      </Show>
      <Show when={health() >= 0 && !props.dead}>
        <View class="relative flex-row items-center gap-x-1.25">
          <View
            class={`relative h-meter w-xxl rounded-capsule bg-track group-data-boss:h-dot-lg group-data-boss:w-5xl group-data-compact:h-meter-thin group-data-compact:w-lg ${props.targeted ? (elite() ? "ring-regular ring-knob" : "shadow-glow shadow-sheen ring-regular ring-knob") : elite() ? "shadow-plate ring ring-gold" : "shadow-plate ring ring-rim"}`}
            role="meter"
            label={t("world.nameplate.health")}
            valueMin={0}
            valueMax={1}
            valueNow={hp()}
            valueText={`${formatNumber(hp() * 100, { decimals: 0 })}%`}
          >
            <View class="absolute inset-0 rounded-capsule overflow-hidden">
              <View class="absolute left-0 top-0 bottom-0 bg-gold-hi transition-layout duration-control delay-slow ease-out" style={{ width: `${hp() * 100}%` }} />
              <View class="absolute left-0 top-0 bottom-0 bg-linear-to-b from-sheen to-transparent to-50% bg-gold group-data-reaction-hostile:bg-danger group-data-reaction-friendly:bg-success group-data-reaction-player:bg-hud-accent" style={{ width: `${hp() * 100}%` }} />
              <Show when={(props.shield ?? 0) > 0}>
                <View class="absolute top-0 bottom-0 bg-linear-to-b from-sheen to-transparent to-42% bg-info" style={{ left: `${Math.min(hp(), 1 - Math.min(props.shield ?? 0, 1)) * 100}%`, width: `${Math.min(props.shield ?? 0, 1) * 100}%` }} />
              </Show>
              <For each={[1, 2, 3]} key={(i) => i}>
                {(i) => <View class="absolute top-0 bottom-0 w-line bg-fg-muted" style={{ left: `${i() * 25}%` }} />}
              </For>
            </View>
            <Show when={low()}>
              <View class="absolute inset-0 rounded-capsule shadow-glow shadow-foe ring ring-foe animate-pulse" />
            </Show>
          </View>
          <Show when={(props.boss || low()) && !props.compact}>
            <Text class="@Layout.content text-xs leading-none font-bold tabular-nums whitespace-nowrap group-data-low:text-danger">{`${formatNumber(hp() * 100, { decimals: 0 })}%`}</Text>
          </Show>
        </View>
      </Show>
      <Show when={castName() !== "" && !props.compact && !props.dead}>
        <View
          class="group/cast flex-col gap-y-px min-w-3xl max-w-6xl mt-px"
          role="status"
          label={castState() === "locked" ? t("world.nameplate.uninterruptible", { spell: castName() }) : castState() === "interrupted" ? t("world.nameplate.interrupted") : t("world.nameplate.casting", { spell: castName() })}
          data-state-locked={castState() === "locked"}
          data-state-interrupted={castState() === "interrupted"}
        >
          <View class="flex-row items-center gap-x-1.5 @Layout.text text-2xs leading-tight font-bold tracking-md uppercase whitespace-nowrap text-warn group-data-state-locked/cast:text-fg-muted group-data-state-interrupted/cast:text-fg">
            <Icon class="@Layout.content -me-0.75 size-icon-xxs" name={castState() === "locked" ? "shield" : castState() === "interrupted" ? "close" : "bolt"} />
            <Text class="@Layout.viewport max-w-4xl truncate">{castState() === "interrupted" ? t("world.nameplate.interrupted") : castName()}</Text>
            <Show when={castTime() !== "" && castState() !== "interrupted"}>
              <Text class="@Layout.content tracking-normal tabular-nums text-fg">{castTime()}</Text>
            </Show>
          </View>
          <View class="relative h-meter-thin rounded-capsule overflow-hidden bg-track ring ring-warn group-data-state-locked/cast:ring group-data-state-locked/cast:ring-entry-grain group-data-state-interrupted/cast:shadow-glow group-data-state-interrupted/cast:shadow-foe group-data-state-interrupted/cast:ring group-data-state-interrupted/cast:ring-foe">
            <View class="absolute left-0 top-0 bottom-0 rounded-capsule bg-linear-to-r from-warn via-warn via-80% to-sheen shadow-glow-sm shadow-warn group-data-state-locked/cast:bg-linear-to-r group-data-state-locked/cast:from-fg-muted group-data-state-locked/cast:via-fg group-data-state-locked/cast:via-85% group-data-state-locked/cast:to-sheen group-data-state-locked/cast:shadow-none group-data-state-interrupted/cast:bg-danger group-data-state-interrupted/cast:shadow-none" style={{ width: `${castFill() * 100}%` }} />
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
