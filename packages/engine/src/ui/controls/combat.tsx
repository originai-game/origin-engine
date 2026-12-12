import type { Texture } from "@origingame/engine";
import { For, Image, Show, Text, View } from "@origingame/engine/ui";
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
  /** Additional Tailwind classes for the row, such as its gap or position. */
  class?: string | undefined;
  /** Additional Tailwind classes for each icon, such as its size or pixel filtering. */
  iconClass?: string | undefined;
}

/** A discrete resource shown as hearts, charges or ammo pips. */
export function IconMeter(props: IconMeterProps) {
  const count = () => (Number.isFinite(props.max) ? Math.min(20, Math.max(0, Math.floor(props.max))) : 0);
  const filled = () => (Number.isFinite(props.value) ? Math.min(count(), Math.max(0, Math.floor(props.value))) : 0);
  return (
    <View
      role="progressbar"
      label={props.label}
      valueMin={0}
      valueMax={count()}
      valueNow={filled()}
      class={`flex-row items-center gap-x-1 pointer-events-none ${props.class ?? ""}`}
    >
      <For each={Array.from({ length: count() }, (_, i) => i)} key={(i) => i}>
        {(i) => <Image hidden src={props.icon} class={`size-5 object-contain ${i() < filled() ? "" : "opacity-25"} ${props.iconClass ?? ""}`} />}
      </For>
    </View>
  );
}

export interface BossBarProps {
  /** Localized enemy name, also the accessible label of the health bar. */
  name: string;
  /** Localized current action or phase announced as it changes. */
  phase: string;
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
  /** Additional Tailwind classes for the delayed damage trail. */
  trailClass?: string | undefined;
  /** Tailwind classes for the health fill in place of the danger colour. */
  fillClass?: string | undefined;
  /** Additional Tailwind classes for the health track. */
  trackClass?: string | undefined;
  /** A second independent resource (posture, barrier or cast). */
  secondary?: ProgressProps | undefined;
  /** Additional Tailwind classes for the whole encounter header, including its width and placement. */
  class?: string | undefined;
  /** Additional Tailwind classes for the enemy's name. */
  nameClass?: string | undefined;
  /** Additional Tailwind classes for the phase callout. */
  phaseClass?: string | undefined;
}

/** Encounter header with a phase callout, health and optional secondary meter. Mount while engaged. */
export function BossBar(props: BossBarProps) {
  return (
    <View class={`flex-row items-center gap-x-2 pointer-events-none ${props.class ?? ""}`}>
      <Show when={props.portrait}>
        <Image hidden src={props.portrait!} class="size-11 flex-none object-cover border border-tint/40" />
      </Show>
      <View class="flex-1 min-w-0 flex-col gap-y-1">
        <View class="flex-row items-center justify-between gap-x-2">
          <Text class={`text-sm font-bold text-fg text-shadow-md ${props.nameClass ?? ""}`}>{props.name}</Text>
          <Text live="polite" class={`text-xs text-warn text-shadow-md ${props.phaseClass ?? ""}`}>
            {props.phase}
          </Text>
        </View>
        <Progress
          label={props.name}
          value={props.value}
          max={props.max}
          segments={props.segments}
          tone="danger"
          trail={props.trail}
          trailClass={props.trailClass}
          trackClass={props.trackClass}
          fillClass={props.fillClass}
        />
        <Show when={props.secondary}>
          <Progress size="sm" {...props.secondary!} />
        </Show>
      </View>
    </View>
  );
}
