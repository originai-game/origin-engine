// og.ui behaviors: ui-sdk's behavior layer (vercel-labs/ui, Apache-2.0,
// third_party/ui-sdk/LICENSE) on og-ui-next's focus, input and a11y, with
// the game behaviors ui-sdk lacks. Compose components from them with
// `definePrimitive` rather than ejecting a built-in or hand-writing focus.

export { definePrimitive } from "./primitive.ts";
export { TouchPrimitive } from "./touch.ts";
export type {
  AgentSpec, HostOut, Instance, PartElement, PartInfo, PartProps, Primitive, PrimitiveContext, PrimitiveDef, RootOptions,
  SlotContext, SlotDef, SlotEvents, SlotFactory, SlotFocus, SlotHandler, SlotInfo, SlotPiece, Store,
} from "./primitive.ts";
export { apiEvent, createChange, createCommit, createController, createDetails, createUndoStack, withSource } from "./change.ts";
export type { Change, ChangeDetails, ChangeOptions, ChangeReason, ChangeSource, Controller } from "./change.ts";
export { createToggle, createValueGroup } from "./forms.ts";
export type { Checked, Toggle, ValueGroup } from "./forms.ts";
export { createFocusRecovery, createFocusTrap, createGridFocus, createRovingFocus, createSpatialNav, focusKey, focusRequest } from "./focus.ts";
export type { FocusState, GridFocus, GridFocusOptions, Orientation, RovingFocus, RovingFocusOptions, SpatialNavOptions } from "./focus.ts";
export { createLasso, createListbox, createSelection, createTree, toggleTreeChecked, treeCheckedStates, visibleTreeRows } from "./selection.ts";
export type { Listbox, ListboxOptions, ListboxState, ListItem, Selection, SelectionOptions, TreeNode, TreeRow, TreeState } from "./selection.ts";
export { createTypeahead, fuzzyFilter, fuzzyScore, fuzzySort, normalize, typeaheadChar } from "./text.ts";
export type { Typeahead } from "./text.ts";
export { createDisclosure, createPopup, createSheet, createToastQueue } from "./popup.ts";
export type { Placement, Popup, PopupOptions, ToastItem, ToastQueue } from "./popup.ts";
export {
  boxOf, createArea, createDragDrop, createHoldConfirm, createRadial, createRange, createReorder, createRepeat, createResize, createScrub,
  createSpans, createSwipeActions, createTransfer, snap, stepKey,
} from "./manipulation.ts";
export type { DragDrop, DragFacts, DropMode, DropPlace, HoldConfirm, Radial, Range, RangeOptions, Reorder, Repeat, Scrub } from "./manipulation.ts";
export { createConnect, createInputHistory, createShortcuts, createStickToBottom, createViewport, createVirtualizer, ViewportPrimitive } from "./canvas.ts";
export type { Edge, Shortcut, Viewport, ViewportBounds, ViewportOptions, ViewportValue, Virtualizer } from "./canvas.ts";
