import { Show, Text, View, packClass, type UiChild } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";

/** How much of a frame a HUD readout wears over the scene. */
export type HudPlateVariant = "minimal" | "tactical" | "ribbon" | "emblem";
/** Where its lit accent edge sits, if anywhere. */
export type HudPlateAccent = "none" | "start" | "end" | "top" | "glow";
/** The accent edge's role colour. */
export type HudPlateTone = "accent" | "danger" | "warn" | "gold" | "ally" | "foe";

export interface HudPlateProps {
  /**
   * minimal: no frame, only a soft shade under the figures (boss health,
   * judgements, compass); tactical: a light glass plate in the pack's
   * corner and marks (ammo, radar, status); ribbon: a compact strip as wide
   * as its contents (resources, queues, timers); emblem: a portrait-led
   * plate for vitals. Default tactical.
   */
  variant?: HudPlateVariant | undefined;
  /** A lit edge on one side, or a glow round the plate. Default none. */
  accent?: HudPlateAccent | undefined;
  /** The accent's colour role. Default accent (the HUD's own accent). */
  tone?: HudPlateTone | undefined;
  /**
   * The screen side it is docked on, which the pack's ground fades away from
   * and lights toward: start, end or center. Default: its dock's zone (a
   * `*-end` zone is end, a centre column center), else start.
   */
  side?: "start" | "end" | "center" | undefined;
  /** A tighter room inside; a dock's compact rule sets it too. */
  compact?: boolean | undefined;
  /** Lays its children in a row (the ribbon's and emblem's default) rather than a column. */
  row?: boolean | undefined;
  role?: string | undefined;
  label?: string | undefined;
  /** Extra classes, last on the plate. */
  class?: string | undefined;
  children?: UiChild;
}

/**
 * The shared ground of an in-play HUD readout: a scene-first sibling of
 * Panel. Its room is `Hud.plate.<variant>`; its look is a separate ground
 * layer under the content (`Hud.ground.<variant>`), so a pack can skew it,
 * cut it, fade it into the scene away from the docked edge and trim it with
 * light, while the figures on it stay upright. Every theme dresses every HUD
 * readout this way; the component only lays its content. Read only.
 */
export function HudPlate(props: HudPlateProps) {
  const slot = useDockedHudSlot();
  const variant = () => props.variant ?? "tactical";
  const accent = () => props.accent ?? "none";
  /** The lit edge's variant, a run-time name. */
  const edge = (): string => accent();
  const compact = () => props.compact === true || slot?.().compact === true;
  const row = () => props.row ?? (variant() === "ribbon" || variant() === "emblem");
  const side = () => {
    if (props.side) return props.side;
    const zone = slot?.().zone ?? "";
    return zone.endsWith("-end") ? "end" : zone === "center" || zone.endsWith("-center") ? "center" : "start";
  };
  return (
    <View
      class={`@container/hud-plate group/hud-plate relative min-w-0 max-w-full ${row() ? "flex-row items-center" : "flex-col"} ${packClass("Hud", "plate")} ${packClass("Hud", "plate", variant())} ${compact() ? packClass("Hud", "plate", "compact") : ""} ${props.class ?? ""}`}
      data-compact={compact()}
      data-accent={accent() !== "none" ? accent() : undefined}
      data-end={side() === "end"}
      data-center={side() === "center"}
      role={props.role}
      label={props.label}
    >
      <HudGround variant={variant()} side={side()} />
      <Show when={accent() !== "none"}>
        <View class={`absolute pointer-events-none ${packClass("Hud", "accent")} ${packClass("Hud", "accent", edge())} ${packClass("Hud", "tone", props.tone ?? "accent")}`} />
      </Show>
      {props.children}
    </View>
  );
}

/**
 * A HUD readout's ground alone (`Hud.ground.<variant>`), for a part that lays
 * its own room: absolutely under its parent's content, never taking input.
 */
export function HudGround(props: { variant?: HudPlateVariant | undefined; side?: "start" | "end" | "center" | undefined; class?: string | undefined }) {
  const variant = (): string => props.variant ?? "tactical";
  return (
    <View
      class={`absolute inset-0 pointer-events-none ${packClass("Hud", "ground")} ${packClass("Hud", "ground", variant())} ${props.class ?? ""}`}
      data-end={props.side === "end"}
      data-center={props.side === "center"}
    />
  );
}

/** A HUD readout's small uppercase caption (AMMO, WAVE, LAP). */
export function HudLabel(props: { class?: string | undefined; children?: UiChild }) {
  return <Text class={`whitespace-nowrap ${packClass("Hud", "label")} ${props.class ?? ""}`}>{props.children}</Text>;
}

/** A HUD readout's headline figure: tabular, so it never jitters as it counts. */
export function HudCounter(props: { class?: string | undefined; children?: UiChild }) {
  return <Text class={`whitespace-nowrap ${packClass("Hud", "counter")} ${props.class ?? ""}`}>{props.children}</Text>;
}

/** A hairline between a HUD strip's groups. */
export function HudDivider(props: { class?: string | undefined }) {
  return <View class={`@Layout.content ${packClass("Hud", "divider")} ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<HudPlateProps>> = {
  tactical: { variant: "tactical", accent: "start", children: () => [<HudLabel>Objective</HudLabel>, <Text class="text-sm font-semibold text-fg">Hold the relay until extraction</Text>] },
  minimal: { variant: "minimal", children: () => [<HudLabel>Score</HudLabel>, <HudCounter>12,480</HudCounter>] },
  ribbon: { variant: "ribbon", children: () => [<HudLabel>Wave</HudLabel>, <HudCounter>7</HudCounter>, <HudDivider />, <HudLabel>Gold</HudLabel>, <HudCounter>2,310</HudCounter>] },
  emblem: { variant: "emblem", accent: "top", tone: "gold", children: () => [<HudLabel>Level</HudLabel>, <HudCounter>42</HudCounter>] },
  danger: { variant: "tactical", accent: "glow", tone: "danger", children: () => [<HudLabel>Hull breach</HudLabel>, <HudCounter>14%</HudCounter>] },
};
