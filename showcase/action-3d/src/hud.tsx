import { og } from "@origingame/engine";
import { For, Image, Show, Text, View, createEffect, createSignal, t, untrack, useRecord, useResource } from "@origingame/engine/ui";
import { InputGlyph, SafeFrame, WorldAnchor } from "@origingame/engine/ui/controls";
import { Arena, HERO_TUNING, Hero, Opponent } from "./state.ts";

interface DamageHit {
  readonly id: string;
  readonly at: { x: number; y: number; z: number };
  readonly amount: number;
  readonly crit: boolean;
}

const ACTION_SLOTS = [
  { action: "attack", icon: "base/ui/icon-slash", labelKey: "arena.hint.attack" },
  { action: "heavy", icon: "base/ui/icon-heavy", labelKey: "arena.hint.heavy" },
  { action: "dodge", icon: "base/ui/icon-dodge", labelKey: "arena.hint.dodge" },
  { action: "parry", icon: "base/ui/icon-parry", labelKey: "arena.hint.parry" },
] as const;

/**
 * 0-FFI reactive Souls-like combat HUD:
 * - Reads ECS Health, Hero, Opponent, and Arena directly via useRecord / useResource.
 * - Minimalist dark translucent bars with crisp typography and generated combat icons.
 */
export function CombatHud() {
  const heroHp = useRecord("knight", og.Health);
  const hero = useRecord("knight", Hero);
  const foeHp = useRecord("revenant-0", og.Health);
  const foeTransform = useRecord("revenant-0", og.Transform);
  const foe = useRecord("revenant-0", Opponent);
  const arena = useResource(Arena);

  const hits = createSignal<readonly DamageHit[]>([]);
  let prevFoeHp = 120;
  let hitSeq = 0;

  createEffect(() => {
    const curFoe = foeHp()?.value ?? prevFoeHp;
    if (curFoe < prevFoeHp) {
      const delta = Math.round(prevFoeHp - curFoe);
      const pos = untrack(foeTransform)?.position;
      const at = pos ? { x: pos.x, y: pos.y + 1.9, z: pos.z } : { x: 0, y: 2, z: 0 };
      const combo = untrack(hero)?.combo ?? 0;
      const next: DamageHit = {
        id: `dmg-${++hitSeq}`,
        at,
        amount: delta,
        crit: delta >= 25 || combo >= 3,
      };
      hits.set([...untrack(hits).slice(-8), next]);
    }
    prevFoeHp = curFoe;
  });

  const heroVal = () => Math.round(heroHp()?.value ?? HERO_TUNING.health);
  const heroMax = () => Math.max(1, Math.round(heroHp()?.max ?? HERO_TUNING.health));
  const heroPct = () => Math.max(0, Math.min(100, (heroVal() / heroMax()) * 100));
  const heroLow = () => heroVal() <= HERO_TUNING.health * 0.25;

  const staminaVal = () => Math.round(hero()?.stamina ?? HERO_TUNING.stamina);
  const staminaMax = () => Math.max(1, Math.round(hero()?.maxStamina ?? HERO_TUNING.stamina));
  const staminaPct = () => Math.max(0, Math.min(100, (staminaVal() / staminaMax()) * 100));

  const foeVal = () => Math.round(foeHp()?.value ?? 0);
  const foeMax = () => Math.max(1, Math.round(foeHp()?.max ?? 120));
  const foePct = () => Math.max(0, Math.min(100, (foeVal() / foeMax()) * 100));
  const staggerPct = () => Math.max(0, Math.min(100, ((foe()?.stagger ?? 0) / Math.max(1, foe()?.maxStagger ?? 100)) * 100));

  const foePhaseLabel = () => {
    const state = foe()?.aiState ?? "engage";
    if (state === "telegraph") return t("arena.phase.telegraph");
    if (state === "stagger") return t("arena.phase.stagger");
    return t("arena.phase.engage");
  };

  return (
    <SafeFrame class="pointer-events-none">
      {/* Floating world-space damage numbers */}
      <For each={hits()} key={(h) => h.id}>
        {(hit) => (
          <WorldAnchor target={[hit().at.x, hit().at.y, hit().at.z]} clamp="none">
            <Text
              cue="pop"
              cueKey={hit().id}
              class={
                hit().crit
                  ? "font-display text-2xl font-bold text-amber-300 tabular-nums"
                  : "font-display text-lg font-bold text-stone-100 tabular-nums"
              }
            >
              {`-${hit().amount}`}
            </Text>
          </WorldAnchor>
        )}
      </For>

      {/* Top-center Souls-like Boss Health & Stagger Bar (no heavy opaque card) */}
      <Show when={foeHp() !== undefined && foe() !== undefined}>
        <View class="absolute top-6 start-1/2 -translate-x-1/2 w-pane-md max-w-[66%] flex-col gap-y-1.5">
          <View class="flex-row items-end justify-between gap-x-3 px-0.5">
            <View class="flex-row items-center gap-x-2.5">
              <Image
                src="base/ui/revenant-portrait"
                class="w-9 h-9 rounded-sm border border-amber-400/40 object-cover flex-none shadow-plate"
              />
              <View class="flex-col">
                <Text class="font-title text-base tracking-[0.14em] uppercase text-stone-100">
                  {t("arena.foe.name")}
                </Text>
                <Text class="font-serif text-xs italic text-amber-200/75">
                  {t("arena.foe.epithet")}
                </Text>
              </View>
            </View>
            <View class="flex-row items-center gap-x-2">
              <View class="px-2 py-0.5 rounded-sm bg-black/55 border border-amber-300/25">
                <Text class="font-sans text-[10px] font-semibold tracking-widest uppercase text-amber-200/90">
                  {foePhaseLabel()}
                </Text>
              </View>
              <Text class="font-mono text-xs font-semibold text-stone-200/90 tabular-nums">
                {`${foeVal()} / ${foeMax()}`}
              </Text>
            </View>
          </View>

          {/* Boss HP bar */}
          <View class="w-full h-3 bg-[#150c0c]/85 border border-amber-200/25 rounded-xs overflow-hidden shadow-plate">
            <View
              class="h-full bg-gradient-to-r from-[#7a1616] via-[#b82522] to-[#d9483b]"
              style={{ width: `${foePct()}%` }}
            />
          </View>

          {/* Boss posture / stagger hairline */}
          <View class="w-full h-1 bg-[#14100c]/80 border border-amber-200/15 rounded-xs overflow-hidden">
            <View
              class="h-full bg-gradient-to-r from-amber-600 to-amber-300"
              style={{ width: `${staggerPct()}%` }}
            />
          </View>
        </View>
      </Show>

      {/* Top-end Combo Readout */}
      <Show when={(hero()?.combo ?? 0) > 0}>
        <View
          cue="pop"
          cueKey={hero()?.combo ?? 0}
          class="absolute top-6 end-6 flex-col items-end backdrop-blur-sm bg-[#120d0b]/75 border border-amber-400/30 rounded-sm px-3.5 py-2 shadow-plate"
        >
          <Text class="font-title text-[10px] tracking-[0.2em] uppercase text-amber-300/85">
            {t("arena.combo")}
          </Text>
          <Text class="font-display text-3xl font-bold leading-none text-amber-200 tabular-nums">
            {`${hero()?.combo ?? 0}×`}
          </Text>
        </View>
      </Show>

      {/* Bottom-start Hero Portrait & Vitals */}
      <View class="absolute bottom-6 start-6 flex-row items-center gap-x-3 backdrop-blur-md bg-[#110d0b]/82 border border-amber-200/20 rounded-sm px-3.5 py-3 shadow-float w-pane-xs">
        <Image
          src="base/ui/knight-portrait"
          class="w-14 h-14 rounded-sm border border-amber-400/40 object-cover flex-none"
        />
        <View class="flex-1 min-w-0 flex-col gap-y-1.5">
          <View class="flex-row items-center justify-between gap-x-2">
            <Text class="font-title text-xs tracking-[0.16em] uppercase text-amber-200/90">
              {t("arena.title")}
            </Text>
            <Show
              when={(hero()?.parryTicks ?? 0) > 0}
              fallback={
                <Text class={`font-mono text-xs font-semibold tabular-nums ${heroLow() ? "text-red-400" : "text-stone-100"}`}>
                  {`${heroVal()} / ${heroMax()}`}
                </Text>
              }
            >
              <View class="px-1.5 py-0.5 rounded-xs bg-amber-500/25 border border-amber-300/60">
                <Text class="font-title text-[10px] tracking-widest uppercase text-amber-200">
                  {t("arena.parry")}
                </Text>
              </View>
            </Show>
          </View>

          {/* Hero HP */}
          <View class="w-full h-2.5 bg-[#1b0e0e]/90 border border-white/15 rounded-xs overflow-hidden">
            <View
              class={`h-full ${heroLow() ? "bg-red-500" : "bg-gradient-to-r from-[#8f1d1d] to-[#d93b32]"}`}
              style={{ width: `${heroPct()}%` }}
            />
          </View>

          {/* Hero Stamina */}
          <View class="w-full h-1.5 bg-[#0e1510]/90 border border-white/12 rounded-xs overflow-hidden">
            <View
              class="h-full bg-gradient-to-r from-emerald-700 to-emerald-400"
              style={{ width: `${staminaPct()}%` }}
            />
          </View>
        </View>
      </View>

      {/* Bottom-end Combat Action Bar with generated skill icons & InputGlyphs */}
      <View class="absolute bottom-6 end-6 flex-row items-end gap-x-2">
        {ACTION_SLOTS.map((slot) => (
          <View class="flex-col items-center gap-y-1">
            <View class="w-12 h-12 rounded-sm backdrop-blur-md bg-[#120e0b]/85 border border-amber-200/25 p-1 shadow-plate items-center justify-center relative">
              <Image src={slot.icon} class="w-full h-full object-contain rounded-xs" />
            </View>
            <View class="flex-row items-center gap-x-1">
              <InputGlyph action={slot.action} size="sm" />
              <Text class="font-sans text-[10px] tracking-wider uppercase text-stone-200/80">
                {t(slot.labelKey)}
              </Text>
            </View>
          </View>
        ))}
      </View>

      {/* Victory / Defeat centered banner */}
      <Show when={arena()?.victory || arena()?.defeat}>
        <View class="absolute inset-0 items-center justify-center bg-black/50 backdrop-blur-sm">
          <View class="w-pane-sm max-w-[90%] flex-col items-center gap-y-3 backdrop-blur-md bg-[#120d0a]/92 border-y-2 border-amber-400/55 px-8 py-6 shadow-float">
            <Text class="font-title text-3xl tracking-[0.22em] uppercase text-amber-200">
              {arena()?.victory ? t("arena.victory") : t("arena.defeat")}
            </Text>
            <Text class="font-serif text-sm italic text-stone-300/85 text-center">
              {arena()?.victory ? t("arena.victory.sub") : t("arena.defeat.sub")}
            </Text>
            <View class="w-full pt-2 flex-row items-center justify-between border-t border-amber-200/15">
              <Text class="font-sans text-xs uppercase tracking-wider text-stone-400">{t("arena.health")}</Text>
              <Text class="font-mono text-sm font-semibold text-stone-100 tabular-nums">
                {`${heroVal()} / ${heroMax()}`}
              </Text>
            </View>
          </View>
        </View>
      </Show>
    </SafeFrame>
  );
}
