import { og } from "@origingame/engine";
import { Show, Text, View, formatDuration, t, useRead, useRecord, useResource, useViewport, type UiChild } from "@origingame/engine/ui";
import { Beat, InputGlyph, MenuEntry, MenuList, Opening, Plate, Timeline, TouchButton } from "@origingame/engine/ui/controls";
import { Arena } from "./duel.ts";
import { Victory, bestTicks } from "./victory.ts";

/** One figure of the reckoning on its plaque. */
function Plaque(props: { width: number; label: string; value: string; children?: UiChild }) {
  return (
    <Plate part="plaque" width={props.width}>
      <Opening name="label" class="place-items-center"><Text part="outcome-label" class="text-trim whitespace-nowrap text-fit">{props.label}</Text></Opening>
      <Opening name="value" class="place-items-center"><Text part="outcome-value" class="text-trim whitespace-nowrap text-fit">{props.value}</Text></Opening>
      {props.children}
    </Plate>
  );
}

/** Its pieces shrink together on a small screen; on a narrow one the banner's ends run off the sides. */
function useScale() {
  const viewport = useViewport();
  return () => Math.min(1, viewport().height / 780, viewport().width < 600 ? 0.62 : viewport().width / 1060);
}

const plaqueWidth = (scale: number) => Math.max(152, 236 * scale);

/** The warden's crown, broken over his swords. */
function Emblem(props: { scale: number }) {
  return <Beat name="emblem" style={{ marginBottom: `${-34 * props.scale}px` }}><Plate part="emblem" width={372 * props.scale} /></Beat>;
}

/** What the end is called, on his banner; what comes after it hangs between the two tails. */
function Cloth(props: { scale: number; title: string }) {
  return (
    <Plate part="cloth" width={1000 * props.scale} style={{ marginBottom: `${-40 * props.scale}px` }}>
      <Opening name="title" class="place-items-center"><Text part="outcome-title" role="heading" level={1} class="text-trim whitespace-nowrap text-fit">{props.title}</Text></Opening>
    </Plate>
  );
}

/** How the duel ended: the victory over the killing blow, or the defeat and the way back. */
export function Outcome() {
  const touch = useRead((world) => og.input.device(world) === "touch");
  const arena = useResource(Arena);
  const foe = useRecord("revenant-0", og.Health);
  const scale = useScale();
  return (
    <Show when={arena()?.victory} fallback={
      <View part="veil" class="absolute inset-0 items-center justify-center">
        <Timeline name="defeat" class="items-center gap-y-3">
          <Beat name="cloth"><Cloth scale={scale()} title={t("arena.defeat")} /></Beat>
          <Beat name="line"><Text part="outcome-line">{t("arena.defeat.sub")}</Text></Beat>
          <Beat name="plaque">{(share) => <Plaque width={plaqueWidth(scale()) * 1.15} label={t("arena.foe.name")} value={`${Math.round(share() * (foe()?.value ?? 0))} / ${Math.round(foe()?.max ?? 1)}`} />}</Beat>
          <Beat name="orders">
            <Show when={!touch()} fallback={<TouchButton action="retry" label={t("arena.retry")} class="w-64 h-14" />}>
              <View part="cue" class="flex-row items-center gap-x-3">
                <InputGlyph action="retry" />
                <Text part="cue-text" class="text-trim">{t("arena.retry")}</Text>
              </View>
            </Show>
          </Beat>
        </Timeline>
      </View>
    }>
      <Timeline name="victory" part="triumph" class="absolute inset-0 items-center justify-center">
        <Emblem scale={scale()} />
        <Beat name="cloth"><Cloth scale={scale()} title={t("arena.victory")} /></Beat>
        <Beat name="line"><Text part="outcome-line">{t("arena.victory.sub")}</Text></Beat>
      </Timeline>
    </Show>
  );
}

/** Past the gate: the duel told a figure at a time, a seal on a record, and the order to fight again. */
export function Reckoning(props: { onAgain: () => void }) {
  const victory = useResource(Victory);
  const saved = useRead(bestTicks);
  const best = () => saved() ?? 0;
  const hp = useRecord("knight", og.Health);
  const viewport = useViewport();
  const scale = useScale();
  const ticks = () => victory()?.duelTicks ?? 0;
  return (
    <Timeline name="reckoning" skip={t("arena.hint.skip")} class="size-full items-center justify-center">
      <Show when={viewport().height >= 500}><Emblem scale={scale()} /></Show>
      <Beat name="cloth"><Cloth scale={scale()} title={t("arena.complete")} /></Beat>
      <Beat name="line"><Text part="outcome-line" class="whitespace-nowrap">{t("arena.complete.sub")}</Text></Beat>
      <View class="mt-4 flex-row flex-wrap justify-center gap-x-5 gap-y-2">
        <Beat name="plaque" index={0}>{(share) => (
          <Plaque width={plaqueWidth(scale())} label={t("arena.time")} value={formatDuration((share() * ticks()) / 60, "stopwatch")}>
            <Show when={best() > 0 && best() === ticks()}>
              <Opening name="seal"><Beat name="seal" class="size-full"><Plate part="seal" label={t("arena.record")} /></Beat></Opening>
            </Show>
          </Plaque>
        )}</Beat>
        <Beat name="plaque" index={1}>{(share) => <Plaque width={plaqueWidth(scale())} label={t("arena.health")} value={`${Math.round(share() * (hp()?.value ?? 0))} / ${Math.round(hp()?.max ?? 1)}`} />}</Beat>
        <Beat name="plaque" index={2}>{(share) => <Plaque width={plaqueWidth(scale())} label={t("arena.achievements")} value={`${Math.round(share() * (victory()?.achievements ?? 0))} / 2`} />}</Beat>
      </View>
      <Beat name="orders" class="mt-4 items-center gap-y-3">
        <Show when={best() > 0}><Text part="outcome-best" class="text-trim">{t("arena.best", { time: (best() / 60).toFixed(2) })}</Text></Show>
        <MenuList part="order" class="w-80">
          <MenuEntry id="again" label={t("arena.again")} autofocus onPress={props.onAgain} />
        </MenuList>
      </Beat>
    </Timeline>
  );
}
