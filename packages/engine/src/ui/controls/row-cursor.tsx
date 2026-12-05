import { Show, View, packClass, type UiChild } from "@origingame/engine/ui";

export interface RowCursorProps {
  /** The row it is in is the current one. */
  when: boolean;
  /** The row ends something: the bar is the danger's. */
  danger?: boolean | undefined;
}

/**
 * The selection cursor of a list of rows (settings, save slots, bindings):
 * the pack's bar behind the current row (`MenuList.indicator`), the first
 * child of a `relative` row that sets `focusCursor`, so the bar is the one
 * mark of the focus. One is drawn at a time, so it travels from the row it
 * leaves to the one it takes (`Cursor.glide`).
 */
export function RowCursor(props: RowCursorProps): UiChild {
  return (
    <Show when={props.when}>
      <View class={`${packClass("MenuList", "indicator", props.danger ? "danger" : undefined)} glide-row ${packClass("Cursor", "glide")}`} />
    </Show>
  );
}

export const ground = "veil";

export const fixtures: Record<string, Partial<RowCursorProps>> = {
  default: { when: true },
};
