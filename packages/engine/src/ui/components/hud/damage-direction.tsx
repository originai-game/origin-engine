import { For, Line, View, packClass, t } from "@origingame/engine/ui";
import "./damage-direction.en.strings.ts";

export interface DamageDirectionHit {
  id: string;
  /** In radians from straight ahead, clockwise, relative to the view. */
  angle: number;
  /** 0 to 1: the wedge's opacity and sweep width. */
  strength?: number;
  /** normal, shield (the shield took it) or critical. */
  kind?: string;
}

export interface DamageDirectionProps {
  class?: string;
  /** Recent hits. The game removes a hit when its mark should go. */
  hits?: ReadonlyArray<DamageDirectionHit>;
}

const TAU = Math.PI * 2;

/** Builds a curved arc centered at `angle` with radius `r` and half-span `half` radians. */
function arcPoints(angle: number, half: number, r: number, steps = 16): readonly number[] {
  const points: number[] = [];
  for (let k = 0; k <= steps; k++) {
    const theta = angle - half + (k * 2 * half) / steps;
    points.push(50 + r * Math.sin(theta), 50 - r * Math.cos(theta));
  }
  return points;
}

/** Builds a sharp directional chevron peak at `angle` pointing outward toward the attacker. */
function chevronPoints(angle: number, half: number): readonly number[] {
  const sinA = Math.sin(angle);
  const cosA = Math.cos(angle);
  const sinL = Math.sin(angle - half);
  const cosL = Math.cos(angle - half);
  const sinR = Math.sin(angle + half);
  const cosR = Math.cos(angle + half);
  return [
    50 + 40 * sinL, 50 - 40 * cosL,
    50 + 49 * sinA, 50 - 49 * cosA,
    50 + 40 * sinR, 50 - 40 * cosR,
  ];
}

/**
 * Tapered glowing directional damage wedge around the reticle: combines a
 * broad soft outer aura arc, a tighter high-intensity core arc, and a sharp
 * peak chevron pointing directly toward the attacker so hit direction reads
 * instantaneously in fast combat. Read only.
 */
export function DamageDirection(props: DamageDirectionProps) {
  return (
    <View class={`relative w-full h-full min-w-0 min-h-0 pointer-events-none ${props.class ?? ""}`} role="image" label={t("shooter.damage.name")}>
      <For each={props.hits ?? []} key={(h) => h.id}>
        {(h) => {
          const strength = () => Math.min(Math.max(h().strength ?? 0, 0), 1);
          const halfSpan = () => (0.045 + 0.04 * strength()) * TAU;
          const kindClass = () => (h().kind === "shield" || h().kind === "critical" ? packClass("Hit", "arc", h().kind) : "");
          const deg = () => (h().angle * 180) / Math.PI;
          const glowTone = () =>
            h().kind === "shield"
              ? "from-ally/65 via-ally/25 to-transparent"
              : h().kind === "critical"
                ? "from-critical/80 via-foe/35 to-transparent"
                : "from-foe/65 via-foe/20 to-transparent";
          return (
            <View
              class="absolute inset-0 flex-row items-center justify-center"
              style={{ opacity: 0.45 + strength() * 0.55 }}
            >
              <View class={`relative ${packClass("Hit", "ring")}`}>
                {/* Soft directional glow bloom behind the wedge apex */}
                <View class="absolute inset-0 pointer-events-none" style={{ transform: `rotate(${deg()}deg)` }}>
                  <View class={`absolute top-0 left-1/2 -translate-x-1/2 w-xl h-md rounded-capsule bg-gradient-to-b ${glowTone()}`} />
                </View>
                {/* Wide tapered outer tail arc */}
                <Line
                  viewBox={[0, 0, 100, 100]}
                  points={arcPoints(h().angle, halfSpan(), 43, 18)}
                  class={`absolute inset-0 w-full h-full opacity-muted ${packClass("Hit", "arc")} ${kindClass()}`}
                />
                {/* Tighter bright core arc (thicker center wedge silhouette) */}
                <Line
                  viewBox={[0, 0, 100, 100]}
                  points={arcPoints(h().angle, halfSpan() * 0.58, 45.5, 14)}
                  class={`absolute inset-0 w-full h-full ${packClass("Hit", "arc")} ${kindClass()}`}
                />
                {/* Sharp outward directional peak chevron */}
                <Line
                  viewBox={[0, 0, 100, 100]}
                  points={chevronPoints(h().angle, halfSpan() * 0.34)}
                  class={`absolute inset-0 w-full h-full ${packClass("Hit", "arc")} ${kindClass()}`}
                />
              </View>
            </View>
          );
        }}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<DamageDirectionProps>> = {
  default: {"hits":[{"id":"h1","angle":0.9,"strength":0.9,"kind":"normal"},{"id":"h2","angle":-2.4,"strength":0.5,"kind":"shield"}]},
  crowded: {"hits":[{"id":"a","angle":0,"strength":1,"kind":"critical"},{"id":"b","angle":1.57,"strength":0.7,"kind":"normal"},{"id":"c","angle":3.14,"strength":0.4,"kind":"normal"},{"id":"d","angle":-1.57,"strength":0.6,"kind":"shield"},{"id":"e","angle":-0.6,"strength":0.3,"kind":"normal"}]},
};
