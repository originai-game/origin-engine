import { Icon, Show, Text, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { Dialog } from "../controls/dialog";
import "./confirm.en.strings.ts";

export interface ConfirmProps {
  /** Shown; default false. The game writes it false to close it (onCancel fires on a dismissal). */
  open?: boolean;
  /** Its question, the dialog's heading and accessible name. */
  title: string;
  /** What follows from it, under the heading; empty: none. */
  body: string;
  /** The confirming button's words (Quit, Delete). */
  confirm: string;
  /** The cancelling button's words. */
  cancel: string;
  /** Confirming destroys something: the confirm button is the danger variant. */
  danger?: boolean;
  /** Classes after the dialog layer's own, on its root. */
  class?: string | undefined;
  /** Fires on Cancel, its close button, Escape, `back` or a press on the scrim; the key is never given. */
  onCancel?: (e: UiEvent, key?: string) => void;
  /** Fires when Confirm is pressed; the key is never given. */
  onConfirm?: (e: UiEvent, key?: string) => void;
}

/**
 * Asks the player to confirm or cancel one action, such as quitting or
 * deleting a save: given the question, what follows from it and the two
 * buttons' words. A dialog on its own panel over the pack's scrim, which
 * dims the screen while the panel pops in: the question as its heading,
 * what follows from it, and Cancel and Confirm (the danger variant, with a
 * cannot-be-undone warning, when confirming destroys something). Cancel
 * has first focus. The game closes it.
 *
 * Also known as: confirmation dialog, are you sure prompt, yes no prompt, alert dialog, quit prompt, delete prompt.
 */
export function Confirm(props: ConfirmProps) {
  const cancel = (e: UiEvent) => props.onCancel?.(e);
  return (
    <Dialog
      open={props.open === true}
      role="alertdialog"
      size="lg"
      title={props.title}
      description={props.body}
      onClose={cancel}
      class={props.class}
      actions={() => [
        <Button variant="ghost" size="lg" action="cancel" class="@Layout.text max-w-full" onPress={cancel} autofocus>
          <Text class="whitespace-normal">{props.cancel}</Text>
        </Button>,
        <Button variant={props.danger ? "danger" : "primary"} size="lg" action="confirm" class="@Layout.text max-w-full min-w-4xl" onPress={(e) => props.onConfirm?.(e)}>
          <Text class="whitespace-normal">{props.confirm}</Text>
        </Button>,
      ]}
    >
      <Show when={props.danger}>
        <View class="flex-row items-center gap-x-md px-md py-sm corner-cut rounded-card bg-danger/15 inset-ring-regular inset-ring-danger/60 text-danger">
          <View class="size-control @Layout.content items-center justify-center clip-octagon bg-danger text-danger-fg">
            <Icon class="size-icon-lg" name="skull" />
          </View>
          <Text class="text-base font-bold">{t("screen.confirm.undone")}</Text>
        </View>
      </Show>
    </Dialog>
  );
}

export const fixtures: Record<string, Partial<ConfirmProps>> = {
  default: {"open":true,"title":"Quit to the menu?","body":"Progress since the last save is lost.","confirm":"Quit","cancel":"Keep playing","danger":true},
  overflow: {"open":true,"title":"Delete the save of the Ninefold Gate campaign for good?","body":"Chapter 7, 61 hours played, every companion and every item in the vault. This cannot be undone, and the cloud copy is deleted with it.","confirm":"Delete everything","cancel":"Keep the save","danger":true},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Confirm","cancel":"Cancel"} as const;
