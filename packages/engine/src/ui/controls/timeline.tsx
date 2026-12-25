import { og } from "@origingame/engine";
import { Effect, Show, View, beatCue, createContext, createEffect, createMemo, createSignal, provide, untrack, useClock, useContext, useSkinTimeline, useWorld, type HostProps, type SkinBeat, type UiChild } from "@origingame/engine/ui";

interface TimelineCtx {
  name: () => string;
  /** What the skin says of a beat. */
  beat: (name: string) => SkinBeat | undefined;
  /** Seconds since it began; Infinity once it has ended. */
  at: () => number;
  /** It ended before its time. */
  skipped: () => boolean;
  /** Keeps it going until `at` at least. */
  until: (at: number) => void;
}

const TimelineContext = createContext<TimelineCtx | null>(null);

export interface TimelineProps extends HostProps {
  /** The skin's timeline (`Skin.timelines`) that says when each beat comes. */
  name: string;
  /** Names the press that jumps to its end, in the player's language: anywhere on it, or confirm and back. Left out, it plays through. */
  skip?: string | undefined;
  /** Runs once, when its last beat has come and what counts has counted, or when it is skipped. */
  onEnd?: (() => void) | undefined;
  /** Where it stands. */
  class?: string | undefined;
  /** What it shows: `Beat`s, and what is there from the start. */
  children?: UiChild;
}

/**
 * A moment of the interface played in beats: a result told line by line, a
 * level gained, a chest opened, a page turned. It starts when it is shown.
 * The skin says when each beat comes, how it moves and what it feels like;
 * the game says what is in each, so another skin plays the same moment its
 * own way. It runs on the UI's clock: slow motion and a held world do not
 * slow it.
 *
 * ```tsx
 * <Timeline name="victory" skip={t("skip")}>
 *   <Beat name="title"><Text part="outcome-title">{t("victory")}</Text></Beat>
 *   <For each={rewards()}>{(r, i) => <Beat name="reward" index={i()}><Reward of={r()} /></Beat>}</For>
 *   <Beat name="score">{(share) => <Text part="score">{formatNumber(Math.round(share() * score()))}</Text>}</Beat>
 *   <Beat name="orders"><MenuList><MenuEntry id="again" label={t("again")} autofocus onPress={again} /></MenuList></Beat>
 * </Timeline>
 * ```
 *
 * Also known as: ui animation sequence, results sequence, reward reveal, level up animation, chest opening, staggered entrance, choreography, count up
 */
export function Timeline(props: TimelineProps): UiChild {
  const clock = useClock();
  const line = useSkinTimeline(() => props.name);
  const elapsed = createSignal(0);
  const running = createSignal(true);
  const skipped = createSignal(false);
  let last = 0;
  let tick = -1;
  const end = () => {
    if (!running()) return;
    running.set(false);
    elapsed.set(Infinity);
    props.onEnd?.();
  };
  const jump = () => {
    skipped.set(true);
    end();
  };
  createEffect(() => {
    if (!running()) return;
    const now = clock();
    untrack(() => {
      if (now.tick === tick) return;
      if (tick >= 0) elapsed.set(elapsed() + now.dt);
      tick = now.tick;
      if (elapsed() > last) end();
    });
  });
  const ctx: TimelineCtx = {
    name: () => props.name,
    beat: line.beat,
    at: elapsed,
    skipped,
    until: (at) => { last = Math.max(last, at); },
  };
  return provide(TimelineContext, ctx, () => (
    <View {...(props as HostProps)} name={undefined} class={`relative ${props.class ?? ""}`}>
      {props.children}
      <Show when={props.skip !== undefined && running()}>
        <View role="button" label={props.skip} tabIndex={0} autofocus onPress={jump} onAction={{ back: jump }}
          class="absolute inset-0 z-50 pointer-events-auto" />
      </Show>
    </View>
  ));
}

export interface BeatProps extends Omit<HostProps, "children"> {
  /** Its name in the skin's timeline. */
  name: string;
  /** Its place in a row of the same beat, from 0: each comes `every` seconds after the one before. */
  index?: number | undefined;
  /** Where it stands. */
  class?: string | undefined;
  /** What comes with it. A function is given its share, 0 to 1 over the beat's `lasts`, to count up or fill by. */
  children?: UiChild | ((share: () => number) => UiChild);
}

/**
 * One beat of a `Timeline`. It holds its place from the start, unseen and out
 * of reach, and comes when the skin says.
 *
 * Also known as: timeline step, staggered item, reveal, counter, score tally
 */
export function Beat(props: BeatProps): UiChild {
  const line = useContext(TimelineContext);
  if (!line) throw new Error("og.ui: Beat goes inside a Timeline");
  const world = useWorld();
  const beat = createMemo(() => line.beat(props.name));
  const at = () => (beat()?.at ?? 0) + (beat()?.every ?? 0) * (props.index ?? 0);
  const lasts = () => beat()?.lasts ?? 0;
  createEffect(() => line.until(at() + lasts()));
  const come = createMemo(() => line.at() >= at());
  const share = createMemo(() => (!come() ? 0 : lasts() > 0 ? Math.min(1, (line.at() - at()) / lasts()) : 1));
  const landed = () => come() && !line.skipped();
  const effect = createMemo(() => {
    const id = beat()?.effect;
    if (id === undefined) return 0;
    const composed = og.load.vfx(world, id);
    if (composed.ok) return composed.value;
    const emitter = og.load.emitter(world, id);
    if (!emitter.ok) throw new Error(`og.ui: the effect of the beat "${props.name}": ${emitter.reason}`);
    return emitter.value;
  });
  return (
    <View {...(props as HostProps)} name={undefined} data-waiting={!come() || undefined}
      feedback={`${line.name()}/${props.name}`} cue={beat() && beatCue(beat()!)} cueKey={landed() ? 1 : 0}
      class={`relative ${come() ? "" : "invisible"} ${beat()?.class ?? ""} ${props.class ?? ""}`}>
      {typeof props.children === "function" && props.children.length > 0 ? props.children(share) : (props.children as UiChild)}
      <Show when={landed() && effect() !== 0}>
        <Effect effect={effect()} class="absolute inset-0 pointer-events-none" />
      </Show>
    </View>
  );
}
