import { og } from "@origingame/engine";
import { Show, Text, View, createEffect, createSignal, t, untrack, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { Hud, Opening, Plate, Progress, type HudAction } from "@origingame/engine/ui/controls";
import { CAPTAIN, Captain_ } from "./captain.ts";
import { BELL_HEALTH, Horde } from "./horde.ts";
import { Outcome } from "./outcome.tsx";
import { screens } from "./screens.ts";
import { ICON } from "./skin.ts";
import { Ultimate } from "./ultimate.ts";
import { GATE_HEALTH, Rampart } from "./walls.ts";
import { Siege, Stage, WAVE } from "./waves.ts";

/** What the captain can do, the most used first. */
const ACTIONS = [
  { action: "attack", icon: "base/ui/icon-slash", label: "siege.attack", part: "move", size: 80 },
  { action: "dodge", icon: "base/ui/icon-dodge", label: "siege.dodge", part: "move", size: 80, ability: "captain/dodge" },
  { action: "heavy", icon: "base/ui/icon-heavy", label: "siege.heavy", part: "move", size: 80 },
  { action: "parry", icon: "base/ui/icon-parry", label: "siege.parry", part: "move", size: 80, ability: "captain/parry" },
  { action: "barrage", icon: "base/ui/icon-igni", label: "siege.barrage", at: "bottom", part: "sign", size: 88, ability: "captain/barrage" },
  { action: "ultimate", icon: ICON.ultimate, label: "siege.ultimate", at: "bottom", part: "ultimate", button: "ultimate", size: 124, ability: "captain/ultimate" },
] as const satisfies readonly HudAction[];

/** How long a word across the field stays, in ticks. */
const WORD_TICKS = 200;

/** The siege's HUD: what stands between the horde and the city, how many are left, the captain, and what he can do. */
export function SiegeHud() {
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const short = () => viewport().height < 500;
  const hp = useRecord("captain", og.Health);
  const captain = useRecord("captain", Captain_);
  const guard = useRecord("captain", og.Guard);
  const stamina = useRecord("captain/stamina", og.Stat);
  const horde = useResource(Horde);
  const wall = useResource(Rampart);
  const siege = useResource(Siege);
  const ultimate = useResource(Ultimate);
  const casting = () => (ultimate()?.cast ?? 0) !== 0;
  const over = () => (siege()?.stage ?? 0) >= Stage.Held;
  const life = () => Math.round(hp()?.value ?? CAPTAIN.health);
  const open = () => (wall()?.gateDown ?? false) || (wall()?.open ?? 0) !== 0;
  const left = () => WAVE.total - (horde()?.slain ?? 0);

  // Each blow he takes shakes the medallion.
  const hits = createSignal(0);
  let before = Infinity;
  createEffect(() => {
    const now = life();
    if (now < before && before !== Infinity) hits.set(untrack(hits) + 1);
    before = now;
  });
  // A word across the field when the way in opens.
  const word = useRead((world) => {
    const r = world.resource(Rampart);
    const s = world.resource(Siege);
    if (!r.ok || !s.ok) return "";
    if (s.value.stage === Stage.Assault && world.tick - s.value.since < WORD_TICKS) return "siege.word.assault";
    return world.tick - r.value.fellAt < WORD_TICKS && r.value.fellAt > 0 ? (r.value.fellGate ? "siege.word.gate" : "siege.word.breach") : "";
  });

  return (
    <Hud stack={screens} hidden={over() || casting()} pause={t("shell.pause")} move="rig.move" look="rig.look" thumb={{ part: "sign" }}
      actions={() => ACTIONS.map((a) => ({ ...a, label: t(a.label) }))}
      top={() => (
        <Plate part="boss" width={Math.min(short() ? 340 : 536, viewport().width * 0.5)} data-anchor-obstacle>
          <Opening name="health">
            <Show when={open()} fallback={<Progress part="posture" label={t("siege.gate")} value={wall()?.gate ?? GATE_HEALTH} max={GATE_HEALTH} segments={4} trail />}>
              <Progress part="blood" label={t("siege.bell")} value={horde()?.bell ?? BELL_HEALTH} max={BELL_HEALTH} segments={4} trail />
            </Show>
          </Opening>
          <Opening name="posture"><Progress part="breath" label={t("siege.horde")} value={left()} max={WAVE.total} /></Opening>
          <Opening name="name" class="place-items-center">
            <Text part="boss-name" class={`text-trim text-fit whitespace-nowrap ${short() ? "text-xs" : "text-base"}`}>{open() ? t("siege.bell") : t("siege.gate")}</Text>
          </Opening>
          <Opening name="phase" class="justify-items-center items-start"><Text part="phase" class="text-trim">{t("siege.left", { count: left() })}</Text></Opening>
        </Plate>
      )}
      bottomStart={() => (
        <Plate part="vitals" width={Math.min(touch() ? (short() ? 232 : 260) : 392, viewport().width * 0.62)} cue="shake" cueKey={hits()}>
          <Opening name="portrait"><Plate part="portrait" class="size-full" /></Opening>
          <Opening name="health"><Progress part="blood" label={t("siege.health")} value={life()} max={CAPTAIN.health} trail /></Opening>
          <Opening name="health" class="items-center justify-items-end pe-2">
            <Text part="figure" class={`text-trim ${touch() ? "text-xs" : "text-sm"}`}>{`${life()} / ${CAPTAIN.health}`}</Text>
          </Opening>
          <Opening name="stamina">
            <Show when={captain()?.guarding} fallback={<Progress part="breath" label={t("siege.stamina")} value={stamina()?.value ?? CAPTAIN.stamina} max={CAPTAIN.stamina} />}>
              <Progress part="posture" label={t("siege.guard")} value={guard()?.poise ?? 0} max={guard()?.maxPoise ?? 1} trail />
            </Show>
          </Opening>
        </Plate>
      )}
      topEnd={() => (
        <Show when={(captain()?.streak ?? 0) > 1}>
          <Plate part="combo" width={96} cue="stamp" cueKey={captain()?.streak ?? 0}>
            <Opening name="count" class="place-items-center"><Text part="combo-count" class="text-trim">{`${captain()?.streak ?? 0}×`}</Text></Opening>
            <Opening name="word" class="place-items-center"><Text part="combo-word" class="text-trim">{t("siege.felled")}</Text></Opening>
          </Plate>
        </Show>
      )}
    >
      <Show when={!over()}>
        <View part="scene-top" class="absolute inset-x-0 top-0 h-32" />
        <View part="scene-bottom" class="absolute inset-x-0 bottom-0 h-44" />
        <Show when={life() > 0 && life() <= CAPTAIN.health * 0.25}><View part="dying" class="absolute inset-0" /></Show>
        <Show when={!casting() && word() !== ""}>
          <View part="cue" class="absolute top-[24%] self-center"><Text part="cue-text" live="polite" class="text-trim">{t(word() || "siege.word.assault")}</Text></View>
        </Show>
      </Show>
      <Show when={over()}><Outcome /></Show>
    </Hud>
  );
}
