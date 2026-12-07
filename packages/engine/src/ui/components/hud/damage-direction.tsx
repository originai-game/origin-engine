import { For, View, createEffect, createSignal, packClass, t, untrack, useClock } from "@origingame/engine/ui";
import "./damage-direction.en.strings.ts";

export interface DamageDirectionHit {
  /** The hit's key: a new id adds a crescent, a removed one clears it. */
  id: string;
  /** In radians from straight ahead, clockwise, relative to the view. */
  angle: number;
  /** 0 to 1, clamped: the wedge's opacity (55 % to full) and sweep width (8 % to 16 % of the ring). Default 0. */
  strength?: number;
  /** normal, shield (the shield took it) or critical; any other value or absent is normal. */
  kind?: string;
}

export interface DamageDirectionProps {
  /** Extra classes on the full-size layer, after its own. */
  class?: string;
  /** Recent hits. The game removes a hit when its mark should go, or set `life` to auto-expire them. Default none. */
  hits?: ReadonlyArray<DamageDirectionHit>;
  /** Optional seconds before each hit automatically fades and expires; omitted or `<= 0` keeps hits controlled by the caller. */
  life?: number | undefined;
}

interface AgedHit {
  readonly hit: DamageDirectionHit;
  readonly born: number;
}

/**
 * Shows the player which way recent hits came from, and how hard, as marks
 * round the view's centre, from the game's list of hits. Damage direction
 * round the view's centre: each recent hit a clean
 * crescent, a thick segment of the ring (`Hit.ring`) centred on where the
 * hit came from, wider and more opaque the stronger it was; a shield's in
 * the ally colour, a critical's thicker and brighter. Read only.
 *
 * Also known as: damage indicator, hit direction, directional damage, damage arc, threat indicator, hit indicator.
 */
export function DamageDirection(props: DamageDirectionProps) {
  const clock = useClock();
  const aged = createSignal<readonly AgedHit[]>([]);
  let seen = new Set<string>();
  let now = 0;
  let tick = -1;

  createEffect(() => {
    const life = props.life ?? 0;
    const hits = props.hits ?? [];
    if (life <= 0) {
      if (untrack(aged).length > 0) aged.set([]);
      seen = new Set();
      return;
    }
    const c = clock();
    if (c.tick !== tick) {
      tick = c.tick;
      now += c.dt;
    }
    const before = untrack(aged);
    const next = before.filter((s) => now - s.born < life);
    const listed = new Set<string>();
    for (const hit of hits) {
      listed.add(hit.id);
      if (seen.has(hit.id)) continue;
      next.push({ hit, born: now });
    }
    for (const s of next) listed.add(s.hit.id);
    seen = listed;
    if (next.length !== before.length || next.some((s, i) => s !== before[i])) aged.set(next);
  });

  const activeHits = () => {
    const life = props.life ?? 0;
    if (life <= 0) return (props.hits ?? []).map((hit) => ({ hit, fade: 1 }));
    return aged().map((s) => {
      const rem = Math.max(0, 1 - (now - s.born) / life);
      return { hit: s.hit, fade: Math.min(1, rem * 2.5) };
    });
  };

  return (
    <View class={`relative w-full h-full min-w-0 min-h-0 items-center justify-center pointer-events-none ${props.class ?? ""}`} role="image" label={t("shooter.damage.name")}>
      <For each={activeHits()} key={(entry) => entry.hit.id}>
        {(entry) => {
          const h = () => entry().hit;
          const strength = () => Math.min(Math.max(h().strength ?? 0, 0), 1);
          /** The crescent's share of the ring: 8 % to 16 % by strength. */
          const span = () => 0.08 + 0.08 * strength();
          const kindClass = () => (h().kind === "shield" || h().kind === "critical" ? packClass("Hit", "arc", h().kind) : "");
          const turn = () => (h().angle * 180) / Math.PI - span() * 180;
          return (
            <View class={`absolute ${packClass("Hit", "ring")}`} style={{ opacity: (0.55 + strength() * 0.45) * entry().fade }}>
              <View
                class={`absolute inset-0 ${packClass("Hit", "arc")} ${kindClass()}`}
                style={{ transform: `rotate(${turn()}deg)` }}
                wipe={span()}
              />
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
