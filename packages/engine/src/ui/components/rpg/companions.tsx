import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, packClass, Show, Text, View, t } from "@origingame/engine/ui";
import { HudBar } from "../hud/bar";
import { HudPortrait } from "../hud/portrait";
import { HudPlate } from "../hud/hud-plate";
import "./rpg.en.strings.ts";

export interface RpgCompanionsProps {
  /** Classes after its own on the plate that holds the list (a placement, a width). */
  class?: string;
  /** The leader's companions in the game's order, keyed rows of { id, name, portrait, health, healthMax, ghost, mana, manaMax, key, fallen }: portrait a texture (0: the person glyph); ghost the health before the latest loss; manaMax 0 hides the mana bar (as does fallen); key the input that switches to them as the game names it (2), on a key cap at the plate's end (hidden under a touch screen), empty for none; fallen out of the fight (on data-fallen: the plate dims, the portrait greys and a Fallen tag stands beside the name). */
  members?: ReadonlyArray<{ id: string; name: string; portrait: Texture | 0; health: number; healthMax: number; ghost: number; mana: number; manaMax: number; key: string; fallen: boolean }>;
  /** The share of health, 0 to 1, at or under which a companion is low: the fill turns to danger and the rim glows. A fallen companion or a healthMax of 0 is never low. Default 0.25. */
  low?: number;
}

/**
 * Whether a companion is low: not fallen, with a most health above 0 and
 * health at or under the low share of it.
 */

function isLow(props: RpgCompanionsProps, m: { fallen: boolean; health: number; healthMax: number }) {
  return !m.fallen && m.healthMax > 0 && m.health <= m.healthMax * (props.low ?? 0.25);
}

/**
 * The leader's companions and how each is faring: health, mana, who has
 * fallen and the key that switches to them, from one row per companion.
 * Under the leader's vitals, each a small octagon portrait, the name over a
 * thick health bar with its ghost and a thinner mana bar, and the key on a
 * cap at the plate's end. A companion under the low share turns to danger;
 * a fallen companion's plate dims with a Fallen tag. The game owns every
 * value and state; read only.
 *
 * Also known as: party frames, follower list, ally frames, teammates, party hud, companion bars.
 */
export function RpgCompanions(props: RpgCompanionsProps) {
  const dock = useDockedHudSlot();
  return (
    <HudPlate variant="tactical" class={`max-w-full ${props.class ?? ""}`} role="group" label={t("rpg.party.name")}>
    <View
      class={`group/dock-rpg-companions @container/companions @Layout.content flex-col w-pane-sm max-w-full gap-y-3 data-compact:flex-row data-compact:flex-wrap data-compact:w-full data-compact:gap-x-3 data-compact:gap-y-2`}
      data-compact={dock?.().compact}
    >
      <For each={props.members ?? []} key={(m) => m.id}>
        {(m) => (
        <View
          class={`group/member flex-row gap-x-2.5 items-center @Layout.text group-data-compact/dock-rpg-companions:flex-col group-data-compact/dock-rpg-companions:items-stretch group-data-compact/dock-rpg-companions:gap-y-0.75`}
          role="group"
          label={m().fallen ? t("rpg.companions.member", { name: m().name, state: t("rpg.companions.fallen") }) : m().name}
          data-fallen={m().fallen}
          data-low={isLow(props, m())}
        >
          <View class={`@Layout.content self-center group-data-compact/dock-rpg-companions:hidden ${packClass("RpgCompanions", "fallen")}`}>
            <HudPortrait portrait={m().portrait} dimmed={m().fallen} />
          </View>
          <View class={`@Layout.fill flex-col gap-y-1`}>
            <View class={`flex-row items-baseline @Layout.text gap-1`}>
              <Text class={`${packClass("RpgCompanions", "name")} whitespace-nowrap overflow-hidden text-ellipsis`}>
                {m().name}
              </Text>
              <Show when={m().fallen}>
                <Text class={`@Layout.content ${packClass("RpgCompanions", "fallen-label")} whitespace-nowrap`}>
                  {t("rpg.companions.fallen")}
                </Text>
              </Show>
            </View>
            <View class={`${packClass("RpgCompanions", "fallen")}`}>
              <HudBar value={m().health} max={m().healthMax} ghost={m().ghost} low={isLow(props, m())} thick />
            </View>
            <Show when={m().manaMax > 0 && !m().fallen}>
              <HudBar value={m().mana} max={m().manaMax} kind="mana" />
            </Show>
          </View>
          <Show when={m().key}>
            <Text
              class={`@Layout.content self-center min-w-icon max-w-icon-display ${packClass("RpgCompanions", "key")} text-center whitespace-nowrap overflow-hidden text-ellipsis pointer-coarse:hidden ${packClass("InputGlyph", "key")}`}
            >
              {m().key}
            </Text>
          </Show>
        </View>
        )}
      </For>
    </View>
    </HudPlate>
  );
}

export const fixtures: Record<string, Partial<RpgCompanionsProps>> = {
  default: {"low":0.25,"members":[{"id":"brannoch","name":"Brannoch","portrait":0,"health":91,"healthMax":100,"ghost":0,"mana":40,"manaMax":100,"key":"2","fallen":false},{"id":"sylvenne","name":"Sylvenne","portrait":0,"health":18,"healthMax":100,"ghost":44,"mana":88,"manaMax":100,"key":"3","fallen":false},{"id":"caelum","name":"Caelum","portrait":0,"health":0,"healthMax":100,"ghost":0,"mana":0,"manaMax":100,"key":"4","fallen":true}]},
  fallen: {"low":0.25,"members":[{"id":"caelum","name":"Caelum","portrait":0,"health":0,"healthMax":100,"ghost":12,"mana":0,"manaMax":100,"key":"4","fallen":true}]},
  critical: {"low":0.25,"members":[{"id":"sylvenne","name":"Sylvenne","portrait":0,"health":2,"healthMax":100,"ghost":30,"mana":0,"manaMax":0,"key":"","fallen":false}]},
  overflow: {"low":0.25,"members":[{"id":"long","name":"Brannoch Hollowmere, Sworn Shield of the Ninefold Gate","portrait":0,"health":123456,"healthMax":999999,"ghost":200000,"mana":99999,"manaMax":99999,"key":"Left Shoulder + Dpad Up","fallen":false},{"id":"down","name":"Caelum of the Long Ashen Road","portrait":0,"health":0,"healthMax":10,"ghost":0,"mana":0,"manaMax":10,"key":"4","fallen":true}]},
};
