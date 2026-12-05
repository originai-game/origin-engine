import type { CommandHandler, FactsFn, GameDesc, StartFn, World } from "@origingame/engine";
import type { UiChild } from "@origingame/engine/ui";

/** A gameplay kit: what src/main.ts adds to the shell's og.game. */
export interface KitDef {
  /** Its resources (GameDesc.resources). */
  readonly resources: NonNullable<GameDesc["resources"]>;
  /** Its systems, run after the shell's (GameDesc.systems). */
  readonly systems: NonNullable<GameDesc["systems"]>;
  /** Builds its world before the shell captures New game's reset point (GameDesc.start). */
  readonly start: StartFn;
  /** Its commands, beside the shell's (GameDesc.commands). */
  readonly commands: Readonly<Record<string, CommandHandler>>;
  /** What a playtest's `expect:state:` reads (GameDesc.facts). */
  readonly facts: FactsFn;
}

/** A kit's HUD: what the shell shows while playing. */
export interface KitHud {
  /** The HUD over the scene. */
  readonly render: (world: World) => UiChild;
  /** On-screen controls for the stage's touch lane; left out, none. */
  readonly touch?: (world: World) => UiChild;
}

/** The kit as written: its own commands and facts keep their types for a game that adds to them. */
export const defineKit = <K extends KitDef>(kit: K): K => kit;

export const defineKitHud = (hud: KitHud): KitHud => hud;
