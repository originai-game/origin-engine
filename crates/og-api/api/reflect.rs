//! Reflection: components and resources are declared once with their field layout and metadata, and registered by name.
//! The inspector, Tune, the probe, scene text and the wiki read this one schema. Each column factory below makes one field.
//! A field holds one value, or a list of at most a fixed number of one number type or handle (`list(u32(), 8)`, the list factory below). A handle is a 64-bit number: keep it in a field of its own kind (`Asset()`, `Texture()`, `Entity()`: every handle type has its factory, named as the type), never another; a `u32` field refuses one and an `f64` loses its type.
#![og::module(reflect, place = top, core(Vector2, Vector3, Quaternion, Color, FieldOptions, f32, u32, defineComponent, defineResource))]

/// The kind of a reflected type token.
pub enum ReflectedKind {
    /// A per-entity component record.
    component,
    /// A world-owned singleton record.
    resource,
    /// A queued event payload record.
    event,
}

/// Reflected token metadata transported between the runtime and a host.
pub struct ReflectedToken {
    /// Whether the token names a component, resource or event.
    pub kind: ReflectedKind,
    /// Registered type name.
    pub name: String,
}

/// One declared column transported to the runtime.
pub struct ReflectedField {
    /// Declared field name.
    pub name: String,
    /// Scalar, handle, text or list element kind named by its field factory.
    pub kind: String,
    /// Initial field value, encoded directly as open OGWire data.
    pub default: WireValue,
    /// Authored bounds, units and inspector metadata.
    pub options: FieldOptions,
    /// Text capacity, or null for a field without a text capacity.
    pub capacity: Option<u32>,
    /// List capacity in elements, or null for a scalar field.
    pub list: Option<u32>,
}

/// Metadata of one field. Ranges and units are what Tune and the probe's bounds show. Nothing clamps writes: world.insert and writes from outside the game (the probe's `set`, `patch` and sweeps, Tune, a look's fields at cook) are refused outside min..max with the range named. Game code's other writes (world.set, a resource field, a column) are stored as given.
#[og::desc]
pub struct FieldOptions {
    /// The smallest meaningful value.
    pub min: Option<f32>,
    /// The largest meaningful value.
    pub max: Option<f32>,
    /// The increment Tune uses.
    pub step: Option<f32>,
    /// A unit name from the API's unit table, or empty.
    pub unit: String,
    /// The person-facing name; empty uses the field name.
    pub label: String,
    /// One sentence on what the field means.
    pub doc: String,
    /// Publish the field to Tune and to the probe's bounds and patch.
    pub tunable: bool,
    /// An Entity field only: it may outlive the entity it names (a handle to an effect that despawns itself, a target that may die), so the live-entity invariant does not check it. Test it with world.alive before use.
    pub weak: bool,
    /// Where a Vector2, Vector3, f32 or f64 field's numbers lie when og.WorldOrigin shifts: `world` (a point, moved by every shift), `root` (in its Transform's frame: moved on a root entity), `none` (an offset, size, direction), then optionally axes (`world y`: an absolute height); empty: not a coordinate.
    pub worldspace: String,
}

/// A 32-bit float, the default numeric field. It reads back what was written rounded to 32 bits (6.9 reads 6.9000001), so a value compared with a JavaScript number, such as a clock run to a target hour, is an f64.
#[og::column(array = Float32Array, stride = 1, value = f32)]
pub struct f32;

/// A 64-bit float, for accumulated values that must not drift, such as elapsed time.
#[og::column(array = Float64Array, stride = 1, value = f64)]
pub struct f64;

/// A 32-bit unsigned integer: counters, flags, indices.
#[og::column(array = Uint32Array, stride = 1, value = u32)]
pub struct u32;

/// A 32-bit signed integer.
#[og::column(array = Int32Array, stride = 1, value = i32)]
pub struct i32;

/// A boolean, stored as one byte: 0 or 1.
#[og::column(array = Uint8Array, stride = 1, value = bool)]
pub struct bool;

/// A Vector2 field: x, y interleaved.
#[og::column(array = Float32Array, stride = 2, value = Vector2)]
pub struct Vector2;

/// A Vector3 field: x, y, z interleaved.
#[og::column(array = Float32Array, stride = 3, value = Vector3)]
pub struct Vector3;

/// A Quaternion field: x, y, z, w interleaved.
#[og::column(array = Float32Array, stride = 4, value = Quaternion)]
pub struct Quaternion;

/// A Matrix4 field: sixteen column-major elements per entity.
#[og::column(array = Float32Array, stride = 16, value = Matrix4)]
pub struct Matrix4;

/// A Color field: r, g, b interleaved.
#[og::column(array = Float32Array, stride = 3, value = Color)]
pub struct Color;

/// Text of at most `capacity` bytes of UTF-8, stored inline and zero-padded, so it is world state like a number: a player's name, a label. `str(48)` holds any 12 characters (four bytes covers every script). The capacity is 1 to 4,096 bytes: a larger one is refused when the game starts (`a string field holds 1 to 4096 bytes`), so longer text goes in chunks, an entity each.
/// Get and set it as a JavaScript string; text over the capacity is refused with the fix named (an error value from world.insert/world.set, a throw from a resource's setter), never truncated. Its view is the raw bytes.
#[og::column(array = Uint8Array, capacity, value = String)]
pub struct str;

/// `list(f32(), 8)`: at most `capacity` (1 to 1,024) values of one number or handle column (`f32`, `u32`, `Asset`, `Entity`, ...) stored inline as world state: a count, then the elements, zeros past it, so `[]` and `[0]` differ. It starts empty; never tunable.
/// A read is a frozen copy (`push`, `splice` and index writes throw); write a whole array. Over capacity is refused naming the fix (world.insert/set err, a resource setter throws), never truncated. Scene text and looks write it on one line (`passes 3 5`; empty, the key alone). Its view: the element's typed array, stride capacity + 1, count first.
#[og::column(list)]
pub struct list;

/// Declare a component: plain data stored per entity in engine memory, one column per field.
/// Registration is by name, so a hot reload re-registers the same component and migrates its fields by name.
#[og::custom]
#[og::returns("The token systems, queries and the world take.")]
pub fn defineComponent<F: Fields>(
    /// The component's unique name, PascalCase, as it appears in scenes and dumps.
    name: String,
    /// The layout: field names to column factories, as `{ hp: f32(100) }`.
    fields: F,
) -> ComponentType<F> {
}

/// Declare a resource: a reflected singleton, such as a tuning table. Its fields start at their defaults.
#[og::custom]
#[og::returns("The token `world.resource` and system declarations take.")]
pub fn defineResource<F: Fields>(
    /// The resource's unique name, PascalCase.
    name: String,
    /// The layout, as for defineComponent.
    fields: F,
) -> ResourceType<F> {
}

/// Declare a reflected gameplay event. Its stable name and packed field layout identify recorded intents; changing that layout refuses old intent recordings.
#[og::custom]
#[og::returns("The token world.events, world.emit and input.intent take.")]
pub fn defineEvent<F: Fields>(
    /// The event's unique name, PascalCase.
    name: String,
    /// The payload layout, as for defineComponent.
    fields: F,
) -> EventType<F> {
}
