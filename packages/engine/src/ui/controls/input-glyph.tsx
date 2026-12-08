import { Show, Text, View } from "@origingame/engine/ui";

export interface InputGlyphProps {
  action?: string | undefined;
  keyLabel?: string | undefined;
  size?: "sm" | "md" | "lg" | undefined;
  variant?: "cap" | "badge" | undefined;
  pad?: boolean | undefined;
  pressed?: boolean | undefined;
  disabled?: boolean | undefined;
  class?: string | undefined;
}

const CAP = {
  sm: "min-w-6 min-h-6 px-1.5 py-0.5 text-xs leading-tight",
  md: "min-w-7 min-h-7 px-2 py-0.5 text-sm leading-tight",
  lg: "min-w-9 min-h-9 px-2.5 py-1 text-base leading-tight",
};
const BADGE = {
  sm: "min-w-5 min-h-5 px-1.5 py-0 text-xs leading-tight",
  md: "min-w-6 min-h-6 px-2 py-0.5 text-xs leading-tight",
  lg: "min-w-7 min-h-7 px-2.5 py-0.5 text-sm leading-tight",
};
const PAD = { sm: "min-w-6 aspect-square px-0", md: "min-w-7 aspect-square px-0", lg: "min-w-9 aspect-square px-0" };
const GLYPH = { sm: "text-xl", md: "text-2xl", lg: "text-3xl" };

export function InputGlyph(props: InputGlyphProps) {
  const size = () => props.size ?? "md";
  const badge = () => props.variant === "badge";
  const widePad = () => props.pad === true && (props.keyLabel?.trim().length ?? 0) > 2;
  return (
    <View
      class={`group/glyph flex-row items-center justify-center flex-none pointer-events-none disabled:opacity-40 ${props.class ?? ""}`}
      data-pressed={props.pressed === true}
      disabled={props.disabled === true}
      data-disabled={props.disabled === true}
      data-pad={props.pad === true}
      hidden
    >
      <Show
        when={props.action}
        fallback={
          <Text
            class={`flex items-center justify-center font-mono font-semibold text-zinc-100 text-center whitespace-nowrap ${badge() ? `${BADGE[size()]} rounded bg-black/55 border border-white/15` : `${CAP[size()]} rounded bg-zinc-900/90 border border-white/25 shadow-plate`} ${props.pad ? (widePad() ? "w-auto px-2.5 rounded-full" : `${PAD[size()]} rounded-full`) : ""} group-data-pressed/glyph:bg-amber-500/90 group-data-pressed/glyph:text-zinc-950`}
          >
            {props.keyLabel ?? ""}
          </Text>
        }
      >
        <Text class={`${GLYPH[size()]} leading-none text-zinc-100`} glyph={props.action} />
      </Show>
    </View>
  );
}
