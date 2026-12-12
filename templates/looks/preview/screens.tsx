import { og, type World } from "@origingame/engine";
import { Show, Text, View, mount, useStore } from "@origingame/engine/ui";
import { HudRail, MenuEntry, MenuList, QuestTracker, Readout, SafeFrame } from "@origingame/engine/ui/controls";

const page = (world: World) => og.ui.scope(world, "look-review").writable("page", "play");

export function screen(world: World, args: readonly string[]) {
  page(world).set(args[0] ?? "play");
}

export function reviewUi(world: World) {
  mount(world, () => {
    const shown = useStore(page(world));
    const results = () => shown() === "results";
    return (
      <SafeFrame>
        <Show when={shown() === "play"} fallback={
          <View class="absolute inset-0 justify-center items-start ps-10 gap-y-6 bg-gradient-to-r from-shade/90 to-transparent">
            <Text role="heading" level={1} class="font-display text-5xl text-fg-strong">{results() ? "Valley explored" : "Lantern Valley"}</Text>
            <Show when={results()}>
              <View class="flex-row gap-x-8">
                <Readout label="Lantern shards" value={7} />
                <Readout label="Paths discovered" value={3} />
              </View>
            </Show>
            <MenuList label="Lantern Valley" class="pointer-events-auto">
              <MenuEntry id="play" autofocus label={results() ? "Play again" : "Start journey"} onPress={() => page(world).set("play")} />
            </MenuList>
          </View>
        }>
          <HudRail edge="top" end={() => <Readout label="Lantern shards" value={7} />}>
            <QuestTracker currentOnly quest={{ title: "Lantern Valley", objectives: [{ id: "path", text: "Find the path through the valley" }] }} />
          </HudRail>
        </Show>
      </SafeFrame>
    );
  }, {}, { layer: "hud" });
}
