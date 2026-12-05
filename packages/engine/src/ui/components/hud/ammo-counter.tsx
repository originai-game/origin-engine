import { For, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./ammo-counter.en.strings.ts";
import { InputGlyph } from "../../controls/input-glyph";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudCounter, HudDivider, HudLabel, HudPlate } from "./hud-plate";

export interface AmmoCounterProps {
  /** Extra classes on the root, after its own. */
  class?: string;
  /** The weapon's name. */
  weapon: string;
  /** Its fire mode: auto, burst or single (beside the name in words, and as three leaning pips: all lit for auto, two for burst, one for single); any other value shows no word and no lit pip. Default auto. */
  mode?: string;
  /** Rounds in the magazine, the large count; 0 or less is empty (danger ink, a shake, and Empty while not reloading). */
  magazine: number;
  /** Rounds a full magazine holds: a leaning tick per round under the count, lit for each round left (a continuous strip past 60); 0 or less draws no ticks. */
  capacity: number;
  /** Rounds carried beyond the magazine. */
  reserve: number;
  /** The reload's progress, a 0..1 fraction on a labelled bar; negative while not reloading. Default -1. */
  reloading?: number;
  /** The fraction of capacity at or under which a non-empty magazine turns low (danger ink). Default 0.25. */
  low?: number;
  /** The weapon held in reserve, on a small plate over the readout; empty hides it. */
  secondary?: string;
  /** The reserve weapon's rounds; negative hides the figure. Default -1. */
  secondaryAmmo?: number;
  /** The input that swaps to it as the game names it (2), on a key cap (hidden on touch screens); empty hides it. */
  secondaryKey?: string;
}

/**
 * The player's ammunition: rounds in the magazine and in reserve, the
 * weapon's name and fire mode, reload progress and a reserve weapon. At
 * the screen's bottom corner on a tactical HUD plate lit at
 * its end: the reserve weapon on a small tag above, the weapon's name and
 * fire-mode pips as a caption, the magazine as the HUD's largest figure
 * with the reserve smaller beside it, and a tick per round under the count
 * (lit while loaded). Low and empty change the count's
 * ink and say so; a reload shows its progress. The game owns every count;
 * read only. The ticks' mask has no TSX surface: the ticks are separate
 * views.
 *
 * Also known as: ammo display, ammo hud, magazine counter, bullet counter, weapon hud, clip counter, rounds counter.
 */
export function AmmoCounter(props: AmmoCounterProps) {
  const slot = useDockedHudSlot();
  const low = () => props.magazine > 0 && props.magazine <= props.capacity * (props.low ?? 0.25);
  const empty = () => props.magazine <= 0;
  const reload = () => Math.min(Math.max(props.reloading ?? 0, 0), 1);
  const lit = (i: number) =>
    (props.mode ?? "auto") == "auto" || ((props.mode ?? "auto") == "burst" && i < 2) || ((props.mode ?? "auto") == "single" && i < 1);
  return (
    <View
      class={`@container/ammo group/ammo flex-col items-end gap-y-1 w-pane-xs min-w-0 max-w-full ${packClass("AmmoCounter", "root")} data-compact:gap-y-0.5 ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("shooter.ammo.name")}
      valueText={t("shooter.ammo.value", { magazine: props.magazine, capacity: props.capacity, reserve: props.reserve })}
      data-low={low()}
      data-empty={empty()}
    >
      <Show when={(props.secondary ?? "") != ""}>
        <View class={`flex-row items-center gap-1 max-w-full @Layout.text ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tag")}`}>
          <Text class={`${packClass("AmmoCounter", "secondary")} whitespace-nowrap truncate @Layout.text`}>{props.secondary}</Text>
          <Show when={(props.secondaryAmmo ?? -1) >= 0}>
            <Text class={`@Layout.content ${packClass("AmmoCounter", "secondary-ammo")} whitespace-nowrap`}>{formatNumber(props.secondaryAmmo ?? 0)}</Text>
          </Show>
          <Show when={(props.secondaryKey ?? "") != ""}>
            <InputGlyph class="max-w-1/2 pointer-coarse:hidden" keyLabel={props.secondaryKey} size="sm" />
          </Show>
        </View>
      </Show>
      <HudPlate variant="tactical" accent="end" tone={low() || empty() ? "danger" : "accent"} class="items-end max-w-full pe-4 gap-y-1">
        <View class="flex-row items-center justify-end gap-x-1.5 max-w-full @Layout.text">
          <View class="flex-row @Layout.content gap-x-0.75 @max-xs/ammo:hidden group-data-compact/ammo:hidden" data-auto={(props.mode ?? "auto") == "auto"} data-burst={(props.mode ?? "auto") == "burst"} data-single={(props.mode ?? "auto") == "single"}>
            <For each={[0, 1, 2]}>
              {(i) => <View class={`w-dot-lg h-meter-thin ${packClass("AmmoCounter", "mode-pip")}`} data-lit={lit(i())} />}
            </For>
          </View>
          <Text class={`@Layout.text ${packClass("AmmoCounter", "weapon")} whitespace-nowrap truncate`}>{props.weapon}</Text>
          <Show when={(props.mode ?? "auto") == "auto"}>
            <HudLabel class="@Layout.content">{t("shooter.ammo.auto")}</HudLabel>
          </Show>
          <Show when={(props.mode ?? "auto") == "burst"}>
            <HudLabel class="@Layout.content">{t("shooter.ammo.burst")}</HudLabel>
          </Show>
          <Show when={(props.mode ?? "auto") == "single"}>
            <HudLabel class="@Layout.content">{t("shooter.ammo.single")}</HudLabel>
          </Show>
        </View>
        <View class="flex-row items-baseline justify-end gap-x-2 max-w-full" cue={empty() ? "shake" : "recoil"} cueKey={props.magazine}>
          <HudCounter class={`@Layout.text ${packClass("AmmoCounter", "magazine")}`}>
            {formatNumber(props.magazine)}
          </HudCounter>
          <HudDivider class={`mx-0.5 ${packClass("AmmoCounter", "divider")}`} />
          <HudCounter class={`@Layout.content ${packClass("AmmoCounter", "reserve")}`}>{formatNumber(props.reserve)}</HudCounter>
        </View>
        <Show when={props.capacity > 0}>
          <Show
            when={props.capacity > 60}
            fallback={
              <View class="flex-row gap-x-0.5 w-full max-w-full h-meter @max-xs/ammo:h-meter-thin group-data-compact/ammo:h-meter-thin">
                <For each={Array.from({ length: Math.min(props.capacity, 60) }, (_, i) => i)}>
                  {(i) => <View class={`@Layout.fill h-full ${packClass("AmmoCounter", "tick")}`} data-on={i() < props.magazine} />}
                </For>
              </View>
            }
          >
            <View class={`relative w-full max-w-full h-meter ${packClass("AmmoCounter", "strip")} overflow-hidden`}>
              <View class={`absolute start-0 top-0 h-full ${packClass("AmmoCounter", "strip-fill")}`} style={{ width: `${Math.min(Math.max(props.magazine / props.capacity, 0), 1) * 100}%` }} />
            </View>
          </Show>
        </Show>
        <Show when={(props.reloading ?? -1) >= 0}>
          <View class="flex-row items-center gap-x-1.5 w-full">
            <HudLabel class={`@Layout.content ${packClass("AmmoCounter", "reloading")}`}>{t("shooter.ammo.reloading")}</HudLabel>
            <View role="progressbar" label={t("shooter.ammo.reloading")} valueMin={0} valueMax={1} valueNow={reload()} class={`@Layout.fill h-meter-thin ${packClass("AmmoCounter", "reload-track")} overflow-hidden`}>
              <View class={`h-full ${packClass("AmmoCounter", "reload-fill")}`} style={{ width: `${reload() * 100}%` }} />
            </View>
          </View>
        </Show>
        <Show when={props.magazine <= 0 && (props.reloading ?? -1) < 0}>
          <HudLabel class={packClass("AmmoCounter", "empty")}>{t("shooter.ammo.empty")}</HudLabel>
        </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<AmmoCounterProps>> = {
  default: {"weapon":"VK-7 Carbine","mode":"auto","magazine":24,"capacity":30,"reserve":120,"reloading":-1,"low":0.25,"secondary":"Hollow SMG","secondaryAmmo":32,"secondaryKey":"2"},
  low: {"weapon":"Brace-12","mode":"single","magazine":2,"capacity":6,"reserve":18,"reloading":-1,"low":0.34,"secondary":"","secondaryAmmo":-1,"secondaryKey":""},
  empty: {"weapon":"Talon AR","mode":"burst","magazine":0,"capacity":30,"reserve":0,"reloading":-1,"low":0.25,"secondary":"Wren Pistol","secondaryAmmo":15,"secondaryKey":"2"},
  reloading: {"weapon":"Wren Revolver","mode":"single","magazine":0,"capacity":6,"reserve":42,"reloading":0.55,"low":0.34,"secondary":"","secondaryAmmo":-1,"secondaryKey":""},
  belt: {"weapon":"Rampart LMG","mode":"auto","magazine":148,"capacity":200,"reserve":400,"reloading":-1,"low":0.25,"secondary":"","secondaryAmmo":-1,"secondaryKey":""},
  overflow: {"weapon":"Northern Relay Extended Marksman Rifle Mark Seven","mode":"burst","magazine":1024,"capacity":1024,"reserve":123456,"reloading":-1,"low":0.25,"secondary":"Hollow-Point Compact Submachine Gun","secondaryAmmo":12345,"secondaryKey":"Left Shoulder"},
};
