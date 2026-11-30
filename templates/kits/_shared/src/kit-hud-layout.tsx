import type { UiReadable, World } from "@origingame/engine";
import { mount, Show, Text, useStore, View, type UiChild } from "@origingame/engine/ui";

// The entry passes the shell's existing view store. Register no second shell.
export function mountPlayingHud<T>(world: World, shellView: UiReadable<string>, presentation: UiReadable<T>, render: (state: () => T) => UiChild) {
  mount(world, () => {
    const view = useStore(shellView), state = useStore(presentation);
    return <Show when={view() === "playing"}>
      <View class="absolute inset-0 pointer-events-none text-fg">{render(state)}</View>
    </Show>;
  }, {}, { layer: "hud" });
}

export function HudHint(props: { children: UiChild }) {
  return <View class="absolute bottom-4 left-4 right-4 p-3 bg-surface rounded-panel">
    <Text class="text-caption text-fg-muted">{props.children}</Text>
  </View>;
}

export function HudOutcome(props: { text: string }) {
  return <Show when={props.text !== ""}>
    <View class="absolute top-1/2 left-4 right-4 items-center p-4 bg-surface rounded-panel" role="status">
      <Text class="text-title font-bold">{props.text}</Text>
      <Text class="text-caption text-fg-muted">New game to play again.</Text>
    </View>
  </Show>;
}

export function HudMeter(props: { label: string; value: number; max: number }) {
  const fraction = () => props.max > 0 ? Math.min(1, Math.max(0, props.value / props.max)) : 0;
  return <View class="gap-y-1 min-w-40" role="meter" label={props.label} valueMin={0} valueMax={props.max} valueNow={fraction() * props.max}>
    <Text class="text-caption font-semibold">{props.label}</Text>
    <View class="h-2 w-full bg-well rounded-control overflow-hidden">
      <View class="h-full bg-hud-accent" style={{ width: `${fraction() * 100}%` }} />
    </View>
  </View>;
}
