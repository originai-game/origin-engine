import { og } from "@origingame/engine";
import { Show, Text, View, t, useRead, useResource, useViewport } from "@origingame/engine/ui";
import { Beat, InputGlyph, Plate, Timeline, TouchButton } from "@origingame/engine/ui/controls";
import { Horde } from "./horde.ts";
import { Siege, Stage, WAVE } from "./waves.ts";

function Again() {
  const touch = useRead((world) => og.input.device(world) === "touch");
  return (
    <Show when={!touch()} fallback={<TouchButton action="retry" label={t("siege.again")} class="w-64 h-14" />}>
      <View part="cue" class="flex-row items-center gap-x-3"><InputGlyph action="retry" /><Text part="cue-text" class="text-trim">{t("siege.again")}</Text></View>
    </Show>
  );
}

/** How the night ended: the bell still hanging over the last blow, or what was lost, with how many of the host fell, and the way back. */
export function Outcome() {
  const viewport = useViewport();
  const siege = useResource(Siege);
  const horde = useResource(Horde);
  const scale = () => Math.min(1, viewport().height / 780, viewport().width / 700);
  const held = () => siege()?.stage === Stage.Held;
  const broken = () => (horde()?.bell ?? 1) <= 0;
  const emblem = () => (held() ? "bell-whole" : broken() ? "bell-cracked" : "captain");
  const line = () => (held() ? "siege.held.sub" : broken() ? "siege.lost.bell" : "siege.lost.captain");
  return (
    <View part={held() ? "triumph" : "veil"} class="absolute inset-0 items-center justify-center">
      <Timeline name={held() ? "victory" : "defeat"} class="items-center gap-y-3">
        <Beat name="emblem"><Plate part={emblem()} height={190 * scale()} /></Beat>
        <Beat name="title" class="items-center">
          <Text part="outcome-title" role="heading" level={1} class="whitespace-nowrap">{t(held() ? "siege.held" : "siege.lost")}</Text>
          <View part="outcome-stroke" class="w-full h-3 mt-1" />
        </Beat>
        <Beat name="line"><Text part="outcome-line">{t(line())}</Text></Beat>
        <Beat name="count">{(share) => (
          <View class="flex-row items-center gap-x-3">
            <Plate part="host" height={56 * scale()} />
            <Text part="name">{t("siege.slain")}</Text>
            <Text part="outcome-value">{`${Math.round(share() * (horde()?.slain ?? 0))} / ${WAVE.total}`}</Text>
          </View>
        )}</Beat>
        <Beat name="orders" class="mt-3"><Again /></Beat>
      </Timeline>
    </View>
  );
}
