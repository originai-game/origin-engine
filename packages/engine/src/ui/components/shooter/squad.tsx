import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Icon, Image, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface SquadMember {
  id: string;
  /** What a reader calls them. */
  name: string;
  /** Their portrait, a texture (og.load.texture); 0 draws the person glyph. */
  portrait?: Texture | 0;
  /** The state as the game words it (Reviving), empty for none. */
  status?: string;
  /** ok, down, reviving or out. */
  state?: string;
  /** Shield now. */
  shield?: number;
  /** Most shield; 0 hides the shield bar. */
  shieldMax?: number;
  /** Health now. */
  health?: number;
  /** Most health. */
  healthMax?: number;
  /** The health before the latest loss. */
  ghost?: number;
}

export interface ShooterSquadProps {
  class?: string;
  /** The player's squadmates in the game's order. The game owns every value and state; read only. */
  members?: ReadonlyArray<SquadMember>;
  /** Shield per cell of each shield bar (25). */
  segment?: number;
}

/**
 * The squad at the screen's top corner: each squadmate on a compact
 * portrait-led plate (HudPlate emblem, its start edge lit while reviving or
 * down): the portrait, the name and a state in words, a thin shield bar cut into cells
 * over a thin health bar with its ghost. The game owns every value and
 * state; read only. Approximations: the portrait's octagon cut is rounded,
 * the out state's grey-out is opacity, the cells' mask is hairline
 * dividers, and a phone's side-by-side reflow keeps the plate's stack.
 */
export function ShooterSquad(props: ShooterSquadProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-squad @container/shooter-squad flex-col gap-y-1.5 w-6xl max-w-full data-compact:flex-row data-compact:w-full data-compact:gap-x-2 text-fg ${props.class ?? ""}`} role="group" label={t("shooter.squad.name")} data-compact={dock?.().compact}>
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
                <View class="@Layout.content relative size-control @max-reflow/shooter-squad:size-sm group-data-compact/dock-shooter-squad:size-sm group-data-down/mate:grayscale rounded-card bg-linear-to-b from-rim-strong via-rim to-rim-soft">
                  <View class="absolute inset-xxs rounded-block overflow-hidden bg-plate-hi">
                    <Show when={(m().portrait ?? 0) > 0} fallback={
                      <View class="size-full flex-row items-center justify-center">
                        <Icon class="size-1/2 text-fg-muted" name="person" />
                      </View>
                    }>
                      <Image class="size-full data-out:opacity-dim" src={m().portrait ?? 0} data-out={m().state == "out"} />
                    </Show>
                  </View>
                </View>
                <View class="@Layout.fill flex-col gap-y-1 min-w-0">
                  <View class="flex-row items-baseline gap-x-2 @Layout.text">
                    <Text class="@Layout.text text-sm leading-tight font-bold whitespace-nowrap truncate text-fg group-data-down/mate:text-fg-muted @max-reflow/shooter-squad:text-caption group-data-compact/dock-shooter-squad:text-caption">{m().name}</Text>
                    <Show when={(m().status ?? "") != ""}>
                      <Text class={`@Layout.content max-w-full text-2xs font-bold tracking-label uppercase whitespace-nowrap truncate text-fg-muted data-reviving:text-ally-ink data-down:text-danger`}
                        data-reviving={m().state == "reviving"}
                        data-down={down()}
                      >
                        {m().status}
                      </Text>
                    </Show>
                  </View>
                  <Show when={(m().shieldMax ?? 0) > 0}>
                    <View class="relative w-full h-meter-thin overflow-hidden -skew-x-22 bg-track ring ring-rim group-data-down/mate:grayscale">
                      <View class={`absolute start-0 top-0 h-full bg-ally shadow-glow shadow-ally ${packClass("Bar", "fill")}`} style={{ width: `${shieldShare() * 100}%` }}>
                        <View class="absolute start-0 end-0 top-0 h-21/50 bg-linear-to-b from-sheen to-transparent to-42%" />
                      </View>
                      <View class="absolute inset-0 pointer-events-none">
                        <For each={Array.from({ length: Math.max(cells() - 1, 0) }, (_, k) => k)} key={(k) => `c${k}`}>
                          {(k) => <View class="absolute top-0 bottom-0 w-line-thick bg-tile" style={{ left: `${((k() + 1) / cells()) * 100}%` }} />}
                        </For>
                      </View>
                    </View>
                  </Show>
                  <View
                    class="relative w-full h-meter @max-reflow/shooter-squad:h-meter-thin group-data-compact/dock-shooter-squad:h-meter-thin overflow-hidden -skew-x-22 bg-track ring ring-rim group-data-down/mate:grayscale"
                    role="meter"
                    label={t("shooter.vitals.health")}
                    valueMin={0}
                    valueMax={m().healthMax ?? 0}
                    valueNow={m().health ?? 0}
                  >
                    <View class={`absolute start-0 top-0 h-full bg-gold ${packClass("Bar", "trail")}`} style={{ width: `${ghostShare() * 100}%` }} />
                    <View class={`absolute start-0 top-0 h-full bg-health ${packClass("Bar", "fill")}`} style={{ width: `${healthShare() * 100}%` }}>
                      <View class="absolute start-0 end-0 top-0 h-21/50 bg-linear-to-b from-sheen to-transparent to-42%" />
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
