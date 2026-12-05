#![og::part(ui)]

/// A retained UI node kind.
pub enum UiHostTag {
    /// A layout box.
    view,
    /// A paragraph.
    text,
    /// An image.
    image,
    /// A scroll container.
    scroll,
    /// A text field.
    input,
    /// An icon.
    icon,
    /// A line.
    line,
    /// An effect: an emitter or a composed effect played where the node is.
    effect,
}

/// Events dispatched by the retained UI to TSX handlers.
pub enum UiEventKind {
    /// Activation.
    press,
    /// Pointer tap.
    tap,
    /// Pointer down.
    pointerDown,
    /// Pointer movement.
    pointerMove,
    /// Pointer entered this node's subtree.
    pointerEnter,
    /// Pointer left this node's subtree.
    pointerLeave,
    /// Pointer up.
    pointerUp,
    /// Wheel movement.
    wheel,
    /// Focus gained.
    focus,
    /// Focus lost.
    blur,
    /// A key, named in key.
    key,
    /// A text change, in value.
    change,
    /// A named input action, in key.
    action,
    /// A pointer held still for 0.5 seconds.
    longPress,
    /// Hold progress in value, from zero to one.
    hold,
    /// Picked up; key is data, bounds is its box.
    dragStart,
    /// Carried; key is data, value is the target or empty.
    dragMove,
    /// Released; key is data, value is the target or empty on cancellation.
    dragEnd,
    /// Dropped; key is data, bounds is the target box.
    drop,
    /// Pinch; key is start/move/end, value is scale, x/y the midpoint.
    pinch,
    /// Rotation; key is start/move/end, value is clockwise radians.
    rotate,
    /// Swipe; key is direction, value is velocity in px/s.
    swipe,
    /// Context menu; x/y its origin, value is key for keyboard requests.
    contextMenu,
    /// Scroll offsets in x/y; viewport and content extents in scroll.
    scroll,
    /// Semantic agent action in key, argument in value.
    agent,
    /// First layout and changed parent-relative border box, before transforms, in bounds.
    layout,
    /// A flying node reached its flyTo node; x/y that node's centre.
    arrive,
    /// An effect's event came (a composed effect's `event` or `impact`); key is its name, x/y the effect's origin.
    cue,
}

/// A node creation.
pub struct UiCreateOp {
    /// Renderer node ID.
    pub id: u32,
    /// Host element kind.
    pub tag: UiHostTag,
}
/// Text, class or inline style on a node.
pub struct UiTextOp {
    /// Renderer node ID.
    pub id: u32,
    /// Text or style declaration.
    pub text: String,
}
/// A node property.
pub struct UiPropOp {
    /// Renderer node ID.
    pub id: u32,
    /// Property name.
    pub name: String,
    /// Property text, not JSON. String properties retain their exact spelling;
    /// boolean and numeric properties parse according to their name. Empty clears.
    pub value: String,
}
/// A loaded custom UI material and its explicit parameter overrides.
pub struct UiMaterialBinding {
    /// A loaded UiMaterial handle.
    pub shader: UiMaterial,
    /// Named finite scalars or vectors; omitted parameters use tuned defaults.
    #[og::optional]
    pub params: Map<OneOf<f64, List<f64>>>,
}
/// Set or clear a node's custom material.
pub struct UiMaterialOp {
    /// Renderer node ID.
    pub id: u32,
    /// The material, or null to clear it.
    pub material: Option<UiMaterialBinding>,
}
/// Set a line's vertices in its local coordinate space.
pub struct UiPointsOp {
    /// Renderer node ID.
    pub id: u32,
    /// Ordered vertices.
    pub points: List<Vector2>,
}
/// Set or clear a line's coordinate space.
pub struct UiViewBoxOp {
    /// Renderer node ID.
    pub id: u32,
    /// Local coordinate space; null uses CSS pixels.
    pub bounds: Option<UiRect>,
}
/// An event subscription.
pub struct UiListenOp {
    /// Renderer node ID.
    pub id: u32,
    /// Event to observe.
    pub event: UiEventKind,
    /// Subscribe or unsubscribe.
    pub on: bool,
}
/// Attach a child; before 4294967295 appends it.
pub struct UiInsertOp {
    /// Parent node; zero is the surface.
    pub parent: u32,
    /// Child node.
    pub child: u32,
    /// Sibling to precede, or 4294967295 to append.
    pub before: u32,
}
/// Detach a child.
pub struct UiRemoveOp {
    /// Parent node.
    pub parent: u32,
    /// Child node.
    pub child: u32,
}
/// A node identity.
pub struct UiNodeOp {
    /// Renderer node ID.
    pub id: u32,
}
/// Drive one retained touch control through its normal action-map zone.
pub struct UiControlOp {
    /// Renderer node ID of a touchStick, touchPad, touchLook or touchButton.
    pub id: u32,
    /// Held input, or null to release. Stick/pad coordinates and an aimed
    /// button's aim are normalized deflection before the zone's dead zone,
    /// x right and y up. Look values are CSS pixels per tick; a button holds
    /// while a value is present.
    pub value: Option<Vector2>,
}
/// A component string table.
pub struct UiStringsOp {
    /// String table bundle ID.
    pub id: String,
}

/// Bracket a development component refresh, retaining compatible input and scroll state.
pub struct UiRefreshOp {
    /// True captures before replacement; false restores onto the replacement tree.
    pub begin: bool,
}

/// An ordered mutation of the retained tree. A refusal stops application after the preceding mutations.
#[og::union(tag = "op")]
pub enum UiOp {
    /// Create a host element.
    create(UiCreateOp),
    /// Create a text leaf.
    createText(UiTextOp),
    /// Set a text leaf.
    setText(UiTextOp),
    /// Set utility classes.
    setClass(UiTextOp),
    /// Set inline style.
    setStyle(UiTextOp),
    /// Set a property.
    setProp(UiPropOp),
    /// Set a custom material without a nested value encoding.
    setMaterial(UiMaterialOp),
    /// Set a line's vertices.
    setPoints(UiPointsOp),
    /// Set a line's coordinate space.
    setViewBox(UiViewBoxOp),
    /// Hold, move or release a touch control's semantic input source.
    control(UiControlOp),
    /// Change an event subscription.
    listen(UiListenOp),
    /// Attach a child.
    insert(UiInsertOp),
    /// Detach a child.
    remove(UiRemoveOp),
    /// Free a node.
    release(UiNodeOp),
    /// Create a zero-size anchor.
    placeholder(UiNodeOp),
    /// Register component strings.
    strings(UiStringsOp),
    /// Preserve presentation state across a development component replacement.
    refresh(UiRefreshOp),
}

/// Scroll viewport and content extents, in CSS pixels.
pub struct UiScrollExtents {
    /// Viewport width.
    pub width: f32,
    /// Viewport height.
    pub height: f32,
    /// Content width.
    pub contentWidth: f32,
    /// Content height.
    pub contentHeight: f32,
}

/// A UI input event, dispatched by node identity.
pub struct UiFiredEvent {
    /// Renderer node ID.
    pub id: u32,
    /// Event kind.
    pub event: UiEventKind,
    /// Surface pointer x in CSS px.
    pub x: f32,
    /// Surface pointer y in CSS px.
    pub y: f32,
    /// Event key or action name.
    pub key: String,
    /// Event value.
    pub value: String,
    /// Border box: parent-relative before transforms for layout, surface space for pointer/drag events.
    pub bounds: Option<UiRect>,
    /// Scroll extents for scroll events; null otherwise.
    pub scroll: Option<UiScrollExtents>,
}

/// The renderer's OGWire request. Checkpoints are opaque OGWire bytes in Rust, owned and evaluated by TypeScript.
pub struct UiPatch {
    /// Mutations in application order.
    pub ops: List<UiOp>,
    /// Updated checkpoint, when TS source values changed.
    pub checkpoint: Option<Uint8Array>,
    /// A store-only exchange must not instantiate the retained tree or drain its events.
    pub stores: bool,
}

/// The OGWire reply, including an operation refusal or a restored presentation checkpoint.
pub struct UiPatchReply {
    /// Pending retained-tree events.
    pub events: List<UiFiredEvent>,
    /// Empty on success; otherwise the refused operation's reason.
    pub refusal: String,
    /// A restored checkpoint for TS to apply atomically.
    pub checkpoint: Option<Uint8Array>,
}

/// One named source value; derived values are recomputed, not checkpointed.
pub struct UiStoreValue {
    /// Stable scope ID.
    pub scope: String,
    /// Stable store ID.
    pub id: String,
    /// Serializable source data.
    pub value: WireValue,
}

/// Presentation source values, encoded and restored by the TS signals graph.
pub struct UiStoreCheckpoint {
    /// Named source values in stable identity order.
    pub values: List<UiStoreValue>,
}
