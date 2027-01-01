import { og, type World } from "@origingame/engine";
import { For, Image, Show, Text, TouchPrimitive, View, mount, setSkin, useStore, useWorld } from "@origingame/engine/ui";
import { AbilitySlot, Button, Hud, KeyHints, MenuEntry, MenuList, Screen, TouchButton, TouchPause, VirtualJoystick, defineScreenStack } from "@origingame/engine/ui/controls";

export const screens = defineScreenStack({
  id: "ui", state: "session", initial: "playing",
  screens: {
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], hud: true },
    driving: { world: "run", above: "hold", maps: ["session", "car"], hud: true },
    paused: { hud: false, maps: ["menu"] },
    title: { world: "run", hud: false, maps: ["menu"] },
  },
  pause: { from: "playing", open: "paused" },
});

/** Which HUD is up: `own` has touch controls of the game's, `bare` has none and no screen stack, `chosen` is given its actions and a skin that draws one of them, `dash` has a bar drawn for a monitor, `fight` a bar and a row of sockets too wide to stand side by side. */
export const mode = (world: World) => og.ui.scope(world, "ui-touch", { session: true }).writable("mode", "own");
/** How often the lamp was pressed. */
export const lit = (world: World) => og.ui.scope(world, "ui-touch", { session: true }).writable("lit", 0);

const Guard = () => <AbilitySlot id="guard" icon="base/ui/shield" name="Guard" action="guard" cooldown={3} cooldownMax={6} />;

function Play() {
  const world = useWorld();
  const now = useStore(mode(world));
  return (
    <>
      <Show when={now() === "own"}>
        <Hud stack={screens} bottomEnd={() => <Guard />} bottomStart={() => <KeyHints hints={[{ action: "strike", label: "Swing" }, { action: "tap", label: "Look closer" }]} />}
          touch={() => (
            <>
              <VirtualJoystick id="stick" action="rig.move" class="absolute start-8 bottom-6" />
              <TouchPrimitive.Root id="swing" kind="button" action="strike" label="Swing" class="absolute end-6 bottom-6 size-20 pointer-events-auto active:scale-90"><Image hidden src="base/ui/shield" class="size-full" /></TouchPrimitive.Root>
              <TouchPause label="Halt" class="absolute end-4 top-4" />
            </>
          )}>
          <Button id="lamp" label="Lamp" action="lamp" onPress={() => lit(world).update((n) => n + 1)} class="absolute end-40 top-1/2">Lamp</Button>
        </Hud>
      </Show>
      <Show when={now() === "bare"}><Hud bottomEnd={() => <Text>Distance</Text>} /></Show>
      <Show when={now() === "chosen"}><Hud stack={screens} look={false} bottomEnd={() => <Guard />} pause="Halt" move="rig.move" actions={[{ action: "horn", label: "Horn", icon: "base/ui/shield", button: "horn" }, { action: "tap", label: "Tap", icon: "base/ui/shield" }]} /></Show>
      <Show when={now() === "fight"}><Hud stack={screens} topEnd={() => <Text agentId="wave">Wave 1</Text>} bottomStart={() => <View agentId="life" class="flex-none w-[430px] h-9" />} bottomEnd={() => <View agentId="skills" class="flex-none w-[400px] h-20" />} /></Show>
      <Show when={now() === "dash"}><Hud stack={screens} topStart={() => <View agentId="fuel" class="flex-none w-[520px] h-10" />} topEnd={() => <Text>Lap 2</Text>} top={() => <View agentId="rival" class="flex-none w-[680px] h-8" />}
        touch={() => <><TouchButton action="gas" label="Gas" class="absolute end-4 bottom-4" /><TouchButton action="steer" value={-1} label="Left" class="absolute left-4 bottom-4" /><TouchButton action="steer" value={1} label="Right" class="absolute left-24 bottom-4" /></>} /></Show>
    </>
  );
}

/** A title with a name 168 px high over its menu, and a pause menu beside a card of all the player can do: a monitor's sizes. */
function Menus() {
  const world = useWorld();
  return (
    <>
      <Screen stack={screens} name="title" class="justify-center items-start ps-[7%]">
        <Text class="text-[168px] leading-[168px]">Ember</Text>
        <Text class="mt-7">The fire is still lit.</Text>
        <KeyHints class="absolute bottom-4 end-4" hints={[{ action: "confirm", label: "Choose" }]} />
        <MenuList label="Title" class="mt-12 gap-1">
          <For each={["start", "settings", "credits"]}>{(id) => <MenuEntry id={id()} label={id()} class="h-[52px]" autofocus={id() === "start"} />}</For>
        </MenuList>
      </Screen>
      <Screen stack={screens} name="paused" class="flex-row items-center justify-center gap-14">
        <MenuList label="Paused" class="w-[340px] gap-1">
          <For each={["resume", "again", "options", "leave"]}>{(id) => <MenuEntry id={id()} label={id()} class="h-[52px]" autofocus={id() === "resume"} onPress={() => id() === "resume" && screens.request(world, "back")} />}</For>
        </MenuList>
        <View class="w-[720px] px-9 py-8 gap-1.5">
          <For each={["Move", "Look", "Strike", "Guard", "Roll", "Run", "Drink", "Lock on", "Cast", "Call", "Map", "Pack"]}>{(what) => <Text class="h-7">{what()}</Text>}</For>
        </View>
      </Screen>
    </>
  );
}

export function mountUi(world: World): void {
  setSkin(world, { parts: { horn: { class: "rounded-full" } } });
  mount(world, Play, {});
  mount(world, Menus, {}, { layer: "menu" });
}
