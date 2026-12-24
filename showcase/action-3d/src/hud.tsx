import { og } from "@origingame/engine";
import { For, Show, Text, View, createEffect, createSignal, t, untrack, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { AbilitySlot, DamageNumbers, InputGlyph, Opening, Plate, Pressable, Progress, SafeFrame, StatusGrid, Subtitles, TouchButton, TouchLayout, TouchPause, WorldAnchor } from "@origingame/engine/ui/controls";
import { Arena } from "./duel.ts";
import { HERO_TUNING, Hero } from "./hero.ts";
import { Intro } from "./intro.ts";
import { REVENANT, Revenant } from "./revenant.ts";
import { Sighted } from "./sight.ts";
import { ICON } from "./skin.ts";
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
  // What is left of the draughts and the knives: charges that no wait brings back.
  const pack = useRead((world) =>
    ["knight/flask", "knight/knives"].map((name) => {
      const ability = world.find(name);
      return ability === null ? null : og.abilities.view(world, ability);
    }),
  );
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
  // Under 500 units tall (a phone on its side) the warden's lintel and the knight's medallion share the top edge.
  const short = () => viewport().height < 500;
  const bossWidth = () => Math.min(short() ? 340 : 536, viewport().width * (narrow() ? 0.94 : 0.5));
  const vitalsWidth = () => Math.min(touch() ? (short() ? 232 : 260) : 392, viewport().width * 0.62);
  // Six thumbs across have to fit a phone held upright.
  const thumbRow = () => `flex-row ${narrow() ? "gap-x-1.5" : "gap-x-3.5"}`;
  const thumb = (part: "sign" | "item", action: string, label: string, icon: string, of?: ReturnType<typeof og.abilities.view> | null) => (
    <TouchButton action={action} label={label}>
      <AbilitySlot part={part} size={narrow() ? 64 : 78} {...of} icon={icon} name={label} />
    </TouchButton>
  );

  const heroVal = () => Math.round(heroHp()?.value ?? HERO_TUNING.health);
  const heroMax = () => Math.max(1, Math.round(heroHp()?.max ?? HERO_TUNING.health));
  const heroLow = () => heroVal() > 0 && heroVal() <= HERO_TUNING.health * 0.25;

  const staminaVal = () => Math.round(stamina()?.value ?? HERO_TUNING.stamina);

  const foeVal = () => Math.round(foeHp()?.value ?? 0);
  const foeMax = () => Math.max(1, Math.round(foeHp()?.max ?? REVENANT.health));
  // Posture: what the blows have taken of its poise.
  const staggerPct = () => {
    const g = foeGuard();
    return g ? Math.max(0, Math.min(100, (1 - g.poise / Math.max(1, g.maxPoise)) * 100)) : 0;
  };

  // One more each time the knight loses blood: the medallion shakes on it.
  const hits = createSignal(0);
  let before = Infinity;
  createEffect(() => {
    const now = heroVal();
    if (now < before && before !== Infinity) hits.set(untrack(hits) + 1);
    before = now;
  });

  const foePhase = () => {
    const phase = foe()?.phase ?? "dormant";
    if (phase === "strike" || phase === "hurl") return t("arena.phase.telegraph");
    if (phase === "stagger") return t("arena.phase.stagger");
    if (phase === "roar") return t("arena.phase.roar");
    if (phase === "search") return t("arena.phase.search");
    return "";
  };

  return (
    <SafeFrame class="pointer-events-none">
      <DamageNumbers target={target()} value={foeHp()?.value} offset={[0, 2.55, 0]}
        emphasize={(amount) => amount >= 25 || (hero()?.combo ?? 0) >= 3} />

      {/* The wake marker precedes the end of the final line. Leave that line alone. */}
      <Subtitles captions={captions()} />
      <Show when={intro()?.done && !captions()?.length}>
        <View part="scene-top" class="absolute inset-x-0 top-0 h-32" />
        <View part="scene-bottom" class="absolute inset-x-0 bottom-0 h-44" />
        <Show when={heroLow()}>
          <View part="dying" class="absolute inset-0" />
        </Show>
        <Show when={foeVal() > 0 && foe() && !foe()?.dead && foe()?.phase !== "dormant"}>
          <Show when={sighted()?.foeVisible && foe()?.phase !== "roar"}>
            <WorldAnchor target={target()} offset={[0, 2.55, 0]} declutter="hide" class="size-2 -translate-x-1/2 -translate-y-1/2">
              <View class="size-2 rotate-45 border border-amber-100 bg-red-600 shadow-plate" />
            </WorldAnchor>
          </Show>
          <Plate part="boss" width={bossWidth()} data-anchor-obstacle cue="recoil" cueKey={foeVal()}
            class={`${narrow() ? "absolute top-16 self-center" : "absolute top-1 self-center"} ${sighted()?.foeVisible ? "opacity-100" : "opacity-65"}`}>
            <Opening name="health"><Progress part="blood" label={t("arena.foe.name")} value={foeVal()} max={foeMax()} segments={4} trail /></Opening>
            <Opening name="posture"><Progress part="posture" label={t("arena.posture")} value={staggerPct()} /></Opening>
            <Opening name="name" class="place-items-center">
              <Text part="boss-name" class={`text-trim text-fit whitespace-nowrap ${short() || narrow() ? "text-xs" : "text-base"}`}>{t("arena.foe.name")}</Text>
            </Opening>
            {/* What it is about to do; nothing while it only circles. */}
            <Opening name="phase" class="justify-items-center items-start">
              <Text part="phase" live="polite" class={`text-trim ${foePhase() === "" ? "opacity-0" : "opacity-100"}`}>{foePhase()}</Text>
            </Opening>
          </Plate>
        </Show>

        {/* The knight: his medallion, the blood and the breath he has left, and what is on him. */}
        <View class={`absolute flex-col ${touch() ? (narrow() ? "top-40 start-1" : "top-1 start-1") : "bottom-3 start-3 flex-col-reverse"}`}>
          <Plate part="vitals" width={vitalsWidth()} cue="shake" cueKey={hits()}>
            <Opening name="portrait"><Plate part="portrait" class="size-full" /></Opening>
            <Opening name="health"><Progress part="blood" label={t("arena.health")} value={heroVal()} max={heroMax()} trail /></Opening>
            <Opening name="health" class="items-center justify-items-end pe-2">
              <Text part="figure" class={`text-trim ${touch() ? "text-xs" : "text-sm"}`}>{`${heroVal()} / ${heroMax()}`}</Text>
            </Opening>
            <Opening name="stamina">
              <Show
                when={hero()?.guarding}
                fallback={<Progress part="breath" label={t("arena.stamina")} value={staminaVal()} max={HERO_TUNING.stamina} />}
              >
                <Progress part="posture" label={t("arena.guard")} value={guard()?.poise ?? 0} max={guard()?.maxPoise ?? 1} trail />
              </Show>
            </Opening>
          </Plate>
          <StatusGrid class="gap-x-1 ps-4" size={46}
            effects={(effects() ?? []).map(({ id, kind, remaining }) => ({ id, icon: STATUS_ICONS[kind] ?? ICON.portrait, name: t(`arena.status.${kind}`), stacks: Math.ceil(remaining) }))} />
        </View>

        <Show when={!touch()}>
          {/* The four signs, bottom centre */}
          <View part="cluster" class="absolute bottom-4 inset-x-0 flex-row items-end justify-center gap-x-1">
            {SIGN_SLOTS.map((slot, i) => (
              <AbilitySlot part="sign" size={88} {...signs()?.[i]} action={slot.action} icon={slot.icon} name={t(slot.labelKey)} />
            ))}
          </View>

          {/* The knight's moves, and over them the flask's draughts and the knives in hand */}
          <View part="cluster" class="absolute bottom-4 end-4 flex-col items-end gap-y-1">
            <View class="flex-row gap-x-2 pe-2">
              <AbilitySlot part="item" size={72} {...pack()?.[0]} action="flask" icon={ICON.flask} name={t("arena.flask")} />
              <AbilitySlot part="item" size={72} {...pack()?.[1]} action="throw" icon={ICON.knives} name={t("arena.knives")} />
            </View>
            <View class="flex-row items-end gap-x-1">
              {ACTION_SLOTS.map((slot, i) => (
                <AbilitySlot part="move" size={80} {...slots()?.[i]} action={slot.action} icon={slot.icon} name={t(slot.labelKey)} />
              ))}
            </View>
          </View>
        </Show>
      </Show>

      {/* A held skip finger must not land on a newly mounted combat button. */}
      <Show when={touch() && !intro()?.done}>
        <TouchButton action="skip" label={t("arena.hint.skip")} class="absolute start-4 top-4" />
      </Show>
      <Show when={intro()?.done && !arena()?.defeat && !arena()?.victory}>
        <TouchLayout move="rig.move" look="rig.look">
          <View class={thumbRow()}>
            {thumb("sign", "kindle", t("arena.hint.kindle"), ICON.kindle)}
            {SIGN_SLOTS.map((slot, i) => thumb("sign", slot.action, t(slot.labelKey), slot.icon, signs()?.[i]))}
            {thumb("sign", "lock", t("arena.hint.lock"), ICON.lock)}
          </View>
          <View class={thumbRow()}>
            {thumb("item", "flask", t("arena.flask"), ICON.flask, pack()?.[0])}
            {thumb("item", "throw", t("arena.knives"), ICON.knives, pack()?.[1])}
            {thumb("sign", "parry", t("arena.hint.parry"), ACTION_SLOTS[3].icon, slots()?.[3])}
          </View>
          <View class={thumbRow()}>
            {ACTION_SLOTS.slice(0, 3).map((slot, i) => thumb("sign", slot.action, t(slot.labelKey), slot.icon, slots()?.[i]))}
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
        <Show when={intro()?.done && !captions()?.length && !arena()?.victory && !arena()?.defeat && (hero()?.combo ?? 0) > 0}>
          <Plate part="combo" width={96} cue="stamp" cueKey={hero()?.combo ?? 0}>
            <Opening name="count" class="place-items-center"><Text part="combo-count" class="text-trim">{`${hero()?.combo ?? 0}×`}</Text></Opening>
            <Opening name="word" class="place-items-center"><Text part="combo-word" class="text-trim">{t("arena.combo")}</Text></Opening>
          </Plate>
        </Show>
        <TouchPause label={t("shell.pause")} />
      </View>
    </SafeFrame>
  );
}
