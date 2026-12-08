import { og } from "@origingame/engine";
import { createSignal, For, Match, Switch, Text, View, type UiChild } from "@origingame/engine/ui";
import { Button, TextArea, TextField } from "@origingame/engine/ui/controls";

/** Test data: the box semantic-ui.test.ts reads back exactly through onLayout (`layout:11,17,123,47`). */
const LAYOUT_PROBE = { x: 11, y: 17, width: 123, height: 47 };

/** Pages driven by semantic-ui.test.ts, with game-owned callbacks made observable. */
export function SemanticCatalogue(props: { children: () => UiChild }) {
  const page = createSignal("loadout");
  const intent = createSignal("none");
  const editingAccount = createSignal(false);
  const holdDisabled = createSignal(false);
  const confirmations = createSignal(0);
  const confirm = (kind: string) => {
    confirmations.set(confirmations() + 1);
    intent.set(`${kind}:${confirmations()}`);
  };
  return (
    <View
      class="absolute inset-0 p-4 gap-2"
      role="group"
      label="Semantic catalogue"
      agentId="catalogue"
      agentActions="show disableHold scale"
      onAgent={(e) => {
        if (e.key === "show") { intent.set("none"); page.set(e.value); }
        if (e.key === "disableHold") holdDisabled.set(true);
        if (e.key === "scale") og.ui.configure(e.world, { unitScale: Number(e.value) });
      }}
    >
      <View class="grow shrink min-h-0">
        <Switch fallback={props.children()}>
          <Match when={page() === "layout"}>
            <View
              class="absolute opacity-0"
              style={{ left: `${LAYOUT_PROBE.x}px`, top: `${LAYOUT_PROBE.y}px`, width: `${LAYOUT_PROBE.width}px`, height: `${LAYOUT_PROBE.height}px` }}
              onLayout={(e) => {
                const b = e.bounds;
                if (b) intent.set(`layout:${b.x},${b.y},${b.width},${b.height}`);
              }}
            />
          </Match>
          <Match when={page() === "buttons"}>
            <Button id="plain-button" onPress={() => intent.set("button")}><Text>Continue</Text></Button>
            <Button id="icon-button" label="Mute" onPress={() => intent.set("icon")}><Text>Mute</Text></Button>
            <For each={["0037", "false", "null", ' "quoted" ']}>
              {(label) => <View role="button" label={label()} valueText={label()} onPress={() => intent.set(label())}><Text>{label()}</Text></View>}
            </For>
          </Match>
          <Match when={page() === "holds"}>
            <Button hold={0.6} label="Hold checkpoint" onPress={() => confirm("button")}><Text>Hold checkpoint</Text></Button>
            <Button hold={0.6} label="Delete save" disabled={holdDisabled()} onPress={() => confirm("delete")}><Text>Delete save</Text></Button>
          </Match>
          <Match when={page() === "fields"}>
            <TextField
              id="pilot"
              label="Pilot"
              defaultValue="Nyx"
              maxLength={8}
              required
              onValueChange={(value, details) => intent.set(`${details.source}:${value}`)}
              onSubmit={() => intent.set("submit:pilot")}
            />
            <TextField
              id="locked-field"
              label="Server"
              defaultValue="eu-west"
              disabled
              onValueChange={(value) => intent.set(`disabled:${value}`)}
            />
            <TextField
              id="readonly-field"
              label="Account"
              defaultValue="0037"
              readOnly={!editingAccount()}
              onValueChange={(value, details) => intent.set(`${details.source}:${value}`)}
            />
            <Button onPress={() => editingAccount.set(true)}><Text>Edit account</Text></Button>
            <TextArea id="notes" label="Notes" defaultValue="Meet at dawn." required invalid />
          </Match>
        </Switch>
      </View>
      <Text role="status" label="Last intent" valueText={intent()}>{intent()}</Text>
    </View>
  );
}
