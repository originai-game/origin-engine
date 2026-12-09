import { og } from "@origingame/engine";
import { For, Image, Show, Text, View, createEffect, createSignal, t, untrack, useClock, useRead, useRecord, useResource } from "@origingame/engine/ui";
import { InputGlyph, Progress, SafeFrame, WorldAnchor } from "@origingame/engine/ui/controls";
import { Arena } from "./duel.ts";
import { HERO_TUNING, Hero } from "./hero.ts";
import { Intro } from "./intro.ts";
import { Revenant } from "./revenant.ts";
import { Sighted } from "./sight.ts";
import { Victory, bestTicks } from "./victory.ts";

interface DamageHit {
  readonly id: string;
  readonly at: { x: number; y: number; z: number };
  readonly amount: number;
  readonly crit: boolean;
  readonly expiresAt: number;
}

const ACTION_SLOTS = [
  { action: "attack", icon: "base/ui/icon-slash", labelKey: "arena.hint.attack", minStamina: 0 },
  { action: "heavy", icon: "base/ui/icon-heavy", labelKey: "arena.hint.heavy", minStamina: 20 },
  { action: "dodge", icon: "base/ui/icon-dodge", labelKey: "arena.hint.dodge", minStamina: 18 },
  { action: "parry", icon: "base/ui/icon-parry", labelKey: "arena.hint.parry", minStamina: 0 },
] as const;

/** The duel's HUD, read straight from the world: health, stamina, the flask and knives, the revenant's posture and phase, the combo, the intro's captions and the outcome. */
export function CombatHud() {
  const heroHp = useRecord("knight", og.Health);
  const hero = useRecord("knight", Hero);
  const foeHp = useRecord("revenant-0", og.Health);
  const foeTransform = useRecord("revenant-0", og.Transform);
  const foe = useRecord("revenant-0", Revenant);
  const foeGuard = useRecord("revenant-0", og.Guard);
  const stamina = useRecord("knight/stamina", og.Stat);
  const flask = useRecord("knight/flask", og.Ability);
  const knives = useRecord("knight/knives", og.Ability);
  const arena = useResource(Arena);
  const intro = useResource(Intro);
  const sighted = useResource(Sighted);
  const victory = useResource(Victory);
  const best = useRead(bestTicks);
  const clock = useClock();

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
      const c = untrack(clock);
      const now = c.tick * c.dt;
      const next: DamageHit = {
        id: `dmg-${++hitSeq}`,
        at,
        amount: delta,
        crit: delta >= 25 || combo >= 3,
        expiresAt: now + 1.05,
      };
      hits.set([...untrack(hits).filter((h) => h.expiresAt > now).slice(-7), next]);
    }
    prevFoeHp = curFoe;
  });

  createEffect(() => {
    if (hits().length === 0) return;
    const c = clock();
    const now = c.tick * c.dt;
    const active = untrack(hits);
    if (active.some((h) => h.expiresAt <= now)) {
      hits.set(active.filter((h) => h.expiresAt > now));
    }
  });

  const heroVal = () => Math.round(heroHp()?.value ?? HERO_TUNING.health);
  const heroMax = () => Math.max(1, Math.round(heroHp()?.max ?? HERO_TUNING.health));
  const heroPct = () => Math.max(0, Math.min(100, (heroVal() / heroMax()) * 100));
  const heroLow = () => heroVal() <= HERO_TUNING.health * 0.25;

  const staminaVal = () => Math.round(stamina()?.value ?? HERO_TUNING.stamina);
  const staminaPct = () => Math.max(0, Math.min(100, (staminaVal() / HERO_TUNING.stamina) * 100));

  const foeVal = () => Math.round(foeHp()?.value ?? 0);
  const foeMax = () => Math.max(1, Math.round(foeHp()?.max ?? 120));
  const foePct = () => Math.max(0, Math.min(100, (foeVal() / foeMax()) * 100));
  // Posture: what the blows have taken of its poise.
  const staggerPct = () => {
    const g = foeGuard();
    return g ? Math.max(0, Math.min(100, (1 - g.poise / Math.max(1, g.maxPoise)) * 100)) : 0;
  };

  const foePhaseLabel = () => {
    const phase = foe()?.phase ?? "dormant";
    if (phase === "strike" || phase === "hurl") return t("arena.phase.telegraph");
    if (phase === "stagger") return t("arena.phase.stagger");
    if (phase === "dormant") return t("arena.phase.dormant");
    if (phase === "search") return t("arena.phase.search");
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
                  ? "font-display text-2xl font-bold text-amber-300 tabular-nums text-shadow-md starting:translate-y-2 transition duration-200 ease-out"
                  : "font-display text-lg font-bold text-stone-100 tabular-nums text-shadow-md starting:translate-y-1.5 transition duration-200 ease-out"
              }
            >
              {`-${hit().amount}`}
            </Text>
          </WorldAnchor>
        )}
      </For>

      {/* Top-center Souls-like Boss Health & Stagger Bar, dimmed while the revenant is out of sight, gone once it is slain */}
      <Show when={foeHp() !== undefined && foe() !== undefined && !foe()!.dead}>
        <View class={`absolute top-6 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 w-pane-md max-w-[64%] flex-col gap-y-1.5 transition duration-300 ${sighted()?.foeVisible ? "opacity-100" : "opacity-55"}`}>
          <View class="flex-row items-end justify-between gap-x-3 px-2 py-1 rounded-xs bg-[#0d0807]/58 border border-amber-200/12 backdrop-blur-sm">
            <View class="flex-row items-center gap-x-2.5">
              <Image
                src="base/ui/revenant-portrait"
                class="w-10 h-10 rounded-xs border border-amber-300/50 object-cover flex-none shadow-panel"
              />
              <View class="flex-col gap-y-0.5">
                <Text class="font-title text-base tracking-[0.14em] uppercase text-stone-50 text-shadow-lg">
                  {t("arena.foe.name")}
                </Text>
                <Text class="font-serif text-xs italic text-amber-200 text-shadow-md">
                  {t("arena.foe.epithet")}
                </Text>
              </View>
            </View>
            <View class="flex-row items-center gap-x-2">
              <View class="px-2 py-0.5 rounded-xs bg-[#120c0a]/85 border border-amber-300/40 surface-rim shadow-plate">
                <Text class="font-sans text-[10px] font-semibold tracking-widest uppercase text-amber-200 text-trim">
                  {foePhaseLabel()}
                </Text>
              </View>
              <Text class="font-mono text-xs font-semibold text-stone-50 tabular-nums text-shadow-md">
                {`${foeVal()} / ${foeMax()}`}
              </Text>
            </View>
          </View>

          {/* Boss HP bar with live gold damage-drain trail and iron end brackets */}
          <Progress
            value={foePct()}
            trail
            size="md"
            label={t("arena.foe.name")}
            class="w-full h-3 rounded-xs bg-[#140b0b]/90 border border-amber-200/30 surface-brackets shadow-panel"
            fillClass="rounded-xs bg-gradient-to-r from-[#731414] via-[#b82522] to-[#e04c38]"
            trailClass="bg-amber-200/75"
          />

          {/* Boss posture / stagger hairline */}
          <Progress
            value={staggerPct()}
            size="sm"
            class="w-full h-1 rounded-xs bg-[#14100c]/85 border border-amber-200/18"
            fillClass="rounded-xs bg-gradient-to-r from-amber-600 to-amber-300"
          />
        </View>
      </Show>

      {/* Top-end Combo Readout */}
      <Show when={(hero()?.combo ?? 0) > 0}>
        <View
          cue="pop"
          cueKey={hero()?.combo ?? 0}
          class="absolute top-6 end-6 flex-col items-end corner-cut backdrop-blur-md bg-[#120d0b]/84 border border-amber-400/40 surface-brushed surface-rim px-4 py-2 shadow-panel"
        >
          <Text class="font-title text-[10px] tracking-[0.22em] uppercase text-amber-300/90 text-shadow-sm">
            {t("arena.combo")}
          </Text>
          <Text class="font-display text-3xl font-bold leading-none text-amber-200 tabular-nums text-shadow-md">
            {`${hero()?.combo ?? 0}×`}
          </Text>
        </View>
      </Show>

      {/* Bottom-start Hero Portrait & Vitals */}
      <View class="absolute bottom-6 start-6 flex-row items-center gap-x-3 corner-cut backdrop-blur-md backdrop-saturate-125 bg-[#110d0b]/86 border border-stone-400/24 border-t-amber-300/38 surface-brushed surface-rim px-3.5 py-3 shadow-panel w-pane-xs">
        <Image
          src="base/ui/knight-portrait"
          class="w-14 h-14 rounded-xs border border-amber-300/45 object-cover flex-none shadow-plate"
        />
        <View class="flex-1 min-w-0 flex-col gap-y-1.5">
          <View class="flex-row items-center justify-between gap-x-2">
            <Text class="font-title text-xs tracking-[0.16em] uppercase text-amber-200/95 text-shadow-sm">
              {t("arena.title")}
            </Text>
            <Show
              when={hero()?.guarding ?? false}
              fallback={
                <Text class={`font-mono text-xs font-semibold tabular-nums ${heroLow() ? "text-red-400" : "text-stone-100"}`}>
                  {`${heroVal()} / ${heroMax()}`}
                </Text>
              }
            >
              <View class="px-1.5 py-0.5 rounded-xs bg-amber-500/25 border border-amber-300/60">
                <Text class="font-title text-[10px] tracking-widest uppercase text-amber-200 text-trim">
                  {t("arena.parry")}
                </Text>
              </View>
            </Show>
          </View>

          {/* Hero HP */}
          <Progress
            value={heroPct()}
            trail
            critical={25}
            size="md"
            label={t("arena.health")}
            class="w-full h-2.5 rounded-xs bg-[#1b0e0e]/92 border border-white/15"
            fillClass="rounded-xs bg-gradient-to-r from-[#8f1d1d] to-[#e04036]"
            trailClass="bg-amber-200/70"
          />

          {/* Hero Stamina */}
          <Progress
            value={staminaPct()}
            size="sm"
            class="w-full h-1.5 rounded-xs bg-[#0e1510]/92 border border-white/12"
            fillClass="rounded-xs bg-gradient-to-r from-emerald-700 to-emerald-400"
          />
        </View>
      </View>

      {/* Bottom-end Forged Iron Skill Sockets & Unified InputGlyphs */}
      <View class="absolute bottom-6 end-6 flex-row items-end gap-x-2.5">
        {ACTION_SLOTS.map((slot) => (
          <View class="flex-col items-center gap-y-1.5">
            <View
              class={`w-13 h-13 corner-cut backdrop-blur-md bg-[#120d0a]/88 border border-stone-400/28 border-t-amber-300/38 surface-bevel shadow-sunk p-1.5 items-center justify-center relative transition duration-150 ${
                staminaVal() < slot.minStamina ? "opacity-45" : "opacity-100"
              }`}
            >
              <Image src={slot.icon} class="w-full h-full object-contain rounded-xs" />
            </View>
            <View class="flex-row items-center gap-x-1.5">
              <InputGlyph action={slot.action} size="sm" />
              <Text class="font-sans text-[10px] font-semibold tracking-wider uppercase text-stone-100/90 text-shadow-sm">
                {t(slot.labelKey)}
              </Text>
            </View>
          </View>
        ))}
      </View>

      {/* The intro's captions */}
      <Show when={(intro()?.caption ?? "") !== ""}>
        <View class="absolute bottom-28 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 max-w-[70%] flex-col items-center gap-y-1 px-5 py-2.5 rounded-xs bg-[#0d0807]/70 backdrop-blur-sm">
          <Text class="font-title text-[10px] tracking-[0.22em] uppercase text-amber-300/90">{intro()?.speaker ?? ""}</Text>
          <Text class="font-serif text-base italic text-stone-50 text-center text-shadow-md">{intro()?.caption ?? ""}</Text>
        </View>
      </Show>

      {/* The flask's draughts and the knives in hand */}
      <View class="absolute bottom-32 end-6 flex-row items-center gap-x-4 px-3 py-1.5 corner-cut bg-[#120d0a]/80 border border-stone-400/24">
        {([["flask", "arena.flask", flask], ["throw", "arena.knives", knives]] as const).map(([action, label, ability]) => (
          <View class="flex-row items-center gap-x-1.5">
            <InputGlyph action={action} size="sm" />
            <Text class="font-sans text-[10px] font-semibold tracking-wider uppercase text-stone-100/90">{t(label)}</Text>
            <Text class="font-mono text-sm font-bold text-amber-200 tabular-nums">{`${ability()?.charges ?? 0}`}</Text>
          </View>
        ))}
      </View>

      {/* Victory / Defeat centered banner, lifted once the gate opens */}
      <Show when={(arena()?.victory && (victory()?.stage ?? 0) < 2) || arena()?.defeat}>
        <View class="absolute inset-0 items-center justify-center bg-black/55 backdrop-blur-sm starting:opacity-0 transition duration-200">
          <View class="w-pane-sm max-w-[90%] flex-col items-center gap-y-3 corner-cut backdrop-blur-md bg-[#120d0a]/94 border border-amber-300/35 border-y-2 border-y-amber-400/65 surface-brushed surface-filigree surface-rim px-8 py-6 shadow-float starting:scale-95 transition duration-200 ease-out">
            <Text class="font-title text-3xl tracking-[0.22em] uppercase text-amber-200 text-shadow-md">
              {arena()?.victory ? t("arena.victory") : t("arena.defeat")}
            </Text>
            <Text class="font-serif text-sm italic text-stone-300/90 text-center">
              {arena()?.victory ? t("arena.victory.sub") : t("arena.defeat.sub")}
            </Text>
            <View class="w-full pt-2 flex-row items-center justify-between border-t border-amber-200/18">
              <Text class="font-sans text-xs uppercase tracking-wider text-stone-400">{t("arena.health")}</Text>
              <Text class="font-mono text-sm font-semibold text-stone-100 tabular-nums">
                {`${heroVal()} / ${heroMax()}`}
              </Text>
            </View>
            <Show when={(arena()?.victory ?? false) && best() > 0}>
              <Text class="font-mono text-xs text-amber-200/90 tabular-nums">{t("arena.best", { time: (best() / 60).toFixed(2) })}</Text>
            </Show>
            <Show when={arena()?.defeat ?? false}>
              <View class="flex-row items-center gap-x-2">
                <InputGlyph action="retry" size="sm" />
                <Text class="font-sans text-xs uppercase tracking-wider text-amber-200">{t("arena.retry")}</Text>
              </View>
            </Show>
          </View>
        </View>
      </Show>
    </SafeFrame>
  );
}
