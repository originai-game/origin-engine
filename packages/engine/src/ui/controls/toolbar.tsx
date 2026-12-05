import { Text, createSpatialNav, definePrimitive, type HostProps, type UiChild } from "@origingame/engine/ui";
import { Button } from "./button";
import { Toggle } from "./toggle";

/**
 * The toolbar's primitive (ui-sdk's `toolbarPrimitive`): `Root` (role
 * toolbar, one stop of Tab at the item the focus last left; the arrows
 * and the d-pad move among its items, a `ToggleGroup`'s inside it
 * included, without pressing them, by `createSpatialNav`) and `Separator`.
 */
export const ToolbarPrimitive = definePrimitive({
  name: "Toolbar",
  state: () => ({}),
  api: () => createSpatialNav({ oneStop: true }),
  slots: (slot) => ({
    root: slot({ pack: "frame", role: "toolbar", class: "flex-wrap @Layout.text", use: (api) => [api.region] }),
    separator: slot({ role: "separator" }),
  }),
});

export interface ToolbarProps extends HostProps {
  /** What screen readers call the toolbar ("Formatting"), when a screen has more than one. */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its `Button`s, `Toggle`s, `ToggleGroup`s and `ToolbarSeparator`s. */
  children?: any;
}

/**
 * Gives the player a row of related buttons and toggles (replay controls, a palette of tools) that the arrows and d-pad move along as one stop.
 * A bar of controls (NSH base's `Toolbar`: a player's transport, a palette
 * of tools), the `ToolbarPrimitive` dressed by the pack (`Toolbar.frame`).
 *
 * Also known as: tool bar, action bar, button bar, controls row, transport controls, tool palette.
 */
export function Toolbar(props: ToolbarProps): UiChild {
  return <ToolbarPrimitive.Root {...props} />;
}

/**
 * Shows the player where one run of a toolbar's controls ends and the next begins.
 * A line between runs of a toolbar's items (`Toolbar.separator`), never a focus stop.
 *
 * Also known as: toolbar divider, separator, divider, toolbar rule.
 */
export function ToolbarSeparator(props: { /** Classes after its own (a margin). */ class?: string | undefined }): UiChild {
  return <ToolbarPrimitive.Separator class={props.class} />;
}

const press = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ToolbarProps>> = {
  default: {
    label: "Replay",
    children: () => [
      <Button variant="ghost" size="sm" onPress={press}><Text>Rewind</Text></Button>,
      <Button variant="ghost" size="sm" onPress={press}><Text>Pause</Text></Button>,
      <ToolbarSeparator />,
      <Toggle pressed onPressedChange={press}><Text>Slow</Text></Toggle>,
    ],
  },
};
