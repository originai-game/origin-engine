import { og } from "@origingame/engine";
import { Show, Text, View, t, useRead, useResource, useViewport } from "@origingame/engine/ui";
import { Beat, InputGlyph, Opening, Plate, Timeline, TouchButton } from "@origingame/engine/ui/controls";
import { Horde } from "./horde.ts";
import { Siege, Stage, WAVE } from "./waves.ts";

function Cloth(props: { scale: number; title: string }) {
  return (
    <Plate part="cloth" width={1000 * props.scale} style={{ marginBottom: `${-40 * props.scale}px` }}>
      <Opening name="title" class="place-items-center"><Text part="outcome-title" role="heading" level={1} class="text-trim whitespace-nowrap text-fit">{props.title}</Text></Opening>
    </Plate>
  );
}

function Again() {
  const touch = useRead((world) => og.input.device(world) === "touch");
  return (
    <Show when={!touch()} fallback={<TouchButton action="retry" label={t("siege.again")} class="w-64 h-14" />}>
      <View part="cue" class="flex-row items-center gap-x-3"><InputGlyph action="retry" /><Text part="cue-text" class="text-trim">{t("siege.again")}</Text></View>
    </Show>
  );
}

/** How the night ended: the wall held over the last blow, or lost, with how many fell, and the way back. */
export function Outcome() {
  const viewport = useViewport();
  const siege = useResource(Siege);
  const horde = useResource(Horde);
  const scale = () => Math.min(1, viewport().height / 780, viewport().width < 600 ? 0.62 : viewport().width / 1060);
  const held = () => siege()?.stage === Stage.Held;
  return (
    <Show when={held()} fallback={
      <View part="veil" class="absolute inset-0 items-center justify-center">
        <Timeline name="defeat" class="items-center gap-y-3">
          <Beat name="cloth"><Cloth scale={scale()} title={t("siege.lost")} /></Beat>
          <Beat name="line"><Text part="outcome-line">{t((horde()?.bell ?? 1) <= 0 ? "siege.lost.bell" : "siege.lost.captain")}</Text></Beat>
          <Beat name="plaque">{(share) => (
            <Plate part="plaque" width={Math.max(152, 270 * scale())}>
              <Opening name="label" class="place-items-center"><Text part="outcome-label" class="text-trim whitespace-nowrap text-fit">{t("siege.slain")}</Text></Opening>
              <Opening name="value" class="place-items-center"><Text part="outcome-value" class="text-trim whitespace-nowrap text-fit">{`${Math.round(share() * (horde()?.slain ?? 0))} / ${WAVE.total}`}</Text></Opening>
            </Plate>
          )}</Beat>
          <Beat name="orders"><Again /></Beat>
        </Timeline>
      </View>
    }>
      <Timeline name="victory" part="triumph" class="absolute inset-0 items-center justify-center">
        <Beat name="emblem" style={{ marginBottom: `${-34 * scale()}px` }}><Plate part="emblem" width={372 * scale()} /></Beat>
        <Beat name="cloth"><Cloth scale={scale()} title={t("siege.held")} /></Beat>
        <Beat name="line"><Text part="outcome-line">{t("siege.held.sub")}</Text></Beat>
        <Beat name="orders" class="mt-6"><Again /></Beat>
      </Timeline>
    </Show>
  );
}
