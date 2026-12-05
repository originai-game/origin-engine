import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { SlotFaceContent } from "../hud/slot-base";
import "./shooter.en.strings.ts";

export interface AbilitySlotData {
  /** The slot's key. */
  id: string;
  /** What a reader calls it (Phase dash). */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph?: string;
  /** The input as the game names it (Q), on a key cap under the slot (hidden under a touch screen); empty is none. */
  key?: string;
  /** The share of its cooldown still to run, 0 to 1: a dark sweep over the art; 0 or absent is none. */
  cooldown?: number;
  /** The seconds left as the game words it (6); shown over the sweep while cooling. */
  time?: string;
  /** The charges or items held, a count on a tag (×2; 0 hides it). */
  count?: number;
  /** Lit (a lit edge and glow); an ultimate at full charge is lit without it. Default false. */
  ready?: boolean;
  /** Greyed (the art dims). Default false. */
  disabled?: boolean;
  /** The ultimate: larger, in a ring that fills with its charge. Default false. */
  ultimate?: boolean;
  /** The ultimate's charge, 0 to 1 (clamped); its share in figures until it is ready, then a Ready tag (both hidden while cooling). Unused unless ultimate. */
  charge?: number;
}

export interface ShooterAbilitiesProps {
  /** Classes after its own on the bar's root (a placement). */
  class?: string;
  /** The abilities and items on the bar in the game's order; empty draws no tray. The game owns every cooldown and charge; read only. */
  slots?: ReadonlyArray<AbilitySlotData>;
}

/**
 * The player's abilities and ultimate: each one's cooldown, charges and key,
 * and how charged the ultimate is. The ability bar at the foot of the
 * screen, standing on the pack's low tray (Hud.tray): each ability in an
 * octagon with a lit edge, its cooldown a dark sweep over the art with the
 * seconds left, its charges on a tag and its key cap under it; the ultimate
 * in a larger hexagon inside a ring that fills with its charge. The game
 * owns every cooldown and charge; read only. Every part is an Ability pack
 * slot (listed below), so a theme sets its size, shape, ring, glow, sweep
 * and type.
 *
 * Also known as: ability bar, skill bar, cooldowns, hotbar, ultimate meter, hero abilities.
 */
export function ShooterAbilities(props: ShooterAbilitiesProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-abilities @container/shooter-abilities flex-row justify-center max-w-full ${packClass("ShooterAbilities", "root")} ${props.class ?? ""}`} label={t("shooter.abilities.name")} data-compact={dock?.().compact}>
      <Show when={(props.slots ?? []).length > 0}>
      <View class={`flex-wrap gap-x-3.5 group-data-compact/dock-shooter-abilities:gap-x-2 ${packClass("Hud", "tray")}`}>
      <For each={props.slots ?? []} key={(s) => s.id}>
        {(s) => {
          const ult = () => s().ultimate === true;
          const charge = () => Math.min(Math.max(s().charge ?? 0, 0), 1);
          const ready = () => (s().ready ?? false) || (ult() && charge() >= 1);
          const cooling = () => (s().cooldown ?? 0) > 0;
          return (
            <View class="flex-col items-center gap-y-1.25 @Layout.text data-ultimate:gap-y-3" label={s().name} data-ultimate={ult()}>
              <View
                class={`relative ${packClass("Ability", "box")} ${ult() ? packClass("Ability", "box", "ultimate") : ""} ${ult() ? packClass("Ability", "frame", "ultimate") : packClass("Ability", "frame")} ${ready() && !ult() ? packClass("Ability", "frame", "ready") : ""} ${s().disabled ? packClass("Ability", "frame", "disabled") : ""}`}
              >
                <Show when={ult()}>
                  <View
                    class={`absolute inset-0 ${packClass("Ability", "ring")} ${ready() ? packClass("Ability", "ring", "ready") : ""}`}
                    role="meter"
                    label={t("shooter.abilities.charge")}
                    valueMin={0}
                    valueMax={100}
                    valueNow={charge() * 100}
                  >
                    <View class={`absolute inset-0 ${packClass("Ability", "ring", "fill")}`} wipe={charge()} />
                  </View>
                </Show>
                <View class={`absolute overflow-hidden ${packClass("Ability", "face")} ${ult() ? packClass("Ability", "face", "ultimate") : ""}`}>
                  <SlotFaceContent
                    image={s().icon ?? 0}
                    glyph={s().glyph}
                    iconClass={`size-1/2 ${packClass("ShooterAbilities", "icon")}`}
                    cooling={cooling()}
                    cooldownFraction={s().cooldown ?? 0}
                    cooldownText={s().time}
                    sweepClass={`${packClass("Ability", "sweep")} ${ult() ? packClass("Ability", "sweep", "ultimate") : ""}`}
                    cooldownTextClass={packClass("Ability", "count")}
                    dimmed={s().disabled}
                    showCost={false}
                    countText={(s().count ?? 0) > 0 ? t("shooter.abilities.count", { count: formatNumber(s().count ?? 0) }) : undefined}
                    countClass={packClass("Ability", "chip", "charges")}
                  />
                </View>
                <Show when={ult() && !cooling()}>
                  <View class="absolute inset-x-0 -bottom-sm flex-row justify-center pointer-events-none">
                    <Show when={charge() < 1} fallback={
                      <Text class={`whitespace-nowrap ${packClass("Ability", "chip", "ready")}`}>{t("shooter.abilities.ready")}</Text>
                    }>
                      <Text class={`whitespace-nowrap ${packClass("Ability", "chip", "ult")}`}>
                        {`${formatNumber(charge() * 100, { decimals: 0 })}%`}
                      </Text>
                    </Show>
                  </View>
                </Show>
              </View>
              <Show when={(s().key ?? "") != ""}>
                <Text class={`@Layout.pane max-w-full min-w-icon whitespace-nowrap truncate pointer-coarse:hidden ${packClass("Ability", "chip", "key")}`}>
                  {s().key}
                </Text>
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

export const fixtures: Record<string, Partial<ShooterAbilitiesProps>> = {
  default: {"slots":[{"id":"dash","name":"Phase dash","icon":0,"glyph":"bolt","key":"Q","cooldown":0.38,"time":"6","count":0,"ready":false,"disabled":false,"ultimate":false,"charge":0},{"id":"frag","name":"Frag grenade","icon":0,"glyph":"bomb","key":"G","cooldown":0,"time":"","count":2,"ready":true,"disabled":false,"ultimate":false,"charge":0},{"id":"ult","name":"Overdrive","icon":0,"glyph":"star","key":"Z","cooldown":0,"time":"","count":0,"ready":false,"disabled":false,"ultimate":true,"charge":0.74},{"id":"stim","name":"Stim","icon":0,"glyph":"potion","key":"4","cooldown":0,"time":"","count":4,"ready":false,"disabled":false,"ultimate":false,"charge":0},{"id":"wall","name":"Barrier","icon":0,"glyph":"shield","key":"X","cooldown":0.92,"time":"38","count":0,"ready":false,"disabled":true,"ultimate":false,"charge":0}]},
  ready: {"slots":[{"id":"q","name":"Phase dash","icon":0,"glyph":"bolt","key":"Q","cooldown":0,"time":"","count":0,"ready":true,"disabled":false,"ultimate":false,"charge":0},{"id":"ult","name":"Overdrive","icon":0,"glyph":"star","key":"Z","cooldown":0,"time":"","count":0,"ready":true,"disabled":false,"ultimate":true,"charge":1}]},
  cooling: {"slots":[{"id":"q","name":"Phase dash","icon":0,"glyph":"bolt","key":"Q","cooldown":1,"time":"12","count":0,"ready":false,"disabled":false,"ultimate":false,"charge":0},{"id":"e","name":"Scan","icon":0,"glyph":"map","key":"E","cooldown":0.1,"time":"1","count":0,"ready":false,"disabled":false,"ultimate":false,"charge":0},{"id":"ult","name":"Overdrive","icon":0,"glyph":"star","key":"Z","cooldown":0,"time":"","count":0,"ready":false,"disabled":false,"ultimate":true,"charge":0}]},
  overflow: {"slots":[{"id":"a","name":"A","icon":0,"glyph":"bolt","key":"Left Shoulder","cooldown":0.5,"time":"1:02:44","count":0,"ready":false,"disabled":false,"ultimate":false,"charge":0},{"id":"b","name":"B","icon":0,"glyph":"bomb","key":"Right Trigger","cooldown":0,"time":"","count":12345,"ready":true,"disabled":false,"ultimate":false,"charge":0},{"id":"ult","name":"C","icon":0,"glyph":"star","key":"Left Stick + Right Stick","cooldown":0,"time":"","count":0,"ready":false,"disabled":false,"ultimate":true,"charge":0.999},{"id":"d","name":"D","icon":0,"glyph":"potion","key":"Dpad Up","cooldown":0,"time":"","count":99,"ready":false,"disabled":false,"ultimate":false,"charge":0},{"id":"e","name":"E","icon":0,"glyph":"shield","key":"Y","cooldown":0.2,"time":"8","count":0,"ready":false,"disabled":true,"ultimate":false,"charge":0},{"id":"f","name":"F","icon":0,"glyph":"map","key":"B","cooldown":0,"time":"","count":0,"ready":false,"disabled":false,"ultimate":false,"charge":0}]},
};
