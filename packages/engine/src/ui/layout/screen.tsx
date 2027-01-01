import { Show, View, useStore, useWorld, type Accessor, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { SafeFrame } from "./safe-frame";
import type { ScreenStack } from "./screen-stack";

/** The top screen of a stack, followed as it changes: `const screen = useScreen(screens)`, then `<Show when={screen() === "playing"}>` round a HUD. */
export function useScreen<Name extends string>(stack: ScreenStack<Name>): Accessor<Name> {
  const names = useStore(stack.stores(useWorld()).stack);
  return () => (names().at(-1) ?? stack.states[0].initial) as Name;
}

export interface ScreenProps {
  /** The game's screen stack (defineScreenStack). */
  stack: ScreenStack<string>;
  /** The screen this draws: shown while it is the top of the stack, entering and leaving by its rule's transition. Under a screen pushed over it (the settings over a pause menu) it stays made but hidden, so it comes back with its focus where it was. */
  name: string;
  /** Lays the skin's part `scrim` over the scene behind it, which dims it: a pause menu over the held world. */
  scrim?: boolean | undefined;
  /** Drawn behind the content across the whole screen, outside the safe area: key art, a gradient. */
  backdrop?: UiChild | (() => UiChild) | undefined;
  /** Runs on the back action (Escape, the gamepad's B) and on the gamepad's Start while the screen has the focus: a pause menu resumes. */
  onBack?: ((e: UiEvent) => void) | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Classes for the safe-area container the children are laid out in (`items-center justify-center`, `justify-end p-8`). */
  class?: string | undefined;
  /** Child UI elements: the screen's content, inside the safe area. */
  children?: UiChild;
}

/**
 * One screen of a screen stack, filling the display while it is the top: it
 * owns the focus (a modal group that remembers where the focus was), keeps
 * its content inside the safe area and plays the screen's transition. What is
 * laid out larger than the safe area, as a screen drawn for a monitor is on a
 * phone, is drawn smaller until it fits, down to 0.7, and scrolls past that, from its top and its first piece;
 * `phone:` and `phone-portrait:` classes give a phone a layout of its own.
 * What is `absolute` in it takes no part. It gives
 * the screen no look: `og brief uiScreen` starts the game's own and says how to
 * build it.
 *
 * ```tsx
 * <Screen stack={screens} name="paused" scrim class="items-start justify-center ps-8" onBack={() => screens.request(world, "go", "playing")}>
 *   <MenuList label={t("menu.paused")}>
 *     <MenuEntry id="resume" label={t("menu.resume")} autofocus onPress={() => screens.request(world, "go", "playing")} />
 *   </MenuList>
 * </Screen>
 * ```
 *
 * Also known as: title screen, pause screen, pause menu screen, game over screen, results screen, full-screen menu, screen host, menu screen
 */
export function Screen(props: ScreenProps): UiChild {
  const names = useStore(props.stack.stores(useWorld()).stack);
  const top = () => names().at(-1) === props.name;
  return (
    <Show when={names().includes(props.name)}>
      {() => {
        // Read once per showing, so a slot's nodes are made when the screen is.
        const backdrop = typeof props.backdrop === "function" ? props.backdrop() : props.backdrop;
        const back = props.onBack;
        return (
          <View
            modal
            focusGroup="stop"
            focusMemory
            label={props.label}
            onAction={back === undefined ? undefined : { back, start: back }}
            class={`${top() ? "absolute inset-0" : "hidden"} pointer-events-auto ${props.stack.transitionClass(props.name)}`}
          >
            <Show when={props.scrim}><View part="scrim" class="absolute inset-0 pointer-events-none" /></Show>
            {backdrop}
            <SafeFrame shrinkTo={0.7} class={`pointer-events-auto ${props.class ?? ""}`}>{props.children}</SafeFrame>
          </View>
        );
      }}
    </Show>
  );
}
