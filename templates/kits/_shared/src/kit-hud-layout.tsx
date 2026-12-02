import { Text, View } from "@origingame/engine/ui";
import { StatBar } from "@origingame/engine/ui/components/hud/stat-bar.tsx";

export function HudMeter(props: { label: string; value: number; max: number; class?: string }) {
  return <View class={`@container w-full max-w-full gap-y-1 ${props.class ?? ""}`}>
    <Text class="text-caption font-semibold">{props.label}</Text>
    <StatBar name={props.label} value={props.value} max={props.max} kind="stamina" bare />
  </View>;
}
