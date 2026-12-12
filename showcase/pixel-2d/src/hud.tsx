import { og } from "@origingame/engine";
import { Image, Show, Text, View, t, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { BossBar, IconMeter, InputGlyph, Progress, SafeFrame, TouchPause, VirtualJoystick } from "@origingame/engine/ui/controls";
import { Guardian, STATE } from "./arena.ts";
import { Embers } from "./pickups.ts";

/**
 * The runner's HUD in crisp pixel panels: its portrait, hearts (its og.Health)
 * and dash charge (its dash og.Ability), the embers gathered, the guardian,
 * the use prompt while it focuses the lever, and the touch stick and buttons.
 */
export function PlatformerHud() {
  const health = useRecord("hero", og.Health);
  const dash = useRecord("0/dash", og.Ability);
  const focus = useRecord("hero", og.Interactor);
  const guardian = useResource(Guardian);
  const boss = useRecord("guardian", og.Health);
  const embers = useResource(Embers);
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const dashReady = () => (dash()?.charges ?? 1) > 0;
  const charge = () => dashReady() ? 1 : (dash()?.rechargedTicks ?? 0) / Math.max(1, dash()?.rechargeTicks ?? 1);

  return (
    <SafeFrame class="pointer-events-none pixelated">
      <View class="absolute inset-0">
        <View class="absolute top-3 start-3 flex-row items-center gap-x-2 bg-[#140e22]/90 p-1.5">
          <View class="size-10 bg-[#221938] border-2 border-t-[#ffe29a] border-l-[#ffe29a] border-b-[#8a4d16] border-r-[#8a4d16] overflow-hidden flex-none">
            <Image src="base/ui/hero-portrait" class="w-full h-full object-cover pixelated" />
          </View>

          <View class="flex-col items-start gap-y-0.5">
            <IconMeter icon="base/ui/icon-heart" label={t("cavern.health")} value={health()?.value ?? 0} max={health()?.max ?? 0} iconClass="pixelated" />
            <View class="flex-row items-center gap-x-1">
              <Image src="base/ui/icon-dash" class="size-4 object-contain pixelated" />
              <Text class={`text-sm uppercase ${dashReady() ? "text-[#86efac]" : "text-[#d2c8e8]"}`}>
                {dashReady() ? t("cavern.dash.ready") : t("cavern.dash.cooling")}
              </Text>
            </View>
            <Progress class="w-28" size="sm" segments={8} value={charge()} max={1} trackClass="bg-[#514763]" fillClass={dashReady() ? "bg-[#86efac]" : "bg-[#83caff]"} />
          </View>
        </View>

        {/* Top-end: Ember Shard Counter */}
        <View cue="pop" cueKey={embers()?.taken ?? 0} label={t("cavern.shards")} class="absolute top-3 end-3 flex-row items-center gap-x-1 bg-[#140e22]/85 px-1.5 py-1">
          <Image src="base/ui/icon-shard" class="w-6 h-6 object-contain pixelated" />
          <Text class="text-base font-bold text-[#ffd26a] tabular-nums">{`${embers()?.taken ?? 0} / ${embers()?.total ?? 0}`}</Text>
        </View>

        <Show when={guardian()?.state === STATE.idle || guardian()?.state === STATE.slam}>
          <BossBar
            class={`absolute self-center w-52 max-w-[80%] ${viewport().width < 580 ? "bottom-2" : "top-3"}`}
            name={t("cavern.guardian")}
            phase={guardian()?.state === STATE.slam ? t("cavern.slam") : t("cavern.idle")}
            value={boss()?.value ?? 0}
            max={boss()?.max}
            segments={boss()?.max}
            trail
            nameClass="uppercase text-[#fff2d6]"
            phaseClass="uppercase text-[#ffd26a]"
            trackClass="rounded-none border-2 border-[#140e22] bg-[#241e33]"
            fillClass="rounded-none bg-[#ff624a]"
            trailClass="bg-[#ffd26a]"
          />
        </Show>

        <Show when={!touch() && (focus()?.focus ?? 0) !== 0}>
          <View class="absolute bottom-20 self-center flex-row items-center gap-x-1.5 bg-[#140e22]/95 border-2 border-[#ffe29a] corner-pixel rounded-xs px-2.5 py-1">
            <InputGlyph action="use" size="sm" variant="badge" capClass="font-sans rounded-none bg-[#23193b] border-[#8b7ab3] text-[#fff2d6]" />
            <Text class="text-[11px] uppercase tracking-wider text-[#ffd26a]">{t("cavern.hint.lever")}</Text>
          </View>
        </Show>
      </View>

      {/* Keep the three moves in place when the lever comes into reach. */}
      <Show when={touch()}>
        <TouchPause class="absolute top-14 end-3" label={t("shell.pause")} />
        <Show when={(focus()?.focus ?? 0) !== 0}>
          <VirtualJoystick id="touch-use" action="use" kind="button" size="sm" label={t("cavern.hint.lever")}
            class={viewport().width < 800 ? "absolute bottom-44 self-center" : "absolute bottom-16 self-center"} ringClass="border-[#ffe29a] bg-[#140e22]/90" />
        </Show>
        <View class="absolute bottom-6 start-6 pointer-events-auto">
          <VirtualJoystick id="stick" action="move" size="md" floating label={t("cavern.hint.run")} />
        </View>
        <View class="absolute bottom-16 end-6 flex-row gap-x-3 pointer-events-auto">
          <VirtualJoystick id="touch-slash" action="attack" kind="button" size="sm" label={t("cavern.hint.attack")} />
          <VirtualJoystick id="touch-dash" action="dash" kind="button" size="sm" label={t("cavern.hint.dash")} />
          <VirtualJoystick id="touch-jump" action="jump" kind="button" size="sm" label={t("cavern.hint.jump")} />
        </View>
      </Show>
    </SafeFrame>
  );
}
