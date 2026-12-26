// The co-driver's roadbook in drawn symbols: a bend by how far it turns, the
// ford, the bridge, the finish; and the round door plate they stand on.
import { Path, Show, Text, View, type UiChild } from "@origingame/engine/ui";
import { Call } from "./course.ts";

/** How far round the arrow of each grade turns, in degrees: 1 a hairpin, 6 a kink. */
const TURNS = [165, 125, 95, 72, 50, 30];

/** The arrow of a right-hand bend, driven from the bottom, in a 100 by 100 box. */
function bend(grade: number): string {
  const turn = (TURNS[grade - 1] ?? 60) * (Math.PI / 180), half = 8, radius = grade < 3 ? 20 : 26;
  const line: { x: number; y: number; a: number }[] = [{ x: 0, y: 34, a: 0 }];
  for (let i = 0; i <= 14; i++) {
    const a = (turn * i) / 14;
    line.push({ x: radius * (1 - Math.cos(a)), y: -radius * Math.sin(a), a });
  }
  const end = line.at(-1)!, run = grade < 3 ? 8 : 12, ahead = (d: number, side: number) => ({ x: end.x + Math.sin(turn) * d + Math.cos(turn) * side, y: end.y - Math.cos(turn) * d + Math.sin(turn) * side });
  const beside = (side: number) => line.map((p) => ({ x: p.x + Math.cos(p.a) * side, y: p.y + Math.sin(p.a) * side }));
  const outline = [...beside(-half), ahead(run, -half), ahead(run, -half * 2.4), ahead(run + 24, 0), ahead(run, half * 2.4), ahead(run, half), ...beside(half).reverse()];
  const xs = outline.map((p) => p.x), ys = outline.map((p) => p.y), left = Math.min(...xs), top = Math.min(...ys);
  const wide = Math.max(...xs) - left, tall = Math.max(...ys) - top, k = 100 / Math.max(wide, tall);
  return `M${outline.map((p) => `${((p.x - left - wide / 2) * k + 50).toFixed(1)} ${((p.y - top - tall / 2) * k + 50).toFixed(1)}`).join("L")}Z`;
}
const BENDS = TURNS.map((_, i) => bend(i + 1));

const wave = (y: number) => `M4 ${y}C14 ${y - 13} 24 ${y - 13} 34 ${y}S54 ${y + 13} 64 ${y}S86 ${y - 13} 96 ${y}V${y + 11}C86 ${y - 2} 74 ${y - 2} 64 ${y + 11}S44 ${y + 24} 34 ${y + 11}S14 ${y - 2} 4 ${y + 11}Z`;
const squares = [0, 1, 2, 3].flatMap((x) => [0, 1, 2].filter((y) => (x + y) % 2 === 0).map((y) => `M${24 + x * 18} ${12 + y * 16}h18v16h-18Z`));
const SYMBOLS: Record<number, string> = {
  [Call.Ford]: wave(22) + wave(46) + wave(70),
  [Call.Bridge]: "M2 24H98V38H92V80H76V72A26 26 0 0 0 24 72V80H8V38H2Z",
  [Call.Finish]: `M12 8H20V94H12Z${squares.join("")}`,
};

/** A note's symbol, in the ink of `part`. */
export const Symbol = (props: { call: number; grade: number; part: string; class?: string }) => (
  <Path part={props.part} d={SYMBOLS[props.call] ?? BENDS[props.grade - 1] ?? BENDS[3]!} viewBox={[100, 100]} fit="contain" class={`${props.call === Call.Left ? "-scale-x-100" : ""} ${props.class ?? ""}`} />
);

/** The round number plate of the truck's door. */
export const Plate = (props: { class?: string; children?: UiChild }) => (
  <View part="plate" class={`flex-none relative items-center justify-center ${props.class ?? ""}`}>{props.children}</View>
);

/** What is called next, on the door plate: the bend's arrow with its grade in the crook of it. */
export const NotePlate = (props: { call: number; grade: number; class?: string }) => {
  const bends = () => props.call === Call.Left || props.call === Call.Right;
  return (
    <Plate class={`size-32 phone:size-20 ${props.class ?? ""}`}>
      <Symbol call={props.call} grade={props.grade} part="symbol" class={bends() ? `absolute size-[58%] top-[17%] ${props.call === Call.Left ? "right-[14%]" : "left-[14%]"}` : "size-[60%]"} />
      <Show when={bends()}>
        <Text part="plate-grade" class={`absolute bottom-[10%] -skew-x-12 ${props.call === Call.Left ? "left-[21%]" : "right-[21%]"}`}>{String(props.grade)}</Text>
      </Show>
    </Plate>
  );
};

/** A strip in two colours: what it is, and how much. */
export const Strip = (props: { label: string; value: string; part?: string; class?: string; valueClass?: string }) => (
  <View class={`flex-none flex-row items-stretch h-12 phone:h-7 ${props.class ?? ""}`}>
    <View part="strip-label" class="flex-row items-center px-4 phone:px-2.5"><Text part="strip-label-text" class="whitespace-nowrap">{props.label}</Text></View>
    <View part={props.part ?? "strip-value"} class={`flex-row items-center px-4 phone:px-2.5 ${props.valueClass ?? ""}`}><Text part={`${props.part ?? "strip-value"}-text`} class="whitespace-nowrap">{props.value}</Text></View>
  </View>
);
