import { og } from "@origingame/engine";
import { Image, Show, Text, View, t, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { AbilitySlot, BossBar, DamageNumbers, InputGlyph, Pressable, Progress, SafeFrame, StatusGrid, Subtitles, TouchButton, TouchLayout, TouchPause, WorldAnchor } from "@origingame/engine/ui/controls";
import { Arena } from "./duel.ts";
import { HERO_TUNING, Hero } from "./hero.ts";
import { Intro } from "./intro.ts";
import { REVENANT, Revenant } from "./revenant.ts";
import { Sighted } from "./sight.ts";
import { Victory, bestTicks } from "./victory.ts";

/** The knight's four moves as the HUD's sockets show them; `ability` names the og.Ability a socket reads its cost and its waits from. */
const ACTION_SLOTS = [
  { action: "attack", icon: "base/ui/icon-slash", labelKey: "arena.hint.attack", ability: "" },
  { action: "heavy", icon: "base/ui/icon-heavy", labelKey: "arena.hint.heavy", ability: "" },
  { action: "dodge", icon: "base/ui/icon-dodge", labelKey: "arena.hint.dodge", ability: "knight/dodge" },
  { action: "parry", icon: "base/ui/icon-parry", labelKey: "arena.hint.parry", ability: "knight/parry" },
] as const;

/** The knight's four signs, each socket reading its recharge from its og.Ability. */
const SIGN_SLOTS = [
  { action: "igni", icon: "base/ui/icon-igni", labelKey: "arena.sign.igni", ability: "knight/igni" },
  { action: "aard", icon: "base/ui/icon-aard", labelKey: "arena.sign.aard", ability: "knight/aard" },
  { action: "quen", icon: "base/ui/icon-quen", labelKey: "arena.sign.quen", ability: "knight/quen" },
  { action: "yrden", icon: "base/ui/icon-yrden", labelKey: "arena.sign.yrden", ability: "knight/yrden" },
] as const;

const STATUS_ICONS: Record<string, string> = {
  burning: "base/ui/icon-heavy",
  rattled: "base/ui/icon-dodge",
  ward: "base/ui/icon-parry",
  kindled: "base/ui/icon-slash",
  quen: "base/ui/icon-quen",
};

/** The duel's HUD, read straight from the world: health, stamina, the flask and knives, the revenant's posture and phase, the combo, the intro's captions and the outcome. */
export function CombatHud(props: { onAgain?: () => void }) {
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const narrow = () => viewport().width < 600;
  const heroHp = useRecord("knight", og.Health);
  const hero = useRecord("knight", Hero);
  const guard = useRecord("knight", og.Guard);
  const intro = useResource(Intro);
  const effects = useRead((world) => {
    const knight = world.find("knight");
    return knight === null ? [] : og.abilities.statuses(world, knight);
  });
  const foeHp = useRecord("revenant-0", og.Health);
  const target = useRead((world) => world.find("revenant-0"));
  const foe = useRecord("revenant-0", Revenant);
  const foeGuard = useRecord("revenant-0", og.Guard);
  const stamina = useRecord("knight/stamina", og.Stat);
  const flask = useRecord("knight/flask", og.Ability);
  const knives = useRecord("knight/knives", og.Ability);
  const arena = useResource(Arena);
  const captions = useRead((world) => og.timeline.captions(world));
  // Each socket's ability as the engine reads it: its cost against the stamina pool, its recharge and its charges.
  const slots = useRead((world) =>
    ACTION_SLOTS.map((slot) => {
      const ability = slot.ability === "" ? null : world.find(slot.ability);
      return ability === null ? null : og.abilities.view(world, ability);
    }),
  );
  const signs = useRead((world) =>
    SIGN_SLOTS.map((slot) => {
      const ability = world.find(slot.ability);
      return ability === null ? null : og.abilities.view(world, ability);
    }),
  );
  const sighted = useResource(Sighted);
  const victory = useResource(Victory);
  const best = useRead(bestTicks);
  const touchSkill = (slot: typeof ACTION_SLOTS[number], i: number) => (
    <TouchButton action={slot.action} label={t(slot.labelKey)}>
      <AbilitySlot {...(slots()?.[i] ?? {})} action="" compact icon={slot.icon} name={t(slot.labelKey)} slotClass="rounded-full" />
    </TouchButton>
  );

  const heroVal = () => Math.round(heroHp()?.value ?? HERO_TUNING.health);
  const heroMax = () => Math.max(1, Math.round(heroHp()?.max ?? HERO_TUNING.health));
  const heroLow = () => heroVal() <= HERO_TUNING.health * 0.25;

  const staminaVal = () => Math.round(stamina()?.value ?? HERO_TUNING.stamina);

  const foeVal = () => Math.round(foeHp()?.value ?? 0);
  const foeMax = () => Math.max(1, Math.round(foeHp()?.max ?? REVENANT.health));
  // Posture: what the blows have taken of its poise.
  const staggerPct = () => {
    const g = foeGuard();
    return g ? Math.max(0, Math.min(100, (1 - g.poise / Math.max(1, g.maxPoise)) * 100)) : 0;
  };

  const foePhaseLabel = () => {
    const phase = foe()?.phase ?? "dormant";
    if (phase === "strike" || phase === "hurl") return t("arena.phase.telegraph");
    if (phase === "stagger") return t("arena.phase.stagger");
    if (phase === "roar") return t("arena.phase.roar");
    if (phase === "search") return t("arena.phase.search");
    return t("arena.phase.engage");
  };

  return (
    <SafeFrame class="pointer-events-none">
      <DamageNumbers target={target()} value={foeHp()?.value} offset={[0, 2.55, 0]}
        emphasize={(amount) => amount >= 25 || (hero()?.combo ?? 0) >= 3}
        class="font-display" emphasisClass="text-amber-300" />

      {/* The wake marker precedes the end of the final line. Leave that line alone. */}
      <Subtitles
        captions={captions()}
        textClass="font-serif text-lg text-stone-50 text-shadow-lg"
        speakerClass="font-title text-xs tracking-widest uppercase text-amber-200 text-shadow-md"
      />
      <Show when={intro()?.done && !captions()?.length}>
        <View class="absolute inset-x-0 top-0 h-24 bg-gradient-to-b from-black/80 to-transparent" />
        <View class="absolute inset-x-0 bottom-0 h-28 bg-gradient-to-t from-black/85 to-transparent" />
        <Show when={!narrow()}>
          <Text class="absolute top-5 start-5 font-title tracking-widest uppercase text-xs text-amber-200 text-shadow-md">{t("arena.title")}</Text>
        </Show>
        <Show when={foeVal() > 0 && foe() && !foe()?.dead && foe()?.phase !== "dormant"}>
          <Show when={sighted()?.foeVisible && foe()?.phase !== "roar"}>
            <WorldAnchor target={target()} offset={[0, 2.55, 0]} declutter="hide" class="size-2 -translate-x-1/2 -translate-y-1/2">
              <View class="size-2 rotate-45 border border-amber-100 bg-red-600 shadow-plate" />
            </WorldAnchor>
          </Show>
          <BossBar
            class={`absolute top-4 self-center w-pane-md max-w-[52%] transition duration-300 ${sighted()?.foeVisible ? "opacity-100" : "opacity-55"}`}
            name={t("arena.foe.name")}
            phase={foePhaseLabel()}
            portrait="base/ui/revenant-portrait"
            nameClass="font-title tracking-widest uppercase text-stone-50"
            phaseClass="font-title uppercase tracking-wider text-amber-200"
            value={foeVal()}
            max={foeMax()}
            segments={4}
            trail
            trackClass="w-full h-3 rounded-xs bg-[#140b0b]/90 border border-amber-200/30 surface-brackets shadow-panel"
            fillClass="rounded-xs bg-gradient-to-r from-[#731414] via-[#b82522] to-[#e04c38]"
            trailClass="bg-amber-200/75"
            secondary={{
              value: staggerPct(),
              label: t("arena.posture"),
              trackClass: "rounded-xs bg-[#14100c]/85 border-amber-200/18",
              fillClass: "rounded-xs bg-gradient-to-r from-amber-600 to-amber-300",
            }}
          />
        </Show>

        {/* Bottom-start Hero Portrait & Vitals */}
        <StatusGrid
          compact
          class={touch() ? "absolute bottom-56 start-4" : "absolute bottom-24 start-6"}
          cellClass="size-7 rounded-xs"
          effects={(effects() ?? []).map((effect) => ({
            ...effect,
            name: t(`arena.status.${effect.kind}`),
            harmful: effect.kind === "burning" || effect.kind === "rattled",
            icon: STATUS_ICONS[effect.kind] ?? "base/ui/knight-portrait",
          }))}
        />
        <View class={`absolute flex-row items-center gap-x-3 ${touch() ? "bottom-44 start-4 w-52" : "bottom-5 start-5 w-pane-xs max-w-[29%]"}`}>
          <Show when={!touch() || !narrow()}>
            <Image src="base/ui/knight-portrait" class="size-12 rounded-xs border border-amber-300/45 object-cover flex-none shadow-plate" />
          </Show>
          <View class="flex-1 min-w-0 flex-col gap-y-1.5">
            <View class="flex-row items-center justify-between gap-x-2">
              <Text class="font-title text-xs tracking-[0.16em] uppercase text-amber-200/95 text-shadow-sm">{t("arena.health")}</Text>
              <Show
                when={hero()?.guarding ?? false}
                fallback={
                  <Text class={`font-mono text-xs font-semibold tabular-nums ${heroLow() ? "text-red-400" : "text-stone-100"}`}>{`${heroVal()} / ${heroMax()}`}</Text>
                }
              >
                <View class="px-1.5 py-0.5 rounded-xs bg-amber-500/25 border border-amber-300/60">
                  <Text class="font-title text-[10px] tracking-widest uppercase text-amber-200 text-trim">{t("arena.parry")}</Text>
                </View>
              </Show>
            </View>

            {/* Hero HP */}
            <Progress
              value={heroVal()}
              max={heroMax()}
              trail
              critical={25}
              size="md"
              label={t("arena.health")}
              class="w-full h-2.5 rounded-xs bg-[#1b0e0e]/92 border border-white/15"
              fillClass="rounded-xs bg-gradient-to-r from-[#731414] via-[#b82522] to-[#e04c38]"
              trailClass="bg-amber-200/70"
            />

            {/* Hero Stamina */}
            <Progress
              value={staminaVal()}
              max={HERO_TUNING.stamina}
              size="sm"
              label={t("arena.stamina")}
              class="w-full h-1.5 rounded-xs bg-[#0e1510]/92 border border-white/12"
              fillClass="rounded-xs bg-gradient-to-r from-emerald-700 to-emerald-400"
            />
            <Show when={hero()?.guarding}>
              <Progress value={guard()?.poise ?? 0} max={guard()?.maxPoise} size="sm" tone="info" trail label={t("arena.guard")} trackClass="rounded-xs" />
            </Show>
          </View>
        </View>

        {/* Bottom-end Forged Iron Skill Sockets & Unified InputGlyphs */}
        <Show when={!touch()}>
        <View class="absolute bottom-6 end-6 flex-row items-end gap-x-2.5">
          {ACTION_SLOTS.map((slot, i) => (
            <AbilitySlot {...(slots()?.[i] ?? {})} action={slot.action} icon={slot.icon} name={t(slot.labelKey)} compact slotClass="rounded-xs border-amber-300/40" />
          ))}
        </View>

        {/* The four signs, bottom centre */}
        <View class="absolute bottom-6 inset-x-0 flex-row items-end justify-center gap-x-2.5">
          {SIGN_SLOTS.map((slot, i) => (
            <AbilitySlot {...(signs()?.[i] ?? {})} action={slot.action} icon={slot.icon} name={t(slot.labelKey)} compact slotClass="rounded-full border-violet-300/40" />
          ))}
        </View>

        {/* The flask's draughts and the knives in hand */}
        <View class="absolute bottom-24 end-6 flex-row items-center gap-x-4">
          {(
            [
              ["flask", "arena.flask", flask],
              ["throw", "arena.knives", knives],
            ] as const
          ).map(([action, label, ability]) => (
            <View class="flex-row items-center gap-x-1.5">
              <InputGlyph action={action} shortcut size="sm" />
              <Text class="font-sans text-[10px] font-semibold tracking-wider uppercase text-stone-100/90">{t(label)}</Text>
              <Text class="font-mono text-sm font-bold text-amber-200 tabular-nums">{`${ability()?.charges ?? 0}`}</Text>
            </View>
          ))}
        </View>
        </Show>
      </Show>

      {/* A held skip finger must not land on a newly mounted combat button. */}
      <Show when={touch() && !intro()?.done}>
        <TouchButton action="skip" label={t("arena.hint.skip")} class="absolute start-4 top-4" />
      </Show>
      <Show when={intro()?.done && !arena()?.defeat && !arena()?.victory}>
        <TouchLayout move="rig.move" look="rig.look">
          <View class="flex-row gap-x-2">
            <TouchButton action="kindle" label={t("arena.hint.kindle")} />
            {SIGN_SLOTS.map((slot, i) => (
              <TouchButton action={slot.action} label={t(slot.labelKey)}>
                <AbilitySlot {...(signs()?.[i] ?? {})} action="" compact icon={slot.icon} name={t(slot.labelKey)} slotClass="rounded-full" />
              </TouchButton>
            ))}
            <TouchButton action="lock" label={t("arena.hint.lock")} />
          </View>
          <View class="flex-row gap-x-2">
            <TouchButton action="flask" label={`${t("arena.flask")} ${flask()?.charges ?? 0}`} />
            <TouchButton action="throw" label={`${t("arena.knives")} ${knives()?.charges ?? 0}`} />
            {touchSkill(ACTION_SLOTS[3], 3)}
          </View>
          <View class="flex-row gap-x-2">
            {ACTION_SLOTS.slice(0, 3).map(touchSkill)}
          </View>
        </TouchLayout>
      </Show>

      {/* Gate-open objective cue while the player walks through the raised portcullis */}
      <Show when={(arena()?.victory ?? false) && victory()?.stage === 2}>
        <View class="absolute top-6 self-center px-4 py-1.5 rounded-xs bg-[#120d0a]/85 border border-amber-300/45 shadow-plate">
          <Text class="font-title text-xs tracking-[0.22em] uppercase text-amber-200 text-shadow-sm">{t("arena.gate.prompt")}</Text>
        </View>
      </Show>

      {/* Slice-complete summary once the knight crosses into the inner causeway */}
      <Show when={victory()?.stage === 3}>
        <View class="absolute inset-0 items-center justify-center bg-black/50 backdrop-blur-sm pointer-events-auto">
          <View class="w-pane-sm max-w-[90%] flex-col items-center gap-y-3 corner-cut backdrop-blur-md bg-[#120d0a]/94 border border-amber-300/35 border-y-2 border-y-amber-400/65 surface-brushed surface-filigree surface-rim px-8 py-6 shadow-float">
            <Text class="font-title text-2xl tracking-[0.2em] uppercase text-amber-200 text-shadow-md text-center">{t("arena.complete")}</Text>
            <Text class="font-serif text-sm italic text-stone-300/90 text-center">{t("arena.complete.sub")}</Text>
            <View class="w-full pt-2 flex-row items-center justify-between border-t border-amber-200/18">
              <Text class="font-sans text-xs uppercase tracking-wider text-stone-400">{t("arena.achievements")}</Text>
              <Text class="font-mono text-sm font-semibold text-amber-200 tabular-nums">{`${victory()?.achievements ?? 0} / 2`}</Text>
            </View>
            <Show when={best() > 0}>
              <Text class="font-mono text-xs text-amber-200/90 tabular-nums">{t("arena.best", { time: (best() / 60).toFixed(2) })}</Text>
            </Show>
            <Show when={props.onAgain !== undefined}>
              <Pressable id="again" label={t("arena.again")} autofocus onPress={props.onAgain}
                class="mt-2 w-48 h-11 items-center justify-center border-y border-amber-200/25 bg-[#841e14]/85 focus:bg-[#a72e17] hover:bg-[#a72e17] active:bg-[#57110c] focus:border-amber-300 hover:border-amber-300 surface-brushed">
                <Text class="font-title text-sm tracking-[0.2em] uppercase text-amber-100 text-shadow-md">{t("arena.again")}</Text>
              </Pressable>
            </Show>
          </View>
        </View>
      </Show>

      {/* Victory / Defeat centered banner, lifted once the gate opens */}
      <Show when={(arena()?.victory && (victory()?.stage ?? 0) < 2) || arena()?.defeat}>
        <View class="absolute inset-0 items-center justify-center bg-black/55 backdrop-blur-sm starting:opacity-0 transition duration-200">
          <View class="w-pane-sm max-w-[90%] flex-col items-center gap-y-3 corner-cut backdrop-blur-md bg-[#120d0a]/94 border border-amber-300/35 border-y-2 border-y-amber-400/65 surface-brushed surface-filigree surface-rim px-8 py-6 shadow-float starting:scale-95 transition duration-200 ease-out">
            <Text class="font-title text-3xl tracking-[0.22em] uppercase text-amber-200 text-shadow-md">{arena()?.victory ? t("arena.victory") : t("arena.defeat")}</Text>
            <Text class="font-serif text-sm italic text-stone-300/90 text-center">{arena()?.victory ? t("arena.victory.sub") : t("arena.defeat.sub")}</Text>
            <View class="w-full pt-2 flex-row items-center justify-between border-t border-amber-200/18">
              <Text class="font-sans text-xs uppercase tracking-wider text-stone-400">{t("arena.health")}</Text>
              <Text class="font-mono text-sm font-semibold text-stone-100 tabular-nums">{`${heroVal()} / ${heroMax()}`}</Text>
            </View>
            <Show when={(arena()?.victory ?? false) && best() > 0}>
              <Text class="font-mono text-xs text-amber-200/90 tabular-nums">{t("arena.best", { time: (best() / 60).toFixed(2) })}</Text>
            </Show>
            <Show when={arena()?.defeat ?? false}>
              <Show when={!touch()} fallback={<TouchButton action="retry" label={t("arena.retry")} class="w-32" />}>
                <View class="flex-row items-center gap-x-2">
                  <InputGlyph action="retry" size="sm" />
                  <Text class="font-sans text-xs uppercase tracking-wider text-amber-200">{t("arena.retry")}</Text>
                </View>
              </Show>
            </Show>
          </View>
        </View>
      </Show>
      <View class={narrow() ? "absolute top-3 end-3 flex-col-reverse items-end gap-y-2" : "absolute top-6 end-6 flex-row items-start gap-x-3"}>
        <Show when={intro()?.done && !captions()?.length && (hero()?.combo ?? 0) > 0}>
          <View cue="pop" cueKey={hero()?.combo ?? 0} class="flex-col items-end">
            <Text class="font-title text-[10px] tracking-[0.22em] uppercase text-amber-300/90 text-shadow-sm">{t("arena.combo")}</Text>
            <Text class="font-display text-3xl font-bold leading-none text-amber-200 tabular-nums text-shadow-md">{`${hero()?.combo ?? 0}×`}</Text>
          </View>
        </Show>
        <TouchPause label={t("shell.pause")} />
      </View>
    </SafeFrame>
  );
}
