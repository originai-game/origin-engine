import { og } from "@origingame/engine";
import { For, Show, Text, View, createEffect, createSignal, t, untrack, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { Hud, Plate, Progress, type HudAction } from "@origingame/engine/ui/controls";
import { Act, CAPTAIN, Captain_ } from "./captain.ts";
import { BELL_HEALTH, Horde } from "./horde.ts";
import { Outcome } from "./outcome.tsx";
import { screens } from "./screens.ts";
import { ICON } from "./skin.ts";
import { SHIELD, WEIGHT } from "../lib/moves.ts";
import { Tolls } from "./tolls.ts";
import { GATE_HEALTH, Rampart } from "./walls.ts";
import { WARLORD, Warlord } from "./warlord.ts";
import { Siege, Stage, WAVE } from "./waves.ts";

/** The captain's own moves, the most used first, and the last word he has. */
const ACTIONS = [
  { action: "shield", icon: ICON.shove, label: "siege.shield", part: "move", size: 88 },
  { action: "pitch", icon: ICON.pitch, label: "siege.pitch", part: "move", size: 84, ability: "captain/pitch" },
  { action: "dash", icon: ICON.dash, label: "siege.dash", part: "move", size: 84, ability: "captain/dash" },
  { action: "tolls", icon: ICON.tolls, label: "siege.tolls", part: "move", size: 108, ability: "captain/tolls" },
] as const satisfies readonly HudAction[];
/** What the city does at his word stands apart. */
const ORDERS = [
  { action: "volley", icon: ICON.volley, label: "siege.volley", at: "bottom", part: "move", size: 88, ability: "captain/volley" },
  { action: "barrage", icon: ICON.loaded, label: "siege.barrage", at: "bottom", part: "engine", size: 116, ability: "captain/barrage" },
  { action: "standard", icon: ICON.standard, label: "siege.standard", at: "bottom", part: "move", size: 88, ability: "captain/standard" },
] as const satisfies readonly HudAction[];

/** How long a word across the field stays, in ticks. */
const WORD_TICKS = 200;

/** The siege's HUD, a corner to each thing: what still stands before the city, who is left to beat, the captain, his moves; the Bellbreaker over the middle once he has come. */
export function SiegeHud() {
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const short = () => viewport().height < 500;
  const hp = useRecord("captain", og.Health);
  const captain = useRecord("captain", Captain_);
  const horde = useResource(Horde);
  const wall = useResource(Rampart);
  const siege = useResource(Siege);
  const tolls = useResource(Tolls);
  const setting = () => captain()?.act === Act.Set;
  const warlord = useRecord("warlord", Warlord);
  const duel = () => (warlord()?.came ?? 0) > 0;
  const casting = () => (tolls()?.called ?? 0) !== 0;
  const over = () => (siege()?.stage ?? 0) >= Stage.Held;
  const life = () => Math.round(hp()?.value ?? CAPTAIN.health);
  const open = () => (wall()?.gateDown ?? false) || (wall()?.open ?? 0) !== 0;
  const left = () => WAVE.total - (horde()?.slain ?? 0);
  const loaded = useRead((world) => { const a = world.get(world.find("captain/barrage")!, og.Ability); return a.ok && a.value.charges > 0; });
  /** What the host must still get through, 0 to 1. */
  const stands = () => open() ? (horde()?.bell ?? BELL_HEALTH) / BELL_HEALTH : (wall()?.gate ?? GATE_HEALTH) / GATE_HEALTH;
  const ward = () => open() ? (stands() > 0.5 ? "bell-whole" : "bell-cracked") : stands() > 0.66 ? "gate-whole" : stands() > 0.33 ? "gate-split" : "gate-broken";
  /** The night's three phases: at the gate, through the wall, and the Bellbreaker. */
  const phase = () => (duel() ? 2 : open() ? 1 : 0);
  const small = () => touch() || short();
  /** The moves are named, and as large as they were drawn, where the row has room for it beside the captain; a phone's are cut down. */
  const roomy = () => !small() && viewport().width >= 1150;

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
    const w = world.get(world.find("warlord")!, Warlord);
    if (w.ok && w.value.came > 0 && world.tick - w.value.came < WORD_TICKS) return "siege.word.warlord";
    if (s.value.stage === Stage.Assault && world.tick - s.value.since < WORD_TICKS) return "siege.word.assault";
    return world.tick - r.value.fellAt < WORD_TICKS && r.value.fellAt > 0 ? (r.value.fellGate ? "siege.word.gate" : "siege.word.breach") : "";
  });

  return (
    <>
    <Show when={!over() && life() > 0 && life() <= CAPTAIN.health * 0.25}><View part="dying" class="absolute inset-0" /></Show>
    <Hud stack={screens} hidden={over() || casting()} pause={t("shell.pause")} move="rig.move" look="rig.look" thumb={{ part: "thumb" }}
      actions={() => [...ACTIONS, ...ORDERS].map((a) => ({ ...a, size: roomy() ? a.size : Math.round(a.size * 0.56), showName: roomy(), icon: a.action === "shield" && setting() ? ICON.set : a.action === "barrage" && !loaded() ? ICON.spent : a.icon, label: t(a.label) }))}
      topStart={() => (
        <View class="flex-row items-center gap-x-2">
          <Plate part={ward()} height={small() ? 46 : 72} />
          <View class="flex-col gap-y-1.5">
            <Text part="name">{t(open() ? "siege.bell" : "siege.gate")}</Text>
            <Text part="figure">{t("siege.share", { percent: Math.ceil(stands() * 100) })}</Text>
            <View class="w-16 h-1.5"><Progress part="ember" label={t(open() ? "siege.bell" : "siege.gate")} value={stands()} max={1} trail /></View>
          </View>
        </View>
      )}
      top={() => (
        <Show when={duel()}>
          <View class="flex-col items-center gap-y-1.5">
            <Text part="boss-name">{t("siege.warlord")}</Text>
            <View class="h-2.5" style={{ width: `${Math.min(small() ? 260 : 400, viewport().width * 0.5)}px` }}><Progress part="blood" label={t("siege.warlord")} value={warlord()?.hp ?? 0} max={WARLORD.health} segments={2} trail /></View>
            <View class="h-1" style={{ width: `${Math.min(small() ? 130 : 200, viewport().width * 0.25)}px` }}><Progress part="ember" label={t("siege.poise")} value={warlord()?.poise ?? 0} max={WARLORD.poise} /></View>
          </View>
        </Show>
      )}
      topEnd={() => (
        <View class="flex-row items-center gap-x-2">
          <Plate part="host" height={small() ? 42 : 66} />
          <View class="flex-col gap-y-1.5">
            <Text part="name">{t("siege.horde")}</Text>
            <Text part="figure">{`${left()}`}</Text>
            <View role="img" label={t("siege.phase", { phase: phase() + 1 })} class="flex-row gap-x-1">
              <For each={[0, 1, 2]} key={(i) => i}>{(i) => <Plate part={i() < phase() ? "phase-past" : i() === phase() ? "phase-now" : "phase-next"} width={14} />}</For>
            </View>
          </View>
        </View>
      )}
      bottomStart={() => (
        <View class="flex-row items-center gap-x-1.5" cue="shake" cueKey={hits()}>
          <Plate part="captain" height={small() ? 38 : 52} />
          <View class={`flex-col gap-y-1 ${small() ? "w-32" : "w-52"}`}>
            <Text part="figure-small" class="self-end">{`${life()} / ${CAPTAIN.health}`}</Text>
            <View class="w-full h-2"><Progress part="blood" label={t("siege.health")} value={life()} max={CAPTAIN.health} trail /></View>
            <View class="w-5/6 h-1.5"><Progress part="shield" label={t("siege.shield")} value={captain()?.shield ?? SHIELD.full} max={SHIELD.full} trail /></View>
            <View class="w-5/6 h-2"><Show when={setting()}><Progress part="ember" label={t("siege.weight")} value={captain()?.weight ?? 0} max={WEIGHT.full} /></Show></View>
          </View>
        </View>
      )}
    >
      <Show when={!over()}>
        <Show when={!casting() && word() !== ""}>
          <View part="cue" class={`absolute ${viewport().width < 600 ? "top-[36%]" : "top-[24%]"} self-center`}><Text part="cue-text" live="polite" class="text-trim">{t(word() || "siege.word.assault")}</Text></View>
        </Show>
      </Show>
      <Show when={over()}><Outcome /></Show>
    </Hud>
    </>
  );
}
