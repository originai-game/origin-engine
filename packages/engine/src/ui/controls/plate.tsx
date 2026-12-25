import { For, Image, Show, View, createContext, createSignal, provide, useContext, usePart, useViewport, type HostProps, type PartLook, type SkinRect, type SkinState, type UiChild } from "@origingame/engine/ui";

/** Each state as the part's root carries it, and the classes that bring its frame in. */
const STATE_FRAME: readonly (readonly [SkinState, string])[] = [
  ["lit", "opacity-0 group-data-lit/part:opacity-100"],
  ["selected", "opacity-0 group-data-selected/part:opacity-100"],
  ["pressed", "opacity-0 group-active/part:opacity-100 group-data-pressed/part:opacity-100"],
  ["disabled", "opacity-0 group-data-disabled/part:opacity-100"],
];

/** @internal The frames a part's states fade in, over its resting one. Its parent is the part's root: `group/part relative`, with the states as `data-*`. */
export function StateFrames(props: { look: PartLook }): UiChild {
  return (
    <For each={STATE_FRAME.filter(([state]) => props.look.states?.[state])} key={([state]) => state}>
      {(entry) => <View hidden frame={props.look.states?.[entry()[0]]} class={`absolute inset-0 pointer-events-none transition duration-150 ${entry()[1]}`} />}
    </For>
  );
}

/** @internal Whether the pointer or the focus is on a control: its `data-lit`, and the handlers that follow it. */
export function useLit(props: HostProps) {
  const over = createSignal(false);
  const focused = createSignal(false);
  return {
    lit: () => props.disabled !== true && (over() || focused()),
    handlers: {
      onPointerEnter: ((e) => { over.set(true); props.onPointerEnter?.(e); }) as HostProps["onPointerEnter"],
      onPointerLeave: ((e) => { over.set(false); props.onPointerLeave?.(e); }) as HostProps["onPointerLeave"],
      onFocus: ((e) => { focused.set(true); props.onFocus?.(e); }) as HostProps["onFocus"],
      onBlur: ((e) => { focused.set(false); props.onBlur?.(e); }) as HostProps["onBlur"],
    },
  };
}

interface PlateCtx {
  look: () => PartLook;
  /** Units a pixel of the picture is drawn at. */
  scale: () => number;
  /** The part of the picture that is sized and placed: left, top, right, bottom. */
  shown: () => SkinRect;
}

const PlateContext = createContext<PlateCtx | null>(null);

export interface PlateProps extends HostProps {
  /** The skin's part it is drawn with, one with `art`. */
  part: string;
  /** The widest it is drawn, in CSS px. Without it and `height` the picture fills its parent. */
  width?: number | undefined;
  /** The tallest it is drawn, in CSS px. With `width` too, the picture is as large as fits both. */
  height?: number | undefined;
  /** Where it stands. */
  class?: string | undefined;
  /** `Opening`s, and what lies straight on the picture, each over what comes before it. */
  children?: UiChild;
}

/**
 * A painted piece of the interface with a shape of its own, drawn whole at the
 * size given: a boss's bar, a portrait's ring with its channels, a sign with
 * its orders. The skin holds the picture and where its openings are; the game
 * says what goes in each, by name, so another skin's picture needs no change
 * here.
 *
 * ```tsx
 * <Plate part="boss" width={536} class="absolute top-1 self-center">
 *   <Opening name="health"><Progress part="blood" label={name} value={hp()} max={max()} trail /></Opening>
 *   <Opening name="name"><Text part="boss-name">{name}</Text></Opening>
 * </Plate>
 * ```
 *
 * Also known as: painted panel, picture frame, hud plate, boss bar frame, portrait frame, medallion, sign, ornament
 */
export function Plate(props: PlateProps): UiChild {
  const look = usePart(props.part, () => props.part);
  const viewport = useViewport();
  const size = () => look().art?.size ?? [1, 1];
  const sized = () => props.width !== undefined || props.height !== undefined;
  const shown = (): SkinRect => (sized() && viewport().height < 500 ? look().art?.short : undefined) ?? [0, 0, size()[0], size()[1]];
  const span = () => { const [x0, y0, x1, y1] = shown(); return [x1 - x0, y1 - y0] as const; };
  const scale = () => {
    const [w, h] = span();
    const fit = Math.min(props.width === undefined ? Infinity : props.width / w, props.height === undefined ? Infinity : props.height / h);
    return Number.isFinite(fit) ? Math.max(0, fit) : 1;
  };
  const box = () => {
    if (!sized()) return undefined;
    return look().art ? { width: `${span()[0] * scale()}px`, height: `${span()[1] * scale()}px` } : { width: props.width === undefined ? undefined : `${props.width}px` };
  };
  /** The whole picture about the part shown; it fills the box when it is not sized. */
  const picture = () => (sized() ? { left: `${-shown()[0] * scale()}px`, top: `${-shown()[1] * scale()}px`, width: `${size()[0] * scale()}px`, height: `${size()[1] * scale()}px` } : undefined);
  // z-0: its layers are its own, so a veil after it covers it whole. A hole's content is under the picture, the rest over it in order.
  return provide(PlateContext, { look, scale, shown }, () => (
    <View {...(props as HostProps)} part={undefined} feedback={look().feedback} class={`relative z-0 flex-none ${sized() ? "" : "size-full"} ${look().class} ${props.class ?? ""}`} style={box()}>
      <Show when={look().art}>
        <Image hidden src={look().art!.src} class={`absolute pointer-events-none ${sized() ? "" : "inset-0 size-full"}`} style={picture()} />
      </Show>
      {props.children}
    </View>
  ));
}

export interface OpeningProps extends HostProps {
  /** The opening's name in the skin's picture (`art.open` or `art.face`). */
  name: string;
  /** How its content stands in it (`place-items-center`, `place-items-end pe-2`); it fills the opening without one. It is a grid of one cell: `items-center` and `justify-center` do nothing on it, and several things in a row go in a `View` of their own. */
  class?: string | undefined;
  /** What goes in it. */
  children?: UiChild;
}

/**
 * A place in a `Plate`'s picture, by the name the skin gives it. In a hole its
 * content lies under the picture and is trimmed by it; on a painted face it
 * lies over it, cut to the face's round corners when it has them. A picture
 * without the opening draws none of its content, and that is an error.
 *
 * Also known as: slot, cutout, window, plate area
 */
export function Opening(props: OpeningProps): UiChild {
  const plate = useContext(PlateContext);
  if (!plate) throw new Error("og.ui: Opening goes inside a Plate");
  const place = () => plate.look().opening(props.name);
  const box = () => {
    const [x0, y0, x1, y1, radius] = place()?.rect ?? [0, 0, 0, 0];
    const [left, top, right, bottom] = plate.shown();
    const across = (v: number) => `${(v / (right - left)) * 100}%`;
    const down = (v: number) => `${(v / (bottom - top)) * 100}%`;
    return {
      left: across(x0 - left),
      top: down(y0 - top),
      width: across(x1 - x0),
      height: down(y1 - y0),
      borderRadius: radius === undefined ? undefined : `${radius * plate.scale()}px`,
    };
  };
  return (
    <Show when={place()}>
      <View {...(props as HostProps)} name={undefined} data-opening={props.name} style={box()}
        class={`absolute grid grid-cols-1 grid-rows-1 ${place()?.hole ? "-z-10" : ""} ${place()?.hole || place()?.rect[4] !== undefined ? "overflow-hidden" : ""} ${props.class ?? ""}`}>
        {props.children}
      </View>
    </Show>
  );
}

/** @internal A square a picture sits in, `width` CSS px across: the part's own picture with its opening `icon`, else a box in its class and frame. `over` lies on its edge, outside the clip. */
export function Socket(props: { part: string; look: PartLook; width: number; over?: UiChild; children?: UiChild }): UiChild {
  return (
    <Show
      when={props.look.art}
      fallback={
        <View class="relative z-0 flex-none" style={{ width: `${props.width}px`, height: `${props.width}px` }}>
          <View frame={props.look.frame} class={`relative size-full overflow-hidden ${props.look.class}`}>{props.children}</View>
          {props.over}
        </View>
      }
    >
      <Plate part={props.part} width={props.width}>
        <Opening name="icon">{props.children}</Opening>
        {props.over}
      </Plate>
    </Show>
  );
}
