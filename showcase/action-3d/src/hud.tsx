import { og } from "@origingame/engine";
import { Show, Text, View, createEffect, createSignal, t, untrack, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { DamageNumbers, Hud, InputGlyph, MenuEntry, MenuList, Opening, Plate, Progress, StatusGrid, Subtitles, TouchButton, WorldAnchor, type HudAction } from "@origingame/engine/ui/controls";
import { Arena } from "./duel.ts";
import { HERO_TUNING, Hero } from "./hero.ts";
import { Intro } from "./intro.ts";
import { REVENANT, Revenant } from "./revenant.ts";
import { screens } from "./screens.ts";
import { Sighted } from "./sight.ts";
import { ICON } from "./skin.ts";
import { Ultimate } from "./ultimate.ts";
import { Victory, bestTicks } from "./victory.ts";

/** What the knight can do, the most used first: `ability` names the og.Ability a socket reads its cost and its waits from. */
const ACTIONS = [
  { action: "attack", icon: "base/ui/icon-slash", label: "arena.hint.attack", part: "move", size: 80 },
  { action: "dodge", icon: "base/ui/icon-dodge", label: "arena.hint.dodge", part: "move", size: 80, ability: "knight/dodge" },
  { action: "heavy", icon: "base/ui/icon-heavy", label: "arena.hint.heavy", part: "move", size: 80 },
  { action: "parry", icon: "base/ui/icon-parry", label: "arena.hint.parry", part: "move", size: 80, ability: "knight/parry" },
  { action: "flask", icon: ICON.flask, label: "arena.flask", row: 1, part: "item", size: 72, ability: "knight/flask" },
  { action: "throw", icon: ICON.knives, label: "arena.knives", row: 1, part: "item", size: 72, ability: "knight/knives" },
  { action: "igni", icon: "base/ui/icon-igni", label: "arena.sign.igni", at: "bottom", part: "sign", size: 88, ability: "knight/igni" },
  { action: "aard", icon: "base/ui/icon-aard", label: "arena.sign.aard", at: "bottom", part: "sign", size: 88, ability: "knight/aard" },
  { action: "quen", icon: "base/ui/icon-quen", label: "arena.sign.quen", at: "bottom", part: "sign", size: 88, ability: "knight/quen" },
  { action: "yrden", icon: "base/ui/icon-yrden", label: "arena.sign.yrden", at: "bottom", part: "sign", size: 88, ability: "knight/yrden" },
  { action: "ultimate", icon: ICON.ultimate, label: "arena.ultimate", at: "bottom", part: "ultimate", button: "ultimate", size: 124, ability: "knight/ultimate" },
  { action: "kindle", icon: ICON.kindle, label: "arena.hint.kindle", part: "sign", only: "touch" },
  { action: "lock", icon: ICON.lock, label: "arena.hint.lock", part: "sign", only: "touch" },
] as const satisfies readonly HudAction[];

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
  const arena = useResource(Arena);
  const captions = useRead((world) => og.timeline.captions(world));
  const sighted = useResource(Sighted);
  const victory = useResource(Victory);
  const ultimate = useResource(Ultimate);
  /** Cinderfall has the screen to itself. */
  const casting = () => (ultimate()?.cast ?? 0) !== 0;
  // Under 500 units tall (a phone on its side) the warden's lintel and the knight's medallion share the top edge.
  const short = () => viewport().height < 500;
  const bossWidth = () => Math.min(short() ? 340 : 536, viewport().width * (narrow() ? 0.94 : 0.5));
  const vitalsWidth = () => Math.min(touch() ? (short() ? 232 : 260) : 392, viewport().width * 0.62);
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

  /** The duel is on: no scene plays, and the opening has been seen or skipped. */
  const dueling = () => (intro()?.done ?? false) && !captions()?.length;
  const decided = () => (arena()?.victory || arena()?.defeat) ?? false;
  /** Its outcome is on the screen; between the two panels the knight walks out through the gate. */
  const told = () => decided() && victory()?.stage !== 2;

  return (
    <Hud stack={screens} hidden={!dueling() || told() || casting()} pause={t("shell.pause")} move="rig.move" look="rig.look" thumb={{ part: "sign" }}
      actions={() => ACTIONS.map((a) => ({ ...a, label: t(a.label) }))}
      top={() => (
        <Show when={foeVal() > 0 && foe() && !foe()?.dead && foe()?.phase !== "dormant"}>
          <Plate part="boss" width={bossWidth()} data-anchor-obstacle cue="recoil" cueKey={foeVal()} class={sighted()?.foeVisible ? "opacity-100" : "opacity-65"}>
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
      )}
      bottomStart={() => (
        <View class={touch() ? "flex-col" : "flex-col-reverse"}>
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
      )}
      topEnd={() => (
        <Show when={!decided() && (hero()?.combo ?? 0) > 0}>
          <Plate part="combo" width={96} cue="stamp" cueKey={hero()?.combo ?? 0}>
            <Opening name="count" class="place-items-center"><Text part="combo-count" class="text-trim">{`${hero()?.combo ?? 0}×`}</Text></Opening>
            <Opening name="word" class="place-items-center"><Text part="combo-word" class="text-trim">{t("arena.combo")}</Text></Opening>
          </Plate>
        </Show>
      )}
    >
      <DamageNumbers target={target()} value={foeHp()?.value} offset={[0, 2.55, 0]}
        emphasize={(amount) => amount >= 25 || (hero()?.combo ?? 0) >= 3} />

      {/* The wake marker precedes the end of the final line. Leave that line alone. */}
      <Subtitles captions={captions()} />
      <Show when={dueling() && !told()}>
        <View part="scene-top" class="absolute inset-x-0 top-0 h-32" />
        <View part="scene-bottom" class="absolute inset-x-0 bottom-0 h-44" />
        <Show when={heroLow()}>
          <View part="dying" class="absolute inset-0" />
        </Show>
        <Show when={!casting() && foeVal() > 0 && foe() && !foe()?.dead && sighted()?.foeVisible && foe()?.phase !== "dormant" && foe()?.phase !== "roar"}>
          <WorldAnchor target={target()} offset={[0, 2.55, 0]} declutter="hide" class="size-2 -translate-x-1/2 -translate-y-1/2">
            <View part="foe-mark" class="size-full" />
          </WorldAnchor>
        </Show>
      </Show>

      {/* A held skip finger must not land on a newly mounted combat button. */}
      <Show when={touch() && !intro()?.done}>
        <TouchButton action="skip" label={t("arena.hint.skip")} class="absolute start-4 top-4 w-40 h-14" />
      </Show>
      {/* Gate-open objective cue while the player walks through the raised portcullis */}
      <Show when={(arena()?.victory ?? false) && victory()?.stage === 2}>
        <View part="cue" class="absolute top-6 self-center">
          <Text part="cue-text" class="text-trim">{t("arena.gate.prompt")}</Text>
        </View>
      </Show>

      <Show when={told()}><Outcome onAgain={props.onAgain} /></Show>
    </Hud>
  );
}

/** How the duel ended: the slice's summary once the knight is through the gate, before it the victory or the defeat. */
function Outcome(props: { onAgain?: (() => void) | undefined }) {
  const touch = useRead((world) => og.input.device(world) === "touch");
  const arena = useResource(Arena);
  const victory = useResource(Victory);
  const best = useRead(bestTicks);
  const hp = useRecord("knight", og.Health);
  return (
    <Show when={victory()?.stage === 3} fallback={
      <View part="veil" class="absolute inset-0 items-center justify-center">
        <View part="outcome" class="w-pane-sm max-w-[90%] flex-col items-center gap-y-3">
          <Text part="outcome-title" class="text-3xl text-center">{arena()?.victory ? t("arena.victory") : t("arena.defeat")}</Text>
          <Text part="outcome-line" class="text-center">{arena()?.victory ? t("arena.victory.sub") : t("arena.defeat.sub")}</Text>
          <View part="outcome-row" class="w-full flex-row items-center justify-between">
            <Text part="outcome-label">{t("arena.health")}</Text>
            <Text part="outcome-value">{`${Math.round(hp()?.value ?? 0)} / ${Math.round(hp()?.max ?? 1)}`}</Text>
          </View>
          <Show when={(arena()?.victory ?? false) && best() > 0}>
            <Text part="outcome-best">{t("arena.best", { time: (best() / 60).toFixed(2) })}</Text>
          </Show>
          <Show when={arena()?.defeat ?? false}>
            <Show when={!touch()} fallback={<TouchButton action="retry" label={t("arena.retry")} class="w-64 h-14" />}>
              <View class="flex-row items-center gap-x-2">
                <InputGlyph action="retry" size="sm" />
                <Text part="hint">{t("arena.retry")}</Text>
              </View>
            </Show>
          </Show>
        </View>
      </View>
    }>
      <View part="veil" class="absolute inset-0 items-center justify-center pointer-events-auto">
        <View part="outcome" class="w-pane-sm max-w-[90%] flex-col items-center gap-y-3">
          <Text part="outcome-title" class="text-2xl text-center">{t("arena.complete")}</Text>
          <Text part="outcome-line" class="text-center">{t("arena.complete.sub")}</Text>
          <View part="outcome-row" class="w-full flex-row items-center justify-between">
            <Text part="outcome-label">{t("arena.achievements")}</Text>
            <Text part="outcome-value">{`${victory()?.achievements ?? 0} / 2`}</Text>
          </View>
          <Show when={best() > 0}>
            <Text part="outcome-best">{t("arena.best", { time: (best() / 60).toFixed(2) })}</Text>
          </Show>
          <Show when={props.onAgain !== undefined}>
            <MenuList part="order" class="mt-2 w-72 pointer-events-auto">
              <MenuEntry id="again" label={t("arena.again")} autofocus onPress={props.onAgain} />
            </MenuList>
          </Show>
        </View>
      </View>
    </Show>
  );
}
