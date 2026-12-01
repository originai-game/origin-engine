import { Show, Text, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { Dialog } from "../controls/dialog";
import "./confirm.en.strings.ts";

export interface ConfirmProps {
  /** Shown; the game writes it false to close (onCancel does on a dismissal). */
  open?: boolean;
  /** Its question, the dialog's heading and accessible name. */
  title: string;
  /** What follows from it; empty: none. */
  body: string;
  /** The confirming button's words (Quit, Delete). */
  confirm: string;
  /** The cancelling button's words. */
  cancel: string;
  /** Confirming destroys something: the confirm button is the danger variant. */
  danger?: boolean;
  /** Classes after the dialog layer's own, on its root. */
  class?: string | undefined;
  /** The cancel event, with the row's key where it comes from a row. */
  onCancel?: (e: UiEvent, key?: string) => void;
  /** The confirm event, with the row's key where it comes from a row. */
  onConfirm?: (e: UiEvent, key?: string) => void;
}

/**
 * A confirmation dialog on its own panel over the pack's scrim, which dims
 * the screen while the panel pops in: the question as its heading, what
 * follows from it, and Cancel and Confirm (the danger variant when
 * confirming destroys something). The game closes it.
 */
export function Confirm(props: ConfirmProps) {
  const cancel = (e: UiEvent) => props.onCancel?.(e);
  return (
    <Dialog
      open={props.open === true}
      role="alertdialog"
      title={props.title}
      description={props.body}
      onClose={cancel}
      class={props.class}
      actions={() => [
        <Button class="@Layout.text max-w-full py-2" onPress={cancel} autofocus>
          <Text class="whitespace-normal">{props.cancel}</Text>
        </Button>,
        <Button variant={props.danger ? "danger" : "primary"} class="@Layout.text max-w-full py-2" onPress={(e) => props.onConfirm?.(e)}>
          <Text class="whitespace-normal">{props.confirm}</Text>
        </Button>,
      ]}
    >
      <Show when={props.danger}>
        <View class="flex-row items-center gap-x-2 px-3 py-2 rounded-card bg-danger-surface inset-ring-hairline inset-ring-danger-border text-xs font-bold tracking-label uppercase text-danger">
          <View class="rotate-45 bg-danger size-dot @Layout.content" />
          <Text>{t("screen.confirm.undone")}</Text>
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
