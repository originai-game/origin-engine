import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, t, type UiEvent, packClass } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { HudBar } from "../hud/bar";
import "./rpg.en.strings.ts";

export interface RpgPartyProps {
  class?: string;
  /** Keyed rows of { id, name, portrait, level, health, healthMax, mana, manaMax, down }: portrait a texture (og.load.texture), 0 none; down greys the card and marks it. */
  members?: ReadonlyArray<{ id: string; name: string; portrait: Texture | 0; level: number; health: number; healthMax: number; mana: number; manaMax: number; down: boolean }>;
  /** The member chosen; empty is none. */
  selected: string;
  /** A wide but short place (a laptop window): wider, shorter portraits. */
  dense: boolean;
  /** Choose (a member's key). */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * The party as a row of framed portrait cards: a level seal, constrained
 * portrait with hero silhouette fallback, the name, and health/mana HudBars
 * on a cohesive Plate surface so text stays crisp over any scene. Reports
 * choose (a member's key).
 */
export function RpgParty(props: RpgPartyProps) {
  return (
    <View
      class={`@container/party-body @Layout.content group/party flex-col w-full ${packClass("RpgParty", "frame")} ${props.class ?? ""}`}
      role="group"
      label={t("rpg.party.name")}
      data-dense={props.dense}
    >
      <Show
        when={(props.members ?? []).length}
        fallback={
          <View class={`${packClass("RpgParty", "empty")} self-start ${packClass("Plate", "frame", "tight")}`} role="status">
            <Text>{t("rpg.party.empty")}</Text>
          </View>
        }
      >
        <View class="flex-row flex-wrap items-stretch gap-2 w-full" role="listbox" label={t("rpg.party.name")}>
          <For each={props.members ?? []} key={(m) => m.id}>
            {(m) => (
              <View
                class={`group/member relative @Layout.fill max-w-pane-xs min-w-tile flex-col gap-y-1.5 focus-visible:@Focus.ring ${packClass("Plate", "frame", "tight")} ${packClass("RpgParty", "member")}`}
                role="option"
                tabIndex={0}
                label={m().name}
                selected={m().id === props.selected}
                data-selected={m().id === props.selected}
                data-down={m().down}
                onPress={(e) => props.onChoose?.(e, m().id)}
              >
                <View class={`relative w-full h-art group-data-dense/party:h-xl @max-reflow/party-body:h-xl ${packClass("RpgParty", "portrait")} overflow-hidden flex-row items-center justify-center`}>
                  <Show
                    when={m().portrait !== 0}
                    fallback={
                      <View class={`size-full items-center justify-center ${packClass("RpgParty", "portrait-glow")}`}>
                        <Icon class={`size-icon-art ${packClass("RpgParty", "portrait-icon")}`} name={m().down ? "skull" : "person"} />
                      </View>
                    }
                  >
                    <Image class={`absolute inset-0 size-full object-cover ${packClass("RpgParty", "portrait-art")}`} src={m().portrait} />
                  </Show>
                  <Badge
                    tone={m().down ? "danger" : "accent"}
                    variant="solid"
                    class="absolute start-xs top-xs"
                    label={m().down ? t("rpg.party.down") : t("rpg.party.level", { level: m().level })}
                  >
                    <Show
                      when={!m().down}
                      fallback={<Icon class="size-icon-xs" name="skull" />}
                    >
                      <Text class={`${packClass("RpgParty", "level-label")}`}>{t("rpg.party.lv")}</Text>
                      <Text class={`${packClass("RpgParty", "level")}`}>{formatNumber(m().level)}</Text>
                    </Show>
                  </Badge>
                </View>
                <Text class={`px-1 text-center ${packClass("RpgParty", "name")} whitespace-nowrap truncate`}>
                  {m().name}
                </Text>
                <View class="flex-col gap-y-1">
                  <HudBar value={m().health} max={m().healthMax} showValue />
                  <HudBar value={m().mana} max={m().manaMax} kind="mana" showValue />
                </View>
              </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgPartyProps>> = {
  default: {"members":[{"id":"a","name":"Aerin","portrait":0,"level":8,"health":62,"healthMax":72,"mana":48,"manaMax":72,"down":false},{"id":"l","name":"Lys","portrait":0,"level":8,"health":0,"healthMax":60,"mana":0,"manaMax":80,"down":true}],"selected":"a"},
  empty: {"members":[],"selected":""},
};
