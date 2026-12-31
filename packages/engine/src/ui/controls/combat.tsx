import type { Texture } from "@origingame/engine";
import { For, Image, Show, Text, View, usePart } from "@origingame/engine/ui";
import { Opening, Plate } from "./plate";
import { Progress, type ProgressProps } from "./progress";

export interface IconMeterProps {
  /** Whole units held, clamped to the number of icons in the row. */
  value: number;
  /** Capacity of the row in icons, up to 20. */
  max: number;
  /** Picture repeated once per unit. Empty units dim. */
  icon: Texture | string;
  /** Accessible name; the count is exposed without drawing duplicate digits. */
  label: string;
  /** Each icon's width in CSS px (default 20). */
  size?: number | undefined;
  /** The skin's part it is drawn with (default `icon-meter`): its class and frame are the ground behind the row, its piece `icon` each picture, `data-empty` once spent, or the picture of its piece `empty` instead. */
  part?: string | undefined;
  /** Additional Tailwind classes for the row, such as its gap or position. */
  class?: string | undefined;
}

/**
 * What is counted in whole pictures: hearts, charges, ammunition, foes left in a wave.
 *
 * Also known as: hearts, pips, lives, ammo counter, wave counter, charges
 */
export function IconMeter(props: IconMeterProps) {
  const look = usePart("icon-meter", () => props.part);
  const count = () => (Number.isFinite(props.max) ? Math.min(20, Math.max(0, Math.floor(props.max))) : 0);
  const filled = () => (Number.isFinite(props.value) ? Math.min(count(), Math.max(0, Math.floor(props.value))) : 0);
  return (
    <View
      role="progressbar"
      label={props.label}
      valueMin={0}
      valueMax={count()}
      valueNow={filled()}
      frame={look().frame}
      feedback={look().feedback}
      class={`flex-row items-center gap-x-1 pointer-events-none ${look().class} ${props.class ?? ""}`}
    >
      <For each={Array.from({ length: count() }, (_, i) => i)} key={(i) => i}>
        {(i) => <Image hidden src={(i() >= filled() ? look().image("empty") : undefined) ?? props.icon} data-empty={i() >= filled() || undefined} class={`object-contain ${look().piece(i() >= filled() && look().image("empty") ? "empty" : "icon")}`} style={{ width: `${props.size ?? 20}px`, height: `${props.size ?? 20}px` }} />}
      </For>
    </View>
  );
}

export interface BossBarProps {
  /** Localized enemy name, also the accessible label of the health bar. */
  name: string;
  /** Localized current action or phase, announced as it changes; left out, none is drawn. */
  phase?: string | undefined;
  /** Enemy portrait texture or asset id, drawn beside the meters. */
  portrait?: Texture | string | undefined;
  /** Current health in the same units as `max`. */
  value: number;
  /** Health when full; defaults to 100. */
  max?: number | undefined;
  /** Number of equal health segments, 2 to 20; omitted leaves the bar continuous. */
  segments?: number | undefined;
  /** Hold lost health briefly behind the fill, then drain it. */
  trail?: boolean | undefined;
  /** A second independent resource (posture, barrier or cast). */
  secondary?: ProgressProps | undefined;
  /** How wide it is drawn, in CSS px, when its part has a picture. */
  width?: number | undefined;
  /** The skin's part it is drawn with (default `boss-bar`). Its class and frame are the header's ground and its pieces `portrait`, `name` and `phase`; a picture places them in its openings `portrait`, `name`, `phase`, `health` and `secondary`. */
  part?: string | undefined;
  /** The part of its health bar (default `progress-danger`). */
  healthPart?: string | undefined;
  /** Additional Tailwind classes for the whole encounter header, including its width and placement. */
  class?: string | undefined;
}

/**
 * A boss's name and life, with what it is doing and a second meter where the
 * game has them. Mount it while the fight is on. A part with a picture (`art`)
 * draws it whole, and its openings say where each goes.
 *
 * ```tsx
 * <BossBar part="king" healthPart="blood" width={680} name={t("king.name")} value={hp()} max={max()} trail />
 * ```
 *
 * Also known as: boss bar, boss health bar, enemy health bar, encounter header, posture bar
 */
export function BossBar(props: BossBarProps) {
  const look = usePart("boss-bar", () => props.part);
  const name = () => <Text class={look().piece("name")}>{props.name}</Text>;
  const phase = () => <Text live="polite" class={look().piece("phase")}>{props.phase}</Text>;
  const portrait = () => <Image hidden src={props.portrait!} class={`object-cover ${look().piece("portrait")}`} />;
  const health = () => (
    <Progress part={props.healthPart ?? "progress-danger"} label={props.name} value={props.value} max={props.max} segments={props.segments} trail={props.trail} />
  );
  return (
    <Show
      when={look().art}
      fallback={
        <View frame={look().frame} feedback={look().feedback} class={`flex-row items-center gap-x-2 pointer-events-none ${look().class} ${props.class ?? ""}`}>
          <Show when={props.portrait}>{portrait()}</Show>
          <View class="flex-1 min-w-0 flex-col gap-y-1">
            <View class="flex-row items-center justify-between gap-x-2">
              {name()}
              <Show when={props.phase}>{phase()}</Show>
            </View>
            {health()}
            <Show when={props.secondary}>
              <Progress size="sm" {...props.secondary!} />
            </Show>
          </View>
        </View>
      }
    >
      <Plate part={props.part ?? "boss-bar"} width={props.width} class={`pointer-events-none ${props.class ?? ""}`}>
        <Show when={props.portrait}><Opening name="portrait">{portrait()}</Opening></Show>
        <Opening name="health">{health()}</Opening>
        <Show when={props.secondary}><Opening name="secondary"><Progress size="sm" {...props.secondary!} /></Opening></Show>
        <Opening name="name" class="place-items-center">{name()}</Opening>
        <Show when={props.phase}><Opening name="phase" class="place-items-center">{phase()}</Opening></Show>
      </Plate>
    </Show>
  );
}
