import { Path, Show, Text, View, t, useRead, useResource, useWorld, type UiChild } from "@origingame/engine/ui";
import { MenuEntry, MenuList } from "@origingame/engine/ui/controls";
import { Call } from "./course.ts";
import { stopwatch } from "./hud.tsx";
import { Rally, medals } from "./rally.ts";
import { Plate, Strip, Symbol } from "./roadbook.tsx";
import { screens, sendCommand } from "./ui.tsx";

const MEDAL = ["gold", "silver", "bronze"] as const;
const STAR = "M50 4L61.8 37.8 97.6 38.5 69 60.2 79.4 94.5 50 74 20.6 94.5 31 60.2 2.4 38.5 38.2 37.8Z";

/** The end of a run, as the timing board shows it: the time and its medal, or where the clock ran out. */
const Result = () => {
  const world = useWorld(), r = useResource(Rally);
  const won = () => r()?.phase === 2;
  const medal = useRead((w) => { const run = w.resource(Rally); return run.ok && run.value.phase === 2 ? medals(w).findIndex((m) => run.value.splitTime <= m) : -1; });
  const row = (label: string, value: string, part = "strip-dark") => (
    <View class="flex-row items-stretch h-11 phone:h-6 w-[27rem] phone:w-64">
      <View part="strip-label" class="w-44 phone:w-28 px-4 phone:px-2.5 flex-row items-center"><Text part="strip-label-text" class="whitespace-nowrap">{label}</Text></View>
      <View part={part} class="flex-1 px-5 phone:px-3 flex-row items-center justify-end"><Text part={`${part}-text`}>{value}</Text></View>
    </View>
  );
  return (
    <View class="absolute inset-0 flex-col justify-center items-start ps-24 phone:ps-12 gap-4 phone:gap-2">
      <View class="flex-row items-center ms-2">
        <Plate class="size-28 phone:size-16 z-10">
          <Show when={(medal() ?? -1) >= 0} fallback={<Symbol call={Call.Finish} grade={0} part="symbol" class="size-[58%]" />}>
            <Path part={`medal-${MEDAL[medal() ?? -1] ?? "gold"}`} d={STAR} viewBox={[100, 100]} fit="contain" class="size-[62%]" />
          </Show>
        </Plate>
        <View class="flex-col items-start -ms-8 phone:-ms-4 -skew-x-12">
          <View part="strip-dark" class="h-20 phone:h-11 ps-12 pe-8 phone:ps-7 phone:pe-4 flex-row items-center">
            <Text role="heading" level={1} part="result-time" class="whitespace-nowrap text-trim">{won() ? stopwatch(r()?.splitTime ?? 0) : t("result.out")}</Text>
          </View>
          <Show when={won()}>
            <View class="flex-row items-stretch h-11 phone:h-6 ms-8">
              <View part="strip-value" class="px-4 flex-row items-center"><Text part="strip-value-text" class="whitespace-nowrap">{t(`result.${MEDAL[medal() ?? -1] ?? "none"}`)}</Text></View>
              <Show when={r()?.record === 1}><View part="strip-label" class="px-4 flex-row items-center"><Text part="strip-label-text" class="whitespace-nowrap">{t("result.record")}</Text></View></Show>
            </View>
          </Show>
        </View>
      </View>
      <View class="flex-col gap-1.5 phone:gap-1 -skew-x-12">
        {[0, 1, 2, 3].map((i) => row(t("result.split", { n: i + 1 }), (r()?.times.length ?? 0) > i ? stopwatch(r()!.times[i]!) : "–"))}
        <Show when={(r()?.penalty ?? 0) > 0}>{row(t("result.penalty"), `+${r()?.penalty ?? 0} s`)}</Show>
        <Show when={won()}>{row(t("result.best"), stopwatch(r()?.best ?? 0), "strip-value")}</Show>
      </View>
      <MenuList label={t("result.menu")} wrap class="-skew-x-12 -ms-6">
        <MenuEntry id="retry" label={t("result.retry")} autofocus onPress={() => sendCommand(world, "start")} />
        <MenuEntry id="quit" label={t("game.quit")} minor onPress={() => screens.request(world, "go", "title")} />
      </MenuList>
    </View>
  );
};

/** The game's name in two decals, its stripes running in from the edge, and the stage it drives. */
export const Logo = () => (
  <View class="relative flex-col items-start" role="heading" level={1} label={`${t("title.first")} ${t("title.second")}`}>
    <View class="absolute -left-60 w-80 top-[42%] flex-col gap-1.5 phone:gap-1">
      <View part="stripe-cream" class="h-3 phone:h-1.5" /><View part="stripe-orange" class="h-3 phone:h-1.5" /><View part="stripe-dark" class="h-3 phone:h-1.5" />
    </View>
    <View class="flex-col items-start -skew-x-12">
      <View part="strip-dark" class="h-24 phone:h-14 px-7 phone:px-4 flex-row items-center"><Text part="logo-light" class="text-trim whitespace-nowrap">{t("title.first")}</Text></View>
      <View part="strip-value" class="h-24 phone:h-14 px-7 phone:px-4 ms-14 phone:ms-8 flex-row items-center"><Text part="logo-dark" class="text-trim whitespace-nowrap">{t("title.second")}</Text></View>
    </View>
  </View>
);

/** The pause menu's ground: a black door panel in from the edge, striped along its lean. Each stripe is a wider panel under it, so all of them bleed off the screen. */
export const PausePanel = () => (
  <>
    <View part="stripe-cream" class="absolute inset-y-0 -left-28 w-[43.75rem] phone:w-[28rem] -skew-x-12 pointer-events-none" />
    <View part="stripe-dark" class="absolute inset-y-0 -left-28 w-[43.375rem] phone:w-[27.75rem] -skew-x-12 pointer-events-none" />
    <View part="stripe-orange" class="absolute inset-y-0 -left-28 w-[43rem] phone:w-[27.5rem] -skew-x-12 pointer-events-none" />
    <View part="panel-dark" class="absolute inset-y-0 -left-28 w-[42rem] phone:w-[27rem] -skew-x-12 pointer-events-none" />
  </>
);

/** The clock as it stands while the game is held. */
export const HeldClock = () => {
  const r = useResource(Rally);
  return <Strip class="-skew-x-12" label={t("hud.time")} value={stopwatch((r()?.clock ?? 0) + (r()?.penalty ?? 0))} />;
};

// Project-owned screen routes opened with showScreen(world, name).
export default { result: Result } as Record<string, () => UiChild>;
