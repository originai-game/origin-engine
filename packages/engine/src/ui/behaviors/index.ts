// og.ui behaviors: focus, change, form, popup, range, and virtualizer primitives
// used by @origingame/engine/ui/controls and custom game UI.

export { definePrimitive } from "./primitive.ts";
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
export { createDisclosure, createPopup, createSheet, createToastQueue } from "./popup.ts";
export type { Placement, Popup, PopupOptions, ToastItem, ToastQueue } from "./popup.ts";
export {
  boxOf, createArea, createDragDrop, createHoldConfirm, createRadial, createRange, createReorder, createRepeat, createResize, createScrub,
  createSpans, createSwipeActions, createTransfer, snap, stepKey,
} from "./manipulation.ts";
export type { DragDrop, DragFacts, DropMode, DropPlace, HoldConfirm, Radial, Range, RangeOptions, Reorder, Repeat, Scrub } from "./manipulation.ts";
export { createConnect, createInputHistory, createShortcuts, createStickToBottom, createViewport, createVirtualizer, ViewportPrimitive } from "./canvas.ts";
export type { Edge, Shortcut, Viewport, ViewportBounds, ViewportOptions, ViewportValue, Virtualizer } from "./canvas.ts";
