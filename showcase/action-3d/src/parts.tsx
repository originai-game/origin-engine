// The pieces the HUD and the pause menu are built from: a painted plate that
// knows its openings, a channel that fills, a socket for an ability, a key.
import { og, type Texture } from "@origingame/engine";
import { Image, Show, Text, View, formatNumber, useRead, type UiChild } from "@origingame/engine/ui";
import { ART, KEYCAP, LIGHT, LIQUID, MOTION, SOCKETS, TYPE } from "./skin.ts";

type Rect = readonly [number, number, number, number];
interface PlateArt {
  readonly src: string;
  readonly size: readonly [number, number];
}

/** A plate's opening at the size the plate is drawn: `width` units across. */
export const opening = (plate: PlateArt, [x0, y0, x1, y1]: Rect, width: number) => {
  const k = width / plate.size[0];
  return { left: `${x0 * k}px`, top: `${y0 * k}px`, width: `${(x1 - x0) * k}px`, height: `${(y1 - y0) * k}px` };
};

/** A painted plate `width` units across, its children laid over it. */
export function Plate(props: { art: PlateArt; width: number; class?: string; cue?: string; cueKey?: number; obstacle?: boolean; children?: UiChild }) {
  return (
    <View
      class={`relative flex-none ${props.class ?? ""}`}
      cue={props.cue}
      cueKey={props.cueKey}
      data-anchor-obstacle={props.obstacle}
      style={{ width: `${props.width}px`, height: `${(props.width * props.art.size[1]) / props.art.size[0]}px` }}
    >
      <Image hidden src={props.art.src} class="absolute inset-0 size-full" />
      {props.children}
    </View>
  );
}

/** A channel that holds `value` of `max`: liquid, the strip just lost behind it, and notches. */
export function Channel(props: {
  label: string;
  value: number;
  max: number;
  /** The channel's box on its plate (`opening`). */
  at: ReturnType<typeof opening>;
  liquid?: Texture | string;
  fill?: string;
  edge?: string;
  trail?: boolean;
  notches?: readonly number[];
}) {
  const share = () => Math.min(100, Math.max(0, (props.value / Math.max(1, props.max)) * 100));
  return (
    <View
      role="progressbar"
      label={props.label}
      valueMin={0}
      valueMax={props.max}
      valueNow={props.value}
      class="absolute overflow-hidden"
      style={props.at}
    >
      <Show when={props.trail}>
        <View class={`absolute inset-y-0 left-0 ${LIQUID.lost} ${MOTION.drain}`} style={{ width: `${share()}%` }} />
      </Show>
      <View class={`absolute inset-y-0 left-0 overflow-hidden ${MOTION.drop} ${props.fill ?? ""}`} style={{ width: `${share()}%` }}>
        <Show when={props.liquid}>
          <Image hidden src={props.liquid!} class="absolute left-0 inset-y-0 h-full max-w-none" style={{ width: props.at.width }} />
        </Show>
        <Show when={props.edge && share() > 0 && share() < 100}>
          <View class={`absolute right-0 inset-y-0 w-0.5 ${props.edge}`} />
        </Show>
      </View>
      {(props.notches ?? []).map((at) => (
        <View class={`absolute inset-y-0 w-px ${LIQUID.notch}`} style={{ left: `${at * 100}%` }} />
      ))}
      <View class={`absolute inset-0 ${LIQUID.rim}`} />
    </View>
  );
}

/** The key or button that uses an action, on its own plate; nothing on touch, where the socket is the button. */
export function Key(props: { action: string; class?: string }) {
  const touch = useRead((world) => og.input.device(world) === "touch");
  return (
    <Show when={!touch()}>
      <View hidden frame={KEYCAP} class={`flex-none h-6 min-w-8 px-2.5 items-center justify-center ${props.class ?? ""}`}>
        <Text glyph={props.action} class={TYPE.key} />
      </View>
    </Show>
  );
}

/** What a socket reads of its ability (og.abilities.view). */
interface Reading {
  readonly cooldown?: number;
  readonly cooldownMax?: number;
  readonly charges?: number;
  readonly maxCharges?: number;
  readonly unaffordable?: boolean;
  readonly ready?: boolean;
}

/** An ability in its ring or rack: its picture, the wait shaded over it, its charges and its key. */
export function Socket(props: {
  shape: keyof typeof SOCKETS;
  icon: Texture | string;
  name: string;
  size: number;
  of?: Reading | null | undefined;
  /** What is left of a consumable, drawn at the foot. */
  count?: number | undefined;
  action?: string | undefined;
  /** The picture stands inside the ring with air round it (an object), rather than filling it (a scene). */
  inset?: boolean | undefined;
  class?: string;
}) {
  const art = () => SOCKETS[props.shape];
  const left = () => Math.max(0, props.of?.cooldown ?? 0);
  const share = () => (left() > 0 ? Math.min(1, left() / Math.max(left(), props.of?.cooldownMax ?? 0)) : 0);
  const count = () => props.count ?? ((props.of?.maxCharges ?? 0) > 1 ? props.of?.charges ?? 0 : undefined);
  const spent = () => count() === 0 || props.of?.unaffordable === true || (props.of?.ready === false && left() === 0);
  return (
    <View
      role="img"
      label={props.name}
      valueText={left() > 0 ? formatNumber(Math.ceil(left())) : count() === undefined ? undefined : formatNumber(count()!)}
      class={`flex-none items-center pointer-events-none ${props.class ?? ""}`}
    >
      <Plate art={art()} width={props.size}>
        <View class={`absolute overflow-hidden items-center justify-center ${props.shape === "round" ? "rounded-full" : ""}`} style={opening(art(), art().open.face, props.size)}>
          {/* Coming back from its wait, the picture kicks once. */}
          <View class="absolute inset-0 items-center justify-center" cue="pop" cueKey={left() > 0 ? 0 : 1}>
            <Image hidden src={props.icon} class={`${props.inset ? "h-[84%] w-[84%] object-contain" : "size-full object-cover"} transition-opacity duration-200 ${spent() || left() > 0 ? "opacity-35" : ""}`} />
          </View>
          <Show when={left() > 0}>
            <View wipe={share()} wipeCcw class={`absolute inset-0 ${LIGHT.shade}`} />
            <Text hidden class={`relative text-trim ${TYPE.wait}`}>{formatNumber(Math.ceil(left()))}</Text>
          </Show>
          <View class={`absolute inset-0 ${LIQUID.rim} ${props.shape === "round" ? "rounded-full" : ""}`} />
        </View>
        <Show when={count() !== undefined}>
          <Text hidden class={`absolute bottom-[16%] right-[18%] leading-none ${TYPE.count}`}>{formatNumber(count() ?? 0)}</Text>
        </Show>
      </Plate>
      <Show when={props.action}>
        <Key action={props.action!} class="-mt-2" />
      </Show>
    </View>
  );
}

/** The rule under a heading. */
export const Divider = (props: { width: number }) => (
  <Image hidden src={ART.divider} class="flex-none" style={{ width: `${props.width}px`, height: `${(props.width * 84) / 768}px` }} />
);
