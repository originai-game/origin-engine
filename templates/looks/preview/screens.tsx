import { og, type World } from "@origingame/engine";
import { Show, Text, View, mount, setSkin, useStore, type Skin } from "@origingame/engine/ui";
import { MenuEntry, MenuList, QuestTracker, Readout, SafeFrame } from "@origingame/engine/ui/controls";

const SKIN: Skin = {
  parts: {
    ground: { class: "bg-gradient-to-r from-shade/90 to-transparent" },
    title: { class: "font-display text-5xl text-fg-strong" },
  },
};

const page = (world: World) => og.ui.scope(world, "look-review").writable("page", "play");

export function screen(world: World, args: readonly string[]) {
  page(world).set(args[0] ?? "play");
}

export function reviewUi(world: World) {
  setSkin(world, SKIN);
  mount(world, () => {
    const shown = useStore(page(world));
    const results = () => shown() === "results";
    return (
      <SafeFrame>
        <Show when={shown() === "play"} fallback={
          <View part="ground" class="absolute inset-0 justify-center items-start ps-10 gap-y-6">
            <Text role="heading" level={1} part="title">{results() ? "Valley explored" : "Lantern Valley"}</Text>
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
          <View class="absolute inset-x-0 top-0 flex-row items-start justify-between p-5">
            <QuestTracker currentOnly quest={{ title: "Lantern Valley", objectives: [{ id: "path", text: "Find the path through the valley" }] }} />
            <Readout label="Lantern shards" value={7} />
          </View>
        </Show>
      </SafeFrame>
    );
  }, {}, { layer: "hud" });
}
