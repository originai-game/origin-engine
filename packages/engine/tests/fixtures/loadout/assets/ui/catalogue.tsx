import { og } from "@origingame/engine";
import { createSignal, For, Match, Show, Switch, Text, View, type UiChild, type UiEvent, type ViewportValue } from "@origingame/engine/ui";
import { Button, IconButton, TextArea, TextField } from "@origingame/engine/ui/controls";
import { ActionButton, AmmoCounter, FlowChartPanel, HoldButton, MinimapView, NodeGraph, LevelPath, QtePrompt, QuestJournal, WorldMap, TouchControls } from "@origingame/engine/ui/game";
import { TacticalMap } from "../../../../../../../templates/ui-recipes/strategy/tactical-map.tsx";

/** Test data: the box semantic-ui.test.ts reads back exactly through onLayout (`layout:11,17,123,47`). */
const LAYOUT_PROBE = { x: 11, y: 17, width: 123, height: 47 };

/** Pages driven by semantic-ui.test.ts, with game-owned callbacks made observable. */
export function SemanticCatalogue(props: { children: () => UiChild }) {
  const page = createSignal("loadout");
  const intent = createSignal("none");
  const tracked = createSignal("crown");
  const editingAccount = createSignal(false);
  const holdDisabled = createSignal(false);
  const mapInput = createSignal<"all" | "ping" | "none">("all");
  const camera = createSignal({ x: 0.34, y: 0.38 });
  const pings = createSignal<{ id: string; x: number; y: number; label: string }[]>([]);
  const viewport = createSignal({ x: 0, y: 0, zoom: 1 });
  const viewportEnabled = createSignal(true);
  const touchDisabled = createSignal(false);
  const touchHidden = createSignal(false);
  const touchMounted = createSignal(true);
  const touchRemapped = createSignal(false);
  const touchModal = createSignal(false);
  const reload = createSignal(-1);
  const moveViewport = (_event: UiEvent, value: ViewportValue) => {
    viewport.set(value);
    intent.set(`viewport:${value.x},${value.y},${value.zoom}`);
  };
  const confirmations = createSignal(0);
  const confirm = (kind: string) => {
    confirmations.set(confirmations() + 1);
    intent.set(`${kind}:${confirmations()}`);
  };
  return (
    <View class="absolute inset-0 p-4 gap-2" role="group" label="Semantic catalogue" agentId="catalogue" agentActions="show disableHold scale sampleTouch touchDisabled touchHidden touchMounted touchRemapped touchModal reload"
      onAgent={(e) => {
        if (e.key === "show") { intent.set("none"); viewport.set({ x: 0, y: 0, zoom: 1 }); viewportEnabled.set(true); page.set(e.value); }
        if (e.key === "disableHold") holdDisabled.set(true);
        if (e.key === "scale") og.ui.configure(e.world, { unitScale: Number(e.value) });
        if (e.key === "touchDisabled") touchDisabled.set(e.value === "true");
        if (e.key === "touchHidden") touchHidden.set(e.value === "true");
        if (e.key === "touchMounted") touchMounted.set(e.value === "true");
        if (e.key === "touchRemapped") touchRemapped.set(e.value === "true");
        if (e.key === "touchModal") touchModal.set(e.value === "true");
        if (e.key === "reload") reload.set(Number(e.value));
        if (e.key === "sampleTouch") {
          const vector = og.input.actionVector(e.world, e.value);
          const state = og.input.action(e.world, e.value);
          intent.set(`${vector.x.toFixed(3)},${vector.y.toFixed(3)}:${state?.down}:${state?.held}`);
        }
      }}>
      <View class="grow shrink min-h-0">
        <Switch fallback={props.children()}>
          <Match when={page() === "ammo"}>
            <AmmoCounter weapon="Wren Revolver" magazine={0} capacity={6} reserve={42} reloading={reload()} />
          </Match>
          <Match when={page() === "touch"}>
            <View class={touchHidden() ? "hidden" : "flex-col gap-4"}>
              <Switch><Match when={touchMounted()}>
                <View class="relative h-7xl">
                  <TouchControls id="thumbs" move={touchRemapped() ? "touch-remap" : "touch-move"} look="touch-look" fixedStick always deadZone={0.2} disabled={touchDisabled()}
                    actions={[{ id: "fire", action: "touch-fire", label: "Fire", icon: "target", role: "primary" }]} />
                </View>
                <View class="relative h-7xl">
                  <TouchControls id="dpad" move="touch-pad" look="touch-drag" pad lookPad always disabled={touchDisabled()} />
                </View>
                <ActionButton id="standalone-fire" action="touch-fire" label="Alternate fire" icon="target" disabled={touchDisabled()} />
              </Match></Switch>
            </View>
            <Show when={touchModal()}>
              <View modal role="dialog" label="Touch barrier" class="absolute inset-0">
                <Button onPress={() => touchModal.set(false)}><Text>Close touch barrier</Text></Button>
              </View>
            </Show>
          </Match>
          <Match when={page() === "layout"}>
            <View class="absolute opacity-0" style={{ left: `${LAYOUT_PROBE.x}px`, top: `${LAYOUT_PROBE.y}px`, width: `${LAYOUT_PROBE.width}px`, height: `${LAYOUT_PROBE.height}px` }} onLayout={(e) => {
              const b = e.bounds;
              if (b) intent.set(`layout:${b.x},${b.y},${b.width},${b.height}`);
            }} />
          </Match>
          <Match when={page() === "buttons"}>
            <Button id="plain-button" onPress={() => intent.set("button")}><Text>Continue</Text></Button>
            <IconButton id="icon-button" label="Mute" icon="sound" onPress={() => intent.set("icon")} />
            <For each={["0037", "false", "null", ' "quoted" ']}>
              {(label) => <View role="button" label={label()} valueText={label()} onPress={() => intent.set(label())}><Text>{label()}</Text></View>}
            </For>
          </Match>
          <Match when={page() === "map"}>
            <MinimapView zone="Ashen Vale" markers={[{ id: "stairs", x: 0.5, y: 0.5, label: "Stairs", elevation: "above" }]}
              onPick={() => intent.set("pick")} />
          </Match>
          <Match when={page() === "strategy-map"}>
            <TacticalMap id="strategy-map" map={0} viewX={camera().x} viewY={camera().y} viewWidth={0.2} viewHeight={0.1}
              dots={[{ id: "keep", kind: "own", x: 0.22, y: 0.5, base: true, label: "Your keep" }]}
              pings={pings()}
              onNavigate={mapInput() === "all" ? (_e, at) => { camera.set(at); intent.set(`navigate:${at.x},${at.y}`); } : undefined}
              onPing={mapInput() !== "none" ? (_e, at) => { pings.set([{ id: "alarm", ...at, label: "East tower" }]); intent.set(`ping:${at.x},${at.y}`); } : undefined} />
            <Button onPress={() => mapInput.set(mapInput() === "all" ? "ping" : mapInput() === "ping" ? "none" : "all")}><Text>Cycle map input</Text></Button>
            <Button onPress={() => pings.set([])}><Text>Clear map pings</Text></Button>
          </Match>
          <Match when={page() === "graph" || page() === "world-map" || page() === "flow-chart"}>
            <Switch>
              <Match when={page() === "graph"}>
                <NodeGraph id="viewport" name="Skill graph" view={[0, 0, 360, 240]}
                  nodes={[{ id: "sword", x: 180, y: 120, label: "Sword", icon: "sword", state: "available", shape: "circle", team: "" }]} links={[]}
                  panX={viewport().x} panY={viewport().y} zoom={viewport().zoom} minZoom={0.5} maxZoom={2.5} panStep={32}
                  onViewportChange={viewportEnabled() ? moveViewport : undefined} onPick={(_e, id) => intent.set(`pick:${id}`)} />
              </Match>
              <Match when={page() === "world-map"}>
                <WorldMap id="viewport" map={0} here="" selected="abbey"
                  markers={[{ id: "abbey", kind: "quest", x: 0.5, y: 0.5, label: "Abbey" }, { id: "me", kind: "player", x: 0.3, y: 0.6, label: "You" }]}
                  panX={viewport().x} panY={viewport().y} zoom={viewport().zoom} minZoom={0.5} maxZoom={2.5} panStep={32}
                  onViewportChange={viewportEnabled() ? moveViewport : undefined} onChoose={(_e, id) => intent.set(`pick:${id}`)} />
              </Match>
              <Match when={page() === "flow-chart"}>
                <FlowChartPanel id="viewport" view={[0, 0, 360, 240]} nodes={[]} links={[]} selected="" detail="" canPlay={false}
                  panX={viewport().x} panY={viewport().y} zoom={viewport().zoom} minZoom={0.5} maxZoom={2.5} panStep={32}
                  onViewportChange={viewportEnabled() ? moveViewport : undefined} />
              </Match>
            </Switch>
            <Button onPress={() => viewportEnabled.set(!viewportEnabled())}><Text>Toggle viewport</Text></Button>
          </Match>
          <Match when={page() === "holds"}>
            <Button hold={0.6} label="Hold checkpoint" onPress={() => confirm("button")}><Text>Hold checkpoint</Text></Button>
            <HoldButton label="Delete save" duration={0.6} disabled={holdDisabled()} onConfirm={() => confirm("delete")} />
            <QtePrompt label="Brace gate" mode="hold" holdMs={600} remaining={0.6} onRespond={() => confirm("qte")} />
          </Match>
          <Match when={page() === "fields"}>
            <TextField id="pilot" label="Pilot" defaultValue="Nyx" maxLength={8} required
              onValueChange={(value, details) => intent.set(`${details.source}:${value}`)} onSubmit={() => intent.set("submit:pilot")} />
            <TextField id="locked-field" label="Server" defaultValue="eu-west" disabled
              onValueChange={(value) => intent.set(`disabled:${value}`)} />
            <TextField id="readonly-field" label="Account" defaultValue="0037" readOnly={!editingAccount()}
              onValueChange={(value, details) => intent.set(`${details.source}:${value}`)} />
            <Button onPress={() => editingAccount.set(true)}><Text>Edit account</Text></Button>
            <TextArea id="notes" label="Notes" defaultValue="Meet at dawn." required invalid />
          </Match>
          <Match when={page() === "quests"}>
            <QuestJournal title="Journal" groups={[{ id: "main", label: "Main quests", done: false }]} selected="crown"
              quests={[{ id: "crown", group: "main", name: "The Crown", summary: "", tracked: tracked() === "crown", fresh: false }, { id: "bell", group: "main", name: "The Bell", summary: "", tracked: tracked() === "bell", fresh: true }]}
              onChoose={(_e, id) => intent.set(`choose:${id}`)} onTrack={(_e, id) => { tracked.set(id ?? ""); intent.set(`track:${id}`); }} />
          </Match>
          <Match when={page() === "levels"}>
            <LevelPath selected="l1" chapters={[{ id: "c", label: "Meadow", earned: 0, total: 6 }]}
              levels={[{ id: "l1", chapter: "c", number: 1, state: "current", stars: 0, maxStars: 3, x: 0.5 }, { id: "l2", chapter: "c", number: 2, state: "locked", stars: 0, maxStars: 3, x: 0.5 }]}
              onChoose={(_e, id) => intent.set(`choose:${id}`)} onDetails={(_e, id) => intent.set(`details:${id}`)} />
          </Match>
        </Switch>
      </View>
      <Text role="status" label="Last intent" valueText={intent()}>{intent()}</Text>
    </View>
  );
}
