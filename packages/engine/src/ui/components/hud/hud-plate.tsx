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
   * minimal: nothing under the figures, stage type on the scene (ammo,
   * judgements, compass); tactical: the pack's scrim fading away from the
   * docked edge, for readouts with words (objectives, status); ribbon: a
   * compact scrim strip as wide as its contents (feeds, resources, timers);
   * emblem: a portrait-led readout with nothing under it (vitals). Default
   * tactical.
   */
  variant?: HudPlateVariant | undefined;
  /** A lit edge: start (on the docked side: the end when docked at an end), end, top, or glow (the start edge glowing); none draws no edge. Default none. */
  accent?: HudPlateAccent | undefined;
  /** The accent's colour role: accent, danger, warn, gold, ally or foe; unused while accent is none. Default accent (the HUD's own accent). */
  tone?: HudPlateTone | undefined;
  /**
   * The screen side it is docked on, which the pack's ground fades away from
   * and lights toward: start, end or center. Default: its dock's zone (a
   * `*-end` zone is end, a centre column center), else start.
   */
  side?: "start" | "end" | "center" | undefined;
  /** A tighter room inside; a dock's compact rule sets it too. Default false. */
  compact?: boolean | undefined;
  /** Lays its children in a row (the ribbon's and emblem's default) rather than a column. */
  row?: boolean | undefined;
  /** The plate's accessibility role (group, status, timer); absent is none. */
  role?: string | undefined;
  /** What a screen reader calls the plate; absent is none. */
  label?: string | undefined;
  /** Extra classes, last on the plate. */
  class?: string | undefined;
  /** The readout laid on it: captions, figures, bars. */
  children?: UiChild;
}

/**
 * Holds one in-play HUD readout (ammo, a timer, an objective, vitals) over
 * the scene on the theme's ground, with an optional lit edge; it lays out
 * whatever it is given. The shared ground of an in-play HUD readout: a scene-first sibling of
 * Panel. Its room is `Hud.plate.<variant>`; its look is a separate ground
 * layer under the content (`Hud.ground.<variant>`: none, or a scrim fading
 * into the scene away from the docked edge), so a pack can redress it while
 * the figures on it stay upright. Every theme dresses every HUD
 * readout this way; the component only lays its content. Read only.
 *
 * Also known as: hud panel, hud frame, hud backing, readout panel, hud box, overlay panel.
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

export interface HudGroundProps {
  /** minimal, tactical, ribbon or emblem, as HudPlate's. Default tactical. */
  variant?: HudPlateVariant | undefined;
  /** The screen side it fades away from: start, end or center. Default start. */
  side?: "start" | "end" | "center" | undefined;
  /** Extra classes, last on the ground. */
  class?: string | undefined;
}

/**
 * The theme's backing behind a HUD readout that lays out its own room,
 * without the readout's padding or edge. A HUD readout's ground alone
 * (`Hud.ground.<variant>`): absolutely under its parent's content, never
 * taking input.
 *
 * Also known as: hud background, readout backdrop, hud shade, hud underlay, backing layer.
 */
export function HudGround(props: HudGroundProps) {
  const variant = (): string => props.variant ?? "tactical";
  return (
    <View
      class={`absolute inset-0 pointer-events-none ${packClass("Hud", "ground")} ${packClass("Hud", "ground", variant())} ${props.class ?? ""}`}
      data-end={props.side === "end"}
      data-center={props.side === "center"}
    />
  );
}

export interface HudLabelProps {
  /** Extra classes, last on the text. */
  class?: string | undefined;
  /** The caption's words. */
  children?: UiChild;
}

/**
 * Names what a HUD figure counts (AMMO, WAVE, LAP), as the readout's small
 * uppercase caption.
 *
 * Also known as: hud caption, readout label, stat label, hud title, small caps label.
 */
export function HudLabel(props: HudLabelProps) {
  return <Text class={`whitespace-nowrap ${packClass("Hud", "label")} ${props.class ?? ""}`}>{props.children}</Text>;
}

export interface HudCounterProps {
  /** Extra classes, last on the text. */
  class?: string | undefined;
  /** The figure, already formatted (12,480). */
  children?: UiChild;
}

/**
 * Shows a HUD readout's main number (score, gold, wave, rounds), in its
 * headline figure: tabular, so it never jitters as it counts.
 *
 * Also known as: hud number, score counter, big number, stat value, readout figure, counter text.
 */
export function HudCounter(props: HudCounterProps) {
  return <Text class={`whitespace-nowrap ${packClass("Hud", "counter")} ${props.class ?? ""}`}>{props.children}</Text>;
}

export interface HudDividerProps {
  /** Extra classes, last on the line (a margin). */
  class?: string | undefined;
}

/**
 * Separates two groups on a HUD strip (wave from gold, a caption from its
 * time), as a hairline between them.
 *
 * Also known as: separator, hud separator, divider line, hairline, rule.
 */
export function HudDivider(props: HudDividerProps) {
  return <View class={`@Layout.content ${packClass("Hud", "divider")} ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<HudPlateProps>> = {
  tactical: { variant: "tactical", accent: "start", children: () => [<HudLabel>Objective</HudLabel>, <Text class={`text-lg font-semibold ${packClass("Hud", "text")}`}>Hold the relay until extraction</Text>] },
  minimal: { variant: "minimal", children: () => [<HudLabel>Score</HudLabel>, <HudCounter>12,480</HudCounter>] },
  ribbon: { variant: "ribbon", children: () => [<HudLabel>Wave</HudLabel>, <HudCounter>7</HudCounter>, <HudDivider />, <HudLabel>Gold</HudLabel>, <HudCounter>2,310</HudCounter>] },
  emblem: { variant: "emblem", accent: "top", tone: "gold", children: () => [<HudLabel>Level</HudLabel>, <HudCounter>42</HudCounter>] },
  danger: { variant: "tactical", accent: "glow", tone: "danger", children: () => [<HudLabel>Hull breach</HudLabel>, <HudCounter>14%</HudCounter>] },
};
