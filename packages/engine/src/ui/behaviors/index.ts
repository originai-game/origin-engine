// og.ui behaviors: focus, change, form, popup, range, manipulation,
// viewport, virtualizer, and touch control primitives used by
// @origingame/engine/ui/controls and custom game UI.

export { definePrimitive } from "./primitive.ts";
export type {
  AgentSpec, HostOut, Instance, PartElement, PartInfo, PartProps, Primitive, PrimitiveContext, PrimitiveDef, RootOptions,
  SlotContext, SlotDef, SlotEvents, SlotFactory, SlotFocus, SlotHandler, SlotInfo, SlotPiece, Store,
} from "./primitive.ts";
export { apiEvent, createChange, createDetails } from "./change.ts";
export type { Change, ChangeDetails, ChangeOptions, ChangeReason, ChangeSource } from "./change.ts";
export { createToggle, createValueGroup } from "./forms.ts";
export type { Checked, Toggle, ValueGroup } from "./forms.ts";
export { createFocusTrap, createGridFocus, createRovingFocus, createSpatialNav } from "./focus.ts";
export type { FocusState, GridFocus, GridFocusOptions, Orientation, RovingFocus, RovingFocusOptions, SpatialNavOptions } from "./focus.ts";
export { createPopup, createToastQueue } from "./popup.ts";
export type { Placement, Popup, PopupOptions, ToastItem, ToastQueue } from "./popup.ts";
export { createDragDrop, createHoldConfirm, createRadial, createRange, createReorder } from "./manipulation.ts";
export type { DragDrop, DragFacts, DragGhost, DropMode, DropPlace, HoldConfirm, Radial, Range, RangeOptions, Reorder } from "./manipulation.ts";
export { createPanViewport, createVirtualizer } from "./canvas.ts";
export type { PanViewport, PanViewportBounds, PanViewportValue, Virtualizer } from "./canvas.ts";
export { HudThumbContext, TouchPrimitive, useDrives, useTouched } from "./touch.ts";
export type { TouchOptions } from "./touch.ts";
