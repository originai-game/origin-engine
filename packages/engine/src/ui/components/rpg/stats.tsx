import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Scroll, Show, Text, View } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgStatsProps {
  /** Classes after its own on the sheet (a placement, a size). */
  class?: string;
  /** The sheet's heading (Stats); also its label. */
  title: string;
  /** The character's name, under the portrait. */
  name: string;
  /** The class and level line as the game words it (Ranger · Level 12); empty hides it. */
  line: string;
  /** A portrait texture (og.load.texture); 0 draws the glyph in its place. */
  portrait: Texture | 0;
  /** The icon drawn when there is no portrait (default person). */
  glyph?: string;
  /** Unspent points as the game words it (3 points to spend), lit gold on the portrait's foot; empty hides it. */
  points: string;
  /** The primary attributes as medallions, keyed rows of { id, icon, label, value, bonus, tone }: icon an atlas icon in the medallion; value the big figure; bonus what gear or effects add (+4), empty hides it; tone down inks the bonus in danger (a penalty), any other value or absent leaves it as a gain. Empty hides the medallions. */
  attributes?: ReadonlyArray<{ id: string; icon: string; label: string; value: string; bonus: string; tone?: string }>;
  /** The derived-stat sections in order, keyed rows of { id, label } (Offense, Defense, Resistances). */
  groups?: ReadonlyArray<{ id: string; label: string }>;
  /** The derived stats, keyed rows of { id, group, icon, label, value, tone }: group a section's id (a row whose group is not listed is not shown); value as the game words it; tone up (raised, success) or down (lowered, danger), empty for neither. */
  rows?: ReadonlyArray<{ id: string; group: string; icon: string; label: string; value: string; tone: string }>;
}

/**
 * A character's stats in full: primary attributes with their bonuses,
 * derived stats in sections marked raised or lowered, and the name, class
 * line and unspent points. A character stats sheet that fills its frame: the
 * portrait standing in a lit well with the name, class line and unspent
 * points under it; the primary attributes as octagonal medallions with big
 * figures; and the derived stats in titled sections of icon cells, raised
 * ones in the success colour and lowered ones in danger. Read only; the stat
 * sections scroll inside the frame's height.
 *
 * Also known as: stat sheet, attributes screen, character stats, derived stats, stat screen, stat points.
 */
export function RpgStats(props: RpgStatsProps) {
  return (
    <View class={`@container/stats-body @Layout.pane flex-col size-full gap-4 ${packClass("Panel", "frame")} ${packClass("RpgStats", "frame")} ${props.class ?? ""}`} label={props.title}>
      <View class={`flex-row items-center w-full gap-3 @Layout.content ${packClass("Panel", "header")}`}>
        <Text class={`@Layout.text ${packClass("Panel", "title")}`} role="heading" level={2}>{props.title}</Text>
      </View>
      <View class="flex-row @max-reflow/stats-body:flex-col items-stretch w-full @Layout.fill gap-5 @max-reflow/stats-body:gap-3">
        {/* Hero: portrait, name, line, points */}
        <View class={`relative flex-col items-center w-2/5 max-w-pane-sm @max-reflow/stats-body:w-full @max-reflow/stats-body:max-w-full @Layout.content gap-2 overflow-hidden ${packClass("RpgStats", "hero")}`}>
          <View class={`absolute inset-0 pointer-events-none ${packClass("RpgStats", "hero-glow")}`} />
          <View class={`relative w-full @Layout.fill @max-reflow/stats-body:h-6xl min-h-5xl flex-col items-center justify-center overflow-hidden ${packClass("RpgStats", "portrait")}`}>
            <Show when={props.portrait !== 0} fallback={<Icon class={`size-4xl @max-reflow/stats-body:size-3xl ${packClass("RpgStats", "portrait-icon")}`} name={props.glyph || "person"} />}>
              <Image class="absolute inset-0 size-full object-cover" src={props.portrait} label="" />
            </Show>
            <View class={`absolute inset-x-0 bottom-0 h-1/3 pointer-events-none ${packClass("RpgStats", "portrait-shade")}`} />
            <Show when={props.points}>
              <View class={`absolute bottom-sm flex-row items-center gap-1.5 ${packClass("RpgStats", "points")}`} role="status" cue="beat" cueKey={props.points}>
                <Icon class="size-icon-lg" name="plus" />
                <Text class="whitespace-nowrap">{props.points}</Text>
              </View>
            </Show>
          </View>
          <View class="relative flex-col items-center w-full gap-0.5 px-3 pb-3 @Layout.content">
            <Text class={`max-w-full text-center ${packClass("RpgStats", "name")}`} role="heading" level={3}>{props.name}</Text>
            <Show when={props.line}>
              <Text class={`max-w-full text-center ${packClass("RpgStats", "line")}`}>{props.line}</Text>
            </Show>
          </View>
        </View>
        {/* Attributes and derived stats */}
        <View class="flex-col @Layout.fill gap-4">
          <Show when={(props.attributes ?? []).length}>
            <View class={`@Layout.grid grid-cols-6 @max-reflow/stats-body:grid-cols-3 gap-3 w-full @Layout.content`} role="list">
              <For each={props.attributes ?? []} key={(a) => a.id}>
                {(a) => (
                  <View class={`group/attr flex-col items-center gap-0.5 py-1.5 px-2 ${packClass("RpgStats", "attribute")}`} role="listitem" label={`${a().label} ${a().value}`} data-down={a().tone === "down"}>
                    <View class={`relative size-xl flex-row items-center justify-center ${packClass("RpgStats", "medallion")}`}>
                      <Icon class={`size-icon-xl ${packClass("RpgStats", "medallion-icon")}`} name={a().icon} />
                    </View>
                    <Text class={`whitespace-nowrap ${packClass("RpgStats", "attribute-value")} ${packClass("Count", "roll")}`} cue="beat" cueKey={a().value}>{a().value}</Text>
                    <Text class={`max-w-full text-center ${packClass("RpgStats", "attribute-label")}`}>{a().label}</Text>
                    <Show when={a().bonus}>
                      <Text class={`whitespace-nowrap ${packClass("RpgStats", "attribute-bonus")}`}>{a().bonus}</Text>
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </Show>
          <Scroll class="@Layout.viewport w-full mask-scroll-y" contentClass="@Layout.content w-full">
            <View class="@Layout.grid grid-cols-2 @max-reflow/stats-body:grid-cols-1 gap-3 w-full">
              <For each={props.groups ?? []} key={(g) => g.id}>
                {(g) => (
                  <View class={`flex-col gap-1.5 ${packClass("RpgStats", "group")}`} role="group" label={g().label}>
                    <Text class={packClass("RpgStats", "group-title")} role="heading" level={3}>{g().label}</Text>
                    <View class="@Layout.grid grid-cols-2 gap-2 w-full" role="list">
                      <For each={(props.rows ?? []).filter((r) => r.group === g().id)} key={(r) => r.id}>
                        {(r) => (
                          <View class={`group/stat flex-row items-center gap-2.5 px-2.5 py-1.5 ${packClass("RpgStats", "stat")}`} role="listitem" label={`${r().label} ${r().value}`} data-up={r().tone === "up"} data-down={r().tone === "down"}>
                            <Icon class={`size-icon-xl @Layout.content ${packClass("RpgStats", "stat-icon")}`} name={r().icon} />
                            <View class="flex-col @Layout.text">
                              <Text class={`whitespace-nowrap ${packClass("RpgStats", "stat-value")}`} cue="beat" cueKey={r().value}>{r().value}</Text>
                              <Text class={`max-w-full ${packClass("RpgStats", "stat-label")}`}>{r().label}</Text>
                            </View>
                          </View>
                        )}
                      </For>
                    </View>
                  </View>
                )}
              </For>
            </View>
          </Scroll>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgStatsProps>> = {
  default: {
    title: "Stats", name: "Brenna Vale", line: "Ranger · Level 34", portrait: 0, glyph: "person", points: "3 points to spend",
    attributes: [
      { id: "str", icon: "sword", label: "Strength", value: "48", bonus: "+6" },
      { id: "dex", icon: "bolt", label: "Dexterity", value: "72", bonus: "+12" },
      { id: "int", icon: "star", label: "Intellect", value: "31", bonus: "" },
      { id: "vit", icon: "heart", label: "Vitality", value: "56", bonus: "+4" },
      { id: "wil", icon: "shield", label: "Willpower", value: "27", bonus: "" },
      { id: "lck", icon: "gem", label: "Luck", value: "19", bonus: "−2", tone: "down" },
    ],
    groups: [{ id: "off", label: "Offense" }, { id: "def", label: "Defense" }, { id: "res", label: "Resistances" }, { id: "misc", label: "Utility" }],
    rows: [
      { id: "atk", group: "off", icon: "sword", label: "Attack power", value: "1,284", tone: "up" },
      { id: "crit", group: "off", icon: "star", label: "Critical chance", value: "24.5%", tone: "" },
      { id: "critd", group: "off", icon: "fire", label: "Critical damage", value: "185%", tone: "" },
      { id: "spd", group: "off", icon: "bolt", label: "Attack speed", value: "1.42", tone: "down" },
      { id: "hp", group: "def", icon: "heart", label: "Health", value: "2,850", tone: "" },
      { id: "arm", group: "def", icon: "shield", label: "Armour", value: "912", tone: "up" },
      { id: "eva", group: "def", icon: "back", label: "Evasion", value: "18%", tone: "" },
      { id: "blk", group: "def", icon: "shield", label: "Block", value: "12%", tone: "" },
      { id: "fire", group: "res", icon: "fire", label: "Fire", value: "72%", tone: "up" },
      { id: "frost", group: "res", icon: "drop", label: "Frost", value: "35%", tone: "" },
      { id: "shock", group: "res", icon: "bolt", label: "Lightning", value: "40%", tone: "" },
      { id: "void", group: "res", icon: "skull", label: "Void", value: "−10%", tone: "down" },
      { id: "move", group: "misc", icon: "map", label: "Move speed", value: "108%", tone: "" },
      { id: "find", group: "misc", icon: "coin", label: "Gold find", value: "+22%", tone: "up" },
    ],
  },
  fresh: {
    title: "Stats", name: "Idris", line: "Squire · Level 1", portrait: 0, glyph: "shield", points: "",
    attributes: [
      { id: "str", icon: "sword", label: "Strength", value: "10", bonus: "" },
      { id: "dex", icon: "bolt", label: "Dexterity", value: "8", bonus: "" },
      { id: "vit", icon: "heart", label: "Vitality", value: "12", bonus: "" },
    ],
    groups: [{ id: "off", label: "Offense" }, { id: "def", label: "Defense" }],
    rows: [
      { id: "atk", group: "off", icon: "sword", label: "Attack power", value: "24", tone: "" },
      { id: "hp", group: "def", icon: "heart", label: "Health", value: "120", tone: "" },
      { id: "arm", group: "def", icon: "shield", label: "Armour", value: "15", tone: "" },
    ],
  },
};
