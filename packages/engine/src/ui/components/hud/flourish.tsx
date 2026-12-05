import { For, Icon, Particles, Show, Text, View, packClass } from "@origingame/engine/ui";
import { Button } from "../../controls/button";

export interface FlourishProps {
  /** Which one: reward (stars, rays and a ring of light thrown from it), levelUp (a column of light, a screen wash, stars rising and a ring), purchase (a fountain of spinning coins, the target popping), reveal (a charge drawn in, then a rarity's burst: richer from common to legendary), collect (coins flying from `from` into it, a counter, which flashes as they land) or highlight (an aura in the pack's primary colour pulsing, a sheen sweeping it and stars twinkling, while it shows). */
  kind: "reward" | "levelUp" | "purchase" | "reveal" | "collect" | "highlight";
  /** Its plays, each { id } (the tick it fired, as text): a new id plays it again; a kept one plays once. highlight needs none. */
  shots?: ReadonlyArray<{ id: string }>;
  /** reveal: the rarity whose colour and tier it takes (common, uncommon, rare, epic, legendary, mythic); empty or any other value is legendary. */
  rarity?: string | undefined;
  /** collect: where the coins start, px from its centre ([x, y], y down); default [0, 240], below it. */
  from?: readonly [number, number];
  /** collect: the icon that flies (a currency); default coin. */
  icon?: string;
  /** What it decorates (an icon, a slot, a price, a button); effects draw behind its pack-owned opaque foreground. */
  children?: any;
  /** Classes after its own: it hugs what it decorates; `w-full` (or a grid cell's stretch) lets a full-width target fill its place. */
  class?: string | undefined;
}

/** The rarities by tier: a reveal throws rays from rare, a second set of rays and more glints from epic, and from legendary a third set, more shards, a column of light and a screen wash. */
const RARITIES = ["common", "uncommon", "rare", "epic", "legendary", "mythic"];

/** The pack event each kind sounds as it plays. */
const SOUND: Record<string, "reward" | "levelup" | "purchase"> = { reward: "reward", levelUp: "levelup", purchase: "purchase", reveal: "reward", collect: "reward" };

/** collect: each coin's scatter around `from` (px), its start (s) and the flight (s); the last lands at LANDED. */
const COINS = [[-34, 6, 0], [22, -10, 0.05], [-8, 28, 0.1], [40, 22, 0.15], [-44, -18, 0.2], [6, -30, 0.25], [30, 36, 0.3], [-20, 40, 0.35]] as const;
const FLIGHT = 0.55;
const FIRST = FLIGHT, LANDED = 0.35 + FLIGHT;

/** reveal: seconds of charge before the burst (the target's `animate-charge` gathers over the same 40% of its 0.6 s). */
const BURST = 0.24;

/**
 * Celebrates what the player just earned, bought, revealed or collected
 * with an effect round what it decorates, or calls for a press; each new
 * shot id plays it once. A flourish around what it
 * decorates, the engine's UI effect presets: a
 * reward's flash, rays, ring and stars; a level-up's column of light,
 * screen wash and rising stars; a purchase's fountain of spinning coins
 * catching the light while the price pops; a rarity reveal that draws a
 * charge in (glints gathering, a glow swelling, the target growing), then
 * bursts (a flash, rays, a ring and shards, the target popping) and
 * settles in lingering motes, each tier richer (rays from rare, double
 * rays from epic, triple rays, a column and a screen wash from
 * legendary); every effect draws behind the protected target; or a highlighted
 * button's aura in the pack's primary colour, sweeping sheen and twinkling
 * stars. Each play runs once per shot with its pack sound (highlight runs
 * while it shows, silent). Flourish slots select all fourteen pack-owned
 * emitters, target ground, pose, aura and perimeter sheen. Packs replace
 * silhouettes and motion, not just tint. Reduced motion draws no particles.
 *
 * Also known as: reward effect, loot reveal, gacha reveal, coin burst, purchase effect, glow highlight, ui particles, juice.
 */
export function Flourish(props: FlourishProps) {
  const kind = () => props.kind ?? "reward";
  const rarity = () => (RARITIES.includes(props.rarity ?? "") ? props.rarity! : "legendary");
  const tier = () => RARITIES.indexOf(rarity());
  const ink = () => packClass("Flourish", "glow", rarity());
  const shots = () => (kind() == "highlight" ? [] : (props.shots ?? []));
  /** The target's motion per play: a reveal's charge and pop, a purchase's pop; it replays with each new shot. */
  const pose = () => {
    // The pack poses a purchase and a reveal; the other kinds take the slot's own.
    const variant: string = kind();
    return packClass("Flourish", "pose", variant);
  };
  const latest = () => {
    const all = shots();
    return (kind() == "reveal" || kind() == "purchase") && all.length ? [all[all.length - 1]!] : [];
  };
  return (
    <View class={`items-center ${props.class ?? ""}`}>
      <View class="relative self-stretch items-center justify-center">
        <Show when={kind() == "highlight"}>
          <View class={`absolute -inset-xs ${packClass("Flourish", "aura")}`} />
        </Show>
        <For each={shots()} key={(s) => s.id}>
          {() => (
            <View class={`absolute inset-0 items-center justify-center ${packClass("Flourish", "glow")}`}>
              <Show when={kind() == "reward"}>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "rays")}`} seed={2} delay={0.08} />
              </Show>
              <Show when={kind() == "levelUp"}>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "wash")}`} seed={1} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "flash")}`} seed={2} delay={0.12} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "ring")}`} seed={5} delay={0.12} />
                <View class={`absolute w-full h-3/1 items-center justify-center overflow-hidden ${packClass("Flourish", "beam")}`}>
                  <Particles class={`absolute size-dot-lg ${packClass("Flourish", "column")}`} seed={3} delay={0.08} />
                </View>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "rays")}`} seed={4} delay={0.12} />
              </Show>
              <Show when={kind() == "reveal"}>
                <Show when={tier() >= 4}>
                  <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "wash")}`} seed={4} delay={BURST} />
                  <View class={`absolute w-full h-3/1 items-center justify-center overflow-hidden ${packClass("Flourish", "beam")}`}>
                    <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "column")}`} seed={5} delay={BURST} />
                  </View>
                  <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "rays")}`} seed={15} delay={BURST} />
                </Show>
                <Show when={tier() >= 3}>
                  <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "rays")}`} seed={6} delay={BURST} />
                </Show>
                <Show when={tier() >= 2}>
                  <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "rays")}`} seed={8} delay={BURST} />
                </Show>
              </Show>
            </View>
          )}
        </For>
        <Show when={kind() == "highlight"}>
          <View class={`absolute -inset-xs overflow-hidden ${packClass("Flourish", "edge")}`}>
            <View class={`absolute left-0 inset-y-0 w-1/3 ${packClass("Flourish", "sheen")}`} />
          </View>
          <Particles class={`absolute -inset-xs ${packClass("Flourish", "spark")} ${packClass("Flourish", "twinkle")}`} seed={1} />
        </Show>
        <For each={shots()} key={(s) => s.id}>
          {() => (
            <View sound={SOUND[kind()]} class={`absolute inset-0 items-center justify-center ${packClass("Flourish", "glow")}`}>
              <Show when={kind() == "reward"}>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "flash")}`} seed={1} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "ring")}`} seed={3} delay={0.08} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "glints")}`} seed={4} delay={0.12} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "glints")}`} seed={5} delay={0.12} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "motes")}`} seed={6} delay={0.3} />
              </Show>
              <Show when={kind() == "levelUp"}>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "glints")}`} seed={6} delay={0.16} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "glints")}`} seed={7} delay={0.16} />
                <View class="absolute -bottom-lg -inset-x-1/2 h-dot-lg">
                  <Particles class={`absolute inset-0 ${packClass("Flourish", "spark")} ${packClass("Flourish", "rise")}`} seed={8} delay={0.28} />
                  <Particles class={`absolute inset-0 ${packClass("Flourish", "rise")}`} seed={9} delay={0.28} />
                </View>
              </Show>
              <Show when={kind() == "purchase"}>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "flash")}`} seed={1} delay={0.06} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "ring")}`} seed={2} delay={0.08} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "coins")}`} seed={3} delay={0.12} />
                <Particles class={`absolute size-dot-lg -scale-x-100 ${packClass("Flourish", "coins")}`} seed={3} delay={0.12} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "coin-glints")}`} seed={5} delay={0.16} />
                <Particles class={`absolute size-dot-lg -scale-x-100 ${packClass("Flourish", "spark")} ${packClass("Flourish", "coin-glints")}`} seed={5} delay={0.16} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "glints")}`} seed={6} delay={0.12} />
              </Show>
              <Show when={kind() == "collect"}>
                <For each={COINS}>
                  {(coin) => {
                    const [dx, dy, at] = coin();
                    const ms = (s: number) => Math.round(s * 1000);
                    /** The start in thirds of the coin's own box (size-icon-lg, 24px at the default density): one third is the 8px snap a start keeps. */
                    const thirds = (axis: string, v: number) => `starting:${v < 0 ? "-" : ""}translate-${axis}-${Math.abs(Math.round(v / 8))}/3`;
                    const startX = () => thirds("x", (props.from?.[0] ?? 0) + dx);
                    const startY = () => thirds("y", (props.from?.[1] ?? 240) + dy);
                    return (
                      <View class={`absolute items-center justify-center ${packClass("Flourish", "flight")} duration-[${ms(FLIGHT)}ms] delay-[${ms(at)}ms] ${startX()} ${startY()} ${packClass("Flourish", "flight-pop")}`}>
                        <Icon class={`size-icon-lg ${packClass("Flourish", "flight-icon")} delay-[${ms(at + FLIGHT)}ms]`} name={props.icon ?? "coin"} />
                      </View>
                    );
                  }}
                </For>
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "flash")}`} seed={1} delay={FIRST} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "ring")}`} seed={2} delay={LANDED} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "glints")}`} seed={3} delay={FIRST} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "coin-glints")}`} seed={4} delay={LANDED} />
              </Show>
              <Show when={kind() == "reveal"}>
                <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "charge-glow")}`} seed={1} />
                <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "charge")}`} seed={2} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "charge")}`} seed={3} />
                <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "flash")}`} seed={9} delay={BURST} />
                <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "ring")}`} seed={10} delay={BURST} />
                <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "shards")}`} seed={11} delay={BURST} />
                <Particles class={`absolute size-dot-lg ${packClass("Flourish", "spark")} ${packClass("Flourish", "glints")}`} seed={12} delay={BURST} />
                <Show when={tier() >= 3}>
                  <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "glints")}`} seed={14} delay={BURST} />
                </Show>
                <Show when={tier() >= 4}>
                  <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "shards")}`} seed={7} delay={BURST} />
                </Show>
                <Particles class={`absolute size-dot-lg ${ink()} ${packClass("Flourish", "motes")}`} seed={13} delay={BURST + 0.3} />
              </Show>
            </View>
          )}
        </For>
        <Show when={latest().length == 0}>
          <View class={`relative self-stretch items-center ${packClass("Flourish", "target")}`}>{props.children}</View>
        </Show>
        <For each={latest()} key={(s) => s.id}>
          {() => <View class={`relative self-stretch items-center ${packClass("Flourish", "target")} ${pose()}`}>{props.children}</View>}
        </For>
      </View>
    </View>
  );
}

const ICON = (name: string) => () => (
  <View class={`size-xxl items-center justify-center ${packClass("Flourish", "counter")}`}><Icon class="size-icon-display" name={name} /></View>
);

export const fixtures: Record<string, Partial<FlourishProps>> = {
  reward: { kind: "reward", shots: [{ id: "1" }], children: ICON("chest") },
  levelUp: { kind: "levelUp", shots: [{ id: "1" }], children: () => <View class="px-6 py-2 rounded-panel bg-glass"><Text class="text-display-md font-bold text-gold">LV 12</Text></View> },
  purchase: { kind: "purchase", shots: [{ id: "1" }], children: () => <View class="flex-row items-center gap-1 ps-2 pe-4 h-control rounded-capsule bg-glass"><Icon class="size-icon-lg" name="coin" /><Text class="text-lg font-bold text-fg">12,480</Text></View> },
  reveal: { kind: "reveal", rarity: "epic", shots: [{ id: "1" }], children: ICON("gem") },
  collect: { kind: "collect", from: [0, 260], shots: [{ id: "1" }], children: () => <View class="flex-row items-center gap-1 ps-2 pe-4 h-control rounded-capsule bg-glass"><Icon class="size-icon-lg" name="coin" /><Text class="text-lg font-bold text-fg">12,480</Text></View> },
  revealLegendary: { kind: "reveal", rarity: "legendary", shots: [{ id: "1" }], children: ICON("crown") },
  highlight: { kind: "highlight", children: () => <Button variant="primary" class="h-lg w-5xl" onPress={() => {}}><Text>Claim</Text></Button> },
};
