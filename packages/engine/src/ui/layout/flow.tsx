import { View, packClass, type HostProps } from "@origingame/engine/ui";

/** In-flow column with the pack's density-scaled `Layout.stack` spacing. */
export function Stack(props: HostProps) {
  return <View {...props} class={`${packClass("Layout", "stack")} ${props.class ?? ""}`} />;
}

/** Wrapping row with the pack's density-scaled `Layout.inline` spacing. */
export function Inline(props: HostProps) {
  return <View {...props} class={`${packClass("Layout", "inline")} ${props.class ?? ""}`} />;
}

/** Intrinsic grid with shared spacing and content-sized implicit rows. Supply column/container-query classes for its arrangement. */
export function Grid(props: HostProps) {
  return <View {...props} class={`${packClass("Layout", "grid")} ${packClass("Layout", "content")} gap-lg ${props.class ?? ""}`} />;
}

/** Full-parent overlay. Its content owns positioning; HUD docking uses HudStage. */
export function Overlay(props: HostProps) {
  return <View {...props} class={`${packClass("Layout", "overlay")} ${props.class ?? ""}`} />;
}
