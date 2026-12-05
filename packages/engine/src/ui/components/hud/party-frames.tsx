import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, t, type UiEvent, packClass } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { HudBar } from "./bar";
import "./rpg.en.strings.ts";

export interface PartyFramesMember {
  /** The member's key, reported back with choose. */
  id: string;
  /** The member's name, beside the portrait; also the row's label. */
  name: string;
  /** A portrait texture (og.load.texture); 0 draws the icon in its place. */
  portrait: Texture | 0;
  /** Optional fallback atlas icon when portrait is 0 (default "person"; a skull while down). */
  icon?: string;
  /** The level, on a seal at the portrait's corner (a skull there while down). */
  level: number;
  /** Health now, the figure inside the health bar. */
  health: number;
  /** Most health; at or under the frames' `low` share of it the bar turns to danger (never while down or when 0). */
  healthMax: number;
  /** Optional shield overlay stacked on the HP bar after the fill; 0 or absent draws none. */
  shield?: number;
  /** Most shield, the overlay's scale; default healthMax. */
  shieldMax?: number;
  /** Mana now. */
  mana: number;
  /** Most mana; 0 hides the mana bar. */
  manaMax: number;
  /** Optional ultimate energy charge, 0 to 1 (glows gold when ready at 1, never while down); absent hides the indicator. */
  ult?: number;
  /** Optional icon inside the ultimate charge indicator (default "bolt"). */
  ultIcon?: string;
  /** Optional compact active buffs on this party member, keyed rows of { id, icon, stacks }: icon an atlas icon; stacks over 1 on a tag. The first four show; none while down. */
  buffs?: ReadonlyArray<{ id: string; icon: string; stacks?: number }>;
  /** Out of the fight: the row dims, a skull replaces the level and the portrait glyph, and the buffs hide. */
  down: boolean;
}

export interface PartyFramesProps {
  /** Classes after its own on the root (a placement, a width). */
  class?: string;
  /** Keyed party member rows, in the game's order; empty shows a No companions note. */
  members?: ReadonlyArray<PartyFramesMember>;
  /** The member chosen (ringed with an accent edge); empty is none. */
  selected: string;
  /** Compact density for tight HUD docks: smaller portraits. */
  dense: boolean;
  /** The share of full health, 0 to 1, at or under which a member's bar takes its danger look. Default 0.25. */
  low?: number;
  /** Choose: fires when the player presses a member's row, with the member's key. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * The player's party, member by member: health, shield, mana, level, buffs,
 * ultimate charge and who is down; the player picks a member. Compact
 * commercial portrait-led RPG party strips: portrait bust with level
 * seal, name + compact buff icons, stacked HP/shield & MP bars, and optional
 * radial ultimate-charge badge. Eliminates tall empty card bloat so the
 * party sits cleanly at the edge of gameplay. Reports choose (a member's key).
 *
 * Also known as: party frames, party list, team roster, raid frames, group frames, party members.
 */
export function PartyFrames(props: PartyFramesProps) {
  return (
    <View
      class={`@container/party-body @Layout.content group/party flex-col w-full ${packClass("PartyFrames", "frame")} ${props.class ?? ""}`}
      role="group"
      label={t("rpg.party.name")}
      data-dense={props.dense}
    >
      <Show
        when={(props.members ?? []).length}
        fallback={
          <View class={`${packClass("PartyFrames", "empty")} self-start ${packClass("Plate", "frame", "tight")}`} role="status">
            <Text>{t("rpg.party.empty")}</Text>
          </View>
        }
      >
        <View class={`flex-col gap-y-2 w-full max-w-pane-sm ${packClass("List", "cascade")}`} role="listbox" label={t("rpg.party.name")}>
          <For each={props.members ?? []} key={(m) => m.id}>
            {(m) => {
              const selected = () => m().id === props.selected;
              const ultCharge = () => m().ult !== undefined ? Math.min(Math.max(m().ult ?? 0, 0), 1) : -1;
              const ultReady = () => !m().down && ultCharge() >= 1;
              return (
                <View
                  class={`group/member relative flex-row items-center gap-x-2.5 w-full py-1.5 px-2 rounded-card corner-cut bg-gradient-to-r from-surface via-surface/95 to-surface/90 surface-bevel border-hairline ${selected() ? "border-accent shadow-glow-sm" : "border-rim"} ${m().down ? "opacity-soft" : ""} focus-visible:@Focus.ring ${packClass("PartyFrames", "member")} ${packClass("List", "item")}`}
                  role="option"
                  tabIndex={0}
                  label={m().name}
                  selected={selected()}
                  data-selected={selected()}
                  data-down={m().down}
                  onPress={(e) => props.onChoose?.(e, m().id)}
                >
                  {/* Active selection edge accent */}
                  <Show when={selected()}>
                    <View class="absolute start-0 inset-y-xs w-indicator bg-accent rounded-capsule pointer-events-none" />
                  </Show>
                  {/* Portrait bust with corner level seal */}
                  <View class={`relative @Layout.content size-xl group-data-dense/party:size-portrait rounded-control overflow-hidden flex items-center justify-center border-hairline ${m().down ? "border-danger-border bg-danger-surface opacity-muted" : selected() ? "border-accent-border bg-accent-surface" : "border-rim-strong bg-stage-surface"} ${packClass("PartyFrames", "portrait")}`}>
                    <Show
                      when={m().portrait !== 0}
                      fallback={
                        <View class={`size-full items-center justify-center ${packClass("PartyFrames", "portrait-glow")}`}>
                          <Icon class={`size-icon-xl ${packClass("PartyFrames", "portrait-icon")}`} name={m().down ? "skull" : (m().icon || "person")} />
                        </View>
                      }
                    >
                      <Image class={`absolute inset-0 size-full object-cover ${packClass("PartyFrames", "portrait-art")}`} src={m().portrait} />
                    </Show>
                    <Badge
                      tone={m().down ? "danger" : "neutral"}
                      variant="solid"
                      class="absolute start-0 bottom-0 px-1 py-0"
                      label={m().down ? t("rpg.party.down") : t("rpg.party.level", { level: m().level })}
                    >
                      <Show
                        when={!m().down}
                        fallback={<Icon class="size-icon-xxs" name="skull" />}
                      >
                        <Text class={`text-xs font-bold leading-flat ${packClass("PartyFrames", "level")}`}>{formatNumber(m().level)}</Text>
                      </Show>
                    </Badge>
                  </View>
                  {/* Name, buff row, and compact HP+Shield & MP bars */}
                  <View class="@Layout.fill flex-col gap-y-1 min-w-0">
                    <View class="flex-row items-center justify-between gap-x-1.5 min-w-0">
                      <Text class={`@Layout.text text-start leading-flat ${packClass("PartyFrames", "name")} whitespace-nowrap truncate`}>
                        {m().name}
                      </Text>
                      <Show when={(m().buffs ?? []).length > 0 && !m().down}>
                        <View class="flex-row items-center gap-x-0.5 @Layout.content">
                          <For each={(m().buffs ?? []).slice(0, 4)} key={(b) => b.id}>
                            {(b) => (
                              <View class="relative flex items-center justify-center size-icon-lg rounded-control bg-stage-surface border-hairline border-accent-border">
                                <Icon class="size-icon-sm text-accent-ink" name={b().icon} />
                                <Show when={(b().stacks ?? 0) > 1}>
                                  <Text class="absolute -end-xxs -bottom-xxs px-0.5 rounded-control bg-stage text-stage-fg text-xs font-bold leading-flat">
                                    {formatNumber(b().stacks ?? 0)}
                                  </Text>
                                </Show>
                              </View>
                            )}
                          </For>
                        </View>
                      </Show>
                    </View>
                    <View class="flex-col gap-y-0.5 w-full">
                      <HudBar
                        value={m().health}
                        max={m().healthMax}
                        shield={m().shield}
                        shieldMax={m().shieldMax ?? m().healthMax}
                        low={!m().down && m().healthMax > 0 && m().health / m().healthMax <= (props.low ?? 0.25)}
                        showValue
                      />
                      <Show when={m().manaMax > 0}>
                        <HudBar value={m().mana} max={m().manaMax} kind="mana" />
                      </Show>
                    </View>
                  </View>
                  {/* Optional ultimate charge indicator */}
                  <Show when={ultCharge() >= 0}>
                    <View
                      class={`relative @Layout.content size-control-lg rounded-full flex items-center justify-center overflow-hidden bg-stage/90 border-regular ${ultReady() ? "border-fx-gold shadow-glow-sm" : "border-stage-border"}`}
                      role="progressbar"
                      valueMin={0}
                      valueMax={100}
                      valueNow={ultCharge() * 100}
                    >
                      <View
                        class={`absolute inset-0 pointer-events-none ${ultReady() ? "bg-fx-gold/35" : "bg-accent/35"}`}
                        wipe={ultCharge()}
                      />
                      <Icon class={`relative size-icon-lg ${ultReady() ? "text-fx-gold" : "text-stage-fg"}`} name={m().ultIcon || "bolt"} />
                    </View>
                  </Show>
                </View>
              );
            }}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<PartyFramesProps>> = {
  default: {"members":[{"id":"a","name":"Aerin","portrait":0,"icon":"sword","level":8,"health":62,"healthMax":72,"shield":14,"shieldMax":72,"mana":48,"manaMax":72,"ult":1,"ultIcon":"star","buffs":[{"id":"haste","icon":"bolt","stacks":2},{"id":"ward","icon":"shield"}],"down":false},{"id":"k","name":"Kael","portrait":0,"icon":"fire","level":7,"health":38,"healthMax":68,"mana":52,"manaMax":60,"ult":0.65,"ultIcon":"fire","buffs":[{"id":"regen","icon":"heart"}],"down":false},{"id":"l","name":"Lys","portrait":0,"icon":"star","level":8,"health":0,"healthMax":60,"mana":0,"manaMax":80,"ult":0.2,"down":true}],"selected":"a","dense":false},
  empty: {"members":[],"selected":"","dense":false},
};
