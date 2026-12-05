import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Icon, Image, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface SquadMember {
  /** The squadmate's key. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** Their portrait, a texture (og.load.texture); 0 draws the person glyph. */
  portrait?: Texture | 0;
  /** The state as the game words it (Reviving), empty for none. */
  status?: string;
  /** ok, down, reviving or out: down and out tint the plate danger, light its edge and grey the portrait and bars (out also dims the portrait's art); reviving lights the edge. Any other value or absent is ok. */
  state?: string;
  /** Shield now. Default 0. */
  shield?: number;
  /** Most shield; 0 hides the shield bar. */
  shieldMax?: number;
  /** Health now. Default 0. */
  health?: number;
  /** Most health, the bar's scale. Default 1. */
  healthMax?: number;
  /** The health before the latest loss, a trail behind the fill; at or under health shows none. */
  ghost?: number;
}

export interface ShooterSquadProps {
  /** Classes after its own on the list's root (a placement, a width). */
  class?: string;
  /** The player's squadmates in the game's order. The game owns every value and state; read only. */
  members?: ReadonlyArray<SquadMember>;
  /** Shield per cell of each shield bar. Default 25; 0 or less draws the bar whole. */
  segment?: number;
}

/**
 * The player's squadmates and how each is faring: name, state (down,
 * reviving), shield and health. The squad at the screen's top corner: each
 * squadmate on a compact portrait-led plate (HudPlate emblem, its start edge
 * lit while reviving or down): the portrait, the name and a state in words,
 * a thin shield bar cut into cells over a thin health bar with its ghost.
 * The game owns every value and state; read only. Approximations: the
 * portrait's octagon cut is rounded, the out state's grey-out is opacity,
 * the cells' mask is hairline dividers, and a phone's side-by-side reflow
 * keeps the plate's stack.
 *
 * Also known as: team frames, squad list, teammates, party frames, fireteam, squad status.
 */
export function ShooterSquad(props: ShooterSquadProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-squad @container/shooter-squad flex-col gap-y-2 w-pane-xs max-w-full data-compact:flex-row data-compact:w-full data-compact:gap-x-2 ${packClass("ShooterSquad", "root")} ${props.class ?? ""}`} role="group" label={t("shooter.squad.name")} data-compact={dock?.().compact}>
      <For each={props.members ?? []} key={(m) => m.id}>
        {(m) => {
          const down = () => m().state == "down" || m().state == "out";
          const shieldShare = () => ((m().shield ?? 0) <= 0 ? 0 : (m().shield ?? 0) >= (m().shieldMax ?? 1) ? 1 : (m().shield ?? 0) / (m().shieldMax ?? 1));
          const healthShare = () => ((m().health ?? 0) <= 0 ? 0 : (m().health ?? 0) >= (m().healthMax ?? 1) ? 1 : (m().health ?? 0) / (m().healthMax ?? 1));
          const ghostShare = () => ((m().ghost ?? 0) <= (m().health ?? 0) ? 0 : (m().ghost ?? 0) >= (m().healthMax ?? 1) ? 1 : (m().ghost ?? 0) / (m().healthMax ?? 1));
          const cells = () => ((props.segment ?? 25) > 0 ? Math.floor((m().shieldMax ?? 0) / (props.segment ?? 25)) : 1);
          return (
            <View
              class={`group/mate @Layout.fill flex-col`}
              role="group"
              label={m().status ? t("shooter.squad.mate", { name: m().name, status: m().status }) : m().name}
              data-down={down()}
            >
              <HudPlate variant="emblem" compact accent={m().state == "reviving" || down() ? "start" : "none"} tone={down() ? "danger" : "ally"} class="w-full items-center">
                <View class={`@Layout.content relative size-xl group-data-compact/dock-shooter-squad:size-control-sm ${packClass("ShooterSquad", "portrait")}`}>
                  <View class={`absolute inset-xxs ${packClass("ShooterSquad", "portrait-ground")} overflow-hidden`}>
                    <Show when={(m().portrait ?? 0) > 0} fallback={
                      <View class="size-full flex-row items-center justify-center">
                        <Icon class={`size-1/2 ${packClass("ShooterSquad", "portrait-icon")}`} name="person" />
                      </View>
                    }>
                      <Image class={`size-full ${packClass("ShooterSquad", "portrait-image")}`} src={m().portrait ?? 0} data-out={m().state == "out"} />
                    </Show>
                  </View>
                </View>
                <View class="@Layout.fill flex-col gap-y-1 min-w-0">
                  <View class="flex-row items-baseline gap-x-2 @Layout.text">
                    <Text class={`@Layout.text ${packClass("ShooterSquad", "name")} whitespace-nowrap truncate`}>{m().name}</Text>
                    <Show when={(m().status ?? "") != ""}>
                      <Text class={`@Layout.content max-w-full ${packClass("ShooterSquad", "status")} whitespace-nowrap truncate`}
                        data-reviving={m().state == "reviving"}
                        data-down={down()}
                      >
                        {m().status}
                      </Text>
                    </Show>
                  </View>
                  <Show when={(m().shieldMax ?? 0) > 0}>
                    <View class={`relative w-full h-meter overflow-hidden ${packClass("ShooterSquad", "shield-track")}`}>
                      <View class={`absolute start-0 top-0 h-full ${packClass("ShooterSquad", "shield-fill")} ${packClass("Bar", "fill")}`} style={{ width: `${shieldShare() * 100}%` }}>
                        <View class={`absolute start-0 end-0 top-0 h-21/50 ${packClass("ShooterSquad", "sheen")}`} />
                      </View>
                      <View class="absolute inset-0 pointer-events-none">
                        <For each={Array.from({ length: Math.max(cells() - 1, 0) }, (_, k) => k)} key={(k) => `c${k}`}>
                          {(k) => <View class={`absolute top-0 bottom-0 w-line-thick ${packClass("ShooterSquad", "segment")}`} style={{ left: `${((k() + 1) / cells()) * 100}%` }} />}
                        </For>
                      </View>
                    </View>
                  </Show>
                  <View
                    class={`relative w-full h-meter-lg group-data-compact/dock-shooter-squad:h-meter overflow-hidden ${packClass("ShooterSquad", "health-track")}`}
                    role="meter"
                    label={t("shooter.vitals.health")}
                    valueMin={0}
                    valueMax={m().healthMax ?? 0}
                    valueNow={m().health ?? 0}
                  >
                    <View class={`absolute start-0 top-0 h-full ${packClass("ShooterSquad", "health-trail")} ${packClass("Bar", "trail")}`} style={{ width: `${ghostShare() * 100}%` }} />
                    <View class={`absolute start-0 top-0 h-full ${packClass("ShooterSquad", "health-fill")} ${packClass("Bar", "fill")}`} style={{ width: `${healthShare() * 100}%` }}>
                      <View class={`absolute start-0 end-0 top-0 h-21/50 ${packClass("ShooterSquad", "sheen")}`} />
                    </View>
                  </View>
                </View>
              </HudPlate>
            </View>
          );
        }}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterSquadProps>> = {
  default: {"segment":25,"members":[{"id":"moraine","name":"Moraine","portrait":0,"status":"Reviving","state":"reviving","shield":50,"shieldMax":100,"health":38,"healthMax":100,"ghost":64},{"id":"quill","name":"Quill","portrait":0,"status":"","state":"ok","shield":100,"shieldMax":100,"health":100,"healthMax":100,"ghost":0}]},
  down: {"segment":25,"members":[{"id":"tarn","name":"Tarn","portrait":0,"status":"Down","state":"down","shield":0,"shieldMax":100,"health":0,"healthMax":100,"ghost":20},{"id":"sable","name":"Sable","portrait":0,"status":"Eliminated","state":"out","shield":0,"shieldMax":100,"health":0,"healthMax":100,"ghost":0},{"id":"ashby","name":"Ashby","portrait":0,"status":"","state":"ok","shield":25,"shieldMax":100,"health":12,"healthMax":100,"ghost":30}]},
  empty: {"segment":25,"members":[]},
  overflow: {"segment":50,"members":[{"id":"long","name":"xX_Midnight_Sniper_Of_The_Northern_Relay_Xx","portrait":0,"status":"Reviving a squadmate under heavy fire","state":"reviving","shield":250,"shieldMax":300,"health":9999,"healthMax":12000,"ghost":11000},{"id":"none","name":"Quill","portrait":0,"status":"","state":"ok","shield":0,"shieldMax":0,"health":100,"healthMax":100,"ghost":0}]},
};
