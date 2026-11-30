import type { UiReadable } from "@origingame/engine";
import { Show, Text, useStore, View, type UiChild } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { StatBar } from "@origingame/engine/ui/components/hud/stat-bar.tsx";

// Called under the connected shell's playing HudStage, never a second mount.
export function playingHud<T>(presentation: UiReadable<T>, render: (state: () => T) => UiChild) {
  return render(useStore(presentation));
}

export function HudHint(props: { children: UiChild; class?: string }) {
  return <HudDock slot="hint" fallbackZone="bottom-center" class={`w-full max-w-pane-lg ${props.class ?? ""}`}>
    <View class="@container w-full p-3 bg-surface rounded-panel">
      <Text class="text-caption text-fg-muted">{props.children}</Text>
    </View>
  </HudDock>;
}

export function HudOutcome(props: { text: string; class?: string }) {
  return <Show when={props.text !== ""}>
    <HudDock slot="outcome" fallbackZone="floating" class={`items-center justify-center pointer-events-none ${props.class ?? ""}`}>
      <View class="@container @Layout.pane w-full max-w-pane-sm max-h-full items-center p-4 bg-surface rounded-panel" role="status">
        <Text class="text-title text-center font-bold">{props.text}</Text>
        <Text class="text-caption text-center text-fg-muted">New game to play again.</Text>
      </View>
    </HudDock>
  </Show>;
}

export function HudMeter(props: { label: string; value: number; max: number; class?: string }) {
  return <View class={`@container w-full max-w-full gap-y-1 ${props.class ?? ""}`}>
    <Text class="text-caption font-semibold">{props.label}</Text>
    <StatBar name={props.label} value={props.value} max={props.max} kind="stamina" bare />
  </View>;
}
