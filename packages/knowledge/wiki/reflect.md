<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `reflect` module

Reflection: components and resources are declared once with their field layout and metadata, and registered by name.

The inspector, Tune, the probe, scene text and the wiki read this one schema. Each column factory below makes one field.

A field holds one value, or a list of at most a fixed number of one number type or handle (`list(u32(), 8)`, the list factory below). A handle is a 64-bit number: keep it in a field of its own kind (`Asset()`, `Texture()`, `Entity()`: every handle type has its factory, named as the type), never another; a `u32` field refuses one and an `f64` loses its type.

- **TypeScript**: functions are named exports of the package: `import { … } from "@origingame/engine"`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `FieldOptions`, `f32()`, `u32()`, `Vector2()`, `Vector3()`, `Quaternion()`, `Color()`, `defineComponent`, `defineResource`; 10 more are advanced (`og api show reflect --all`).
- **Index**: [every module](index.md).

```rust
//! Reflection: components and resources are declared once with their field layout and metadata, and registered by name.
//! The inspector, Tune, the probe, scene text and the wiki read this one schema. Each column factory below makes one field.
//! A field holds one value, or a list of at most a fixed number of one number type or handle (`list(u32(), 8)`, the list factory below). A handle is a 64-bit number: keep it in a field of its own kind (`Asset()`, `Texture()`, `Entity()`: every handle type has its factory, named as the type), never another; a `u32` field refuses one and an `f64` loses its type.
#![og::module(reflect, place = top, core(Vector2, Vector3, Quaternion, Color, FieldOptions, f32, u32, defineComponent, defineResource))]
  // declarations follow, each on its own page
```

<sub>Module `reflect` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`ReflectedKind`](reflect/type-ReflectedKind.md) | enum |  | The kind of a reflected type token. |
| [`ReflectedToken`](reflect/type-ReflectedToken.md) | struct |  | Reflected token metadata transported between the runtime and a host. |
| [`ReflectedField`](reflect/type-ReflectedField.md) | struct |  | One declared column transported to the runtime. |
| [`FieldOptions`](reflect/type-FieldOptions.md) | desc struct |  | Metadata of one field. |
| [`f32()`](#column-f32) | column kind |  | A 32-bit float, the default numeric field. |
| [`f64()`](#column-f64) | column kind |  | A 64-bit float, for accumulated values that must not drift, such as elapsed time. |
| [`u32()`](#column-u32) | column kind |  | A 32-bit unsigned integer: counters, flags, indices. |
| [`i32()`](#column-i32) | column kind |  | A 32-bit signed integer. |
| [`bool()`](#column-bool) | column kind |  | A boolean, stored as one byte: 0 or 1. |
| [`Vector2()`](#column-Vector2) | column kind |  | A Vector2 field: x, y interleaved. |
| [`Vector3()`](#column-Vector3) | column kind |  | A Vector3 field: x, y, z interleaved. |
| [`Quaternion()`](#column-Quaternion) | column kind |  | A Quaternion field: x, y, z, w interleaved. |
| [`Matrix4()`](#column-Matrix4) | column kind |  | A Matrix4 field: sixteen column-major elements per entity. |
| [`Color()`](#column-Color) | column kind |  | A Color field: r, g, b interleaved. |
| [`str()`](#column-str) | column kind |  | Text of at most `capacity` bytes of UTF-8, stored inline and zero-padded, so it is world state like a number: a player's name, a label. |
| [`list()`](#column-list) | column kind |  | At most `capacity` (1 to 1,024) values of one number or handle column (`f32`, `u32`, `Asset`, `Entity`, ...) stored inline as world state: a count, then the elements, zeros past it, so `[]` and `[0]`… |
| [`defineComponent`](reflect/fn-defineComponent.md) | function | `<F extends Fields>(name: string, fields: F): ComponentType<F>` | Declare a component: plain data stored per entity in engine memory, one column per field. |
| [`defineResource`](reflect/fn-defineResource.md) | function | `<F extends Fields>(name: string, fields: F): ResourceType<F>` | Declare a resource: a reflected singleton, such as a tuning table. |
| [`defineEvent`](reflect/fn-defineEvent.md) | function | `<F extends Fields>(name: string, fields: F): EventType<FieldValues<F>>` | Declare a reflected gameplay event. |

## Column kinds

Each is a factory, `f32(value?, options?)`, that makes one field of a component or resource layout; `str(capacity, value?, options?)` takes its capacity in bytes first; `list(of, capacity, options?)` takes another factory's field (`u32()`, `Asset()`) and a capacity in elements.

| Column | Value | Typed array | Stride | Doc |
|---|---|---|---|---|
| <a id="column-f32"></a>`f32` | `number` | `Float32Array` | 1 | A 32-bit float, the default numeric field. It reads back what was written rounded to 32 bits (6.9 reads 6.9000001), so a value compared with a JavaScript number, such as a clock run to a target hour, is an f64. |
| <a id="column-f64"></a>`f64` | `number` | `Float64Array` | 1 | A 64-bit float, for accumulated values that must not drift, such as elapsed time. |
| <a id="column-u32"></a>`u32` | `number` | `Uint32Array` | 1 | A 32-bit unsigned integer: counters, flags, indices. |
| <a id="column-i32"></a>`i32` | `number` | `Int32Array` | 1 | A 32-bit signed integer. |
| <a id="column-bool"></a>`bool` | `boolean` | `Uint8Array` | 1 | A boolean, stored as one byte: 0 or 1. |
| <a id="column-Vector2"></a>`Vector2` | `Vector2` | `Float32Array` | 2 | A Vector2 field: x, y interleaved. |
| <a id="column-Vector3"></a>`Vector3` | `Vector3` | `Float32Array` | 3 | A Vector3 field: x, y, z interleaved. |
| <a id="column-Quaternion"></a>`Quaternion` | `Quaternion` | `Float32Array` | 4 | A Quaternion field: x, y, z, w interleaved. |
| <a id="column-Matrix4"></a>`Matrix4` | `Matrix4` | `Float32Array` | 16 | A Matrix4 field: sixteen column-major elements per entity. |
| <a id="column-Color"></a>`Color` | `Color` | `Float32Array` | 3 | A Color field: r, g, b interleaved. |
| <a id="column-str"></a>`str` | `string` | `Uint8Array` | the capacity | Text of at most `capacity` bytes of UTF-8, stored inline and zero-padded, so it is world state like a number: a player's name, a label. `str(48)` holds any 12 characters (four bytes covers every script). The capacity is 1 to 4,096 bytes: a larger one is refused when the game starts (`a string field holds 1 to 4096 bytes`), so longer text goes in chunks, an entity each. Get and set it as a JavaScript string; text over the capacity is refused with the fix named (an error value from world.insert/world.set, a throw from a resource's setter), never truncated. Its view is the raw bytes. |
| <a id="column-list"></a>`list` | an array of the element's | the element's | the element's × (capacity + 1) | At most `capacity` (1 to 1,024) values of one number or handle column (`f32`, `u32`, `Asset`, `Entity`, ...) stored inline as world state: a count, then the elements, zeros past it, so `[]` and `[0]` differ. It starts empty; never tunable. A read is a frozen copy (`push`, `splice` and index writes throw); write a whole array. Over capacity is refused naming the fix (world.insert/set err, a resource setter throws), never truncated. Scene text and looks write it on one line (`passes 3 5`; empty, the key alone). Its view: the element's typed array, stride capacity + 1, count first. |

```rust
/// A 32-bit float, the default numeric field. It reads back what was written rounded to 32 bits (6.9 reads 6.9000001), so a value compared with a JavaScript number, such as a clock run to a target hour, is an f64.
#[og::column(array = Float32Array, stride = 1, value = f32)]
pub struct f32;
```

<sub>Module `reflect` line 63</sub>

```rust
/// A 64-bit float, for accumulated values that must not drift, such as elapsed time.
#[og::column(array = Float64Array, stride = 1, value = f64)]
pub struct f64;
```

<sub>Module `reflect` line 67</sub>

```rust
/// A 32-bit unsigned integer: counters, flags, indices.
#[og::column(array = Uint32Array, stride = 1, value = u32)]
pub struct u32;
```

<sub>Module `reflect` line 71</sub>

```rust
/// A 32-bit signed integer.
#[og::column(array = Int32Array, stride = 1, value = i32)]
pub struct i32;
```

<sub>Module `reflect` line 75</sub>

```rust
/// A boolean, stored as one byte: 0 or 1.
#[og::column(array = Uint8Array, stride = 1, value = bool)]
pub struct bool;
```

<sub>Module `reflect` line 79</sub>

```rust
/// A Vector2 field: x, y interleaved.
#[og::column(array = Float32Array, stride = 2, value = Vector2)]
pub struct Vector2;
```

<sub>Module `reflect` line 83</sub>

```rust
/// A Vector3 field: x, y, z interleaved.
#[og::column(array = Float32Array, stride = 3, value = Vector3)]
pub struct Vector3;
```

<sub>Module `reflect` line 87</sub>

```rust
/// A Quaternion field: x, y, z, w interleaved.
#[og::column(array = Float32Array, stride = 4, value = Quaternion)]
pub struct Quaternion;
```

<sub>Module `reflect` line 91</sub>

```rust
/// A Matrix4 field: sixteen column-major elements per entity.
#[og::column(array = Float32Array, stride = 16, value = Matrix4)]
pub struct Matrix4;
```

<sub>Module `reflect` line 95</sub>

```rust
/// A Color field: r, g, b interleaved.
#[og::column(array = Float32Array, stride = 3, value = Color)]
pub struct Color;
```

<sub>Module `reflect` line 99</sub>

```rust
/// Text of at most `capacity` bytes of UTF-8, stored inline and zero-padded, so it is world state like a number: a player's name, a label. `str(48)` holds any 12 characters (four bytes covers every script). The capacity is 1 to 4,096 bytes: a larger one is refused when the game starts (`a string field holds 1 to 4096 bytes`), so longer text goes in chunks, an entity each.
/// Get and set it as a JavaScript string; text over the capacity is refused with the fix named (an error value from world.insert/world.set, a throw from a resource's setter), never truncated. Its view is the raw bytes.
#[og::column(array = Uint8Array, capacity, value = String)]
pub struct str;
```

<sub>Module `reflect` line 103</sub>

```rust
/// At most `capacity` (1 to 1,024) values of one number or handle column (`f32`, `u32`, `Asset`, `Entity`, ...) stored inline as world state: a count, then the elements, zeros past it, so `[]` and `[0]` differ. It starts empty; never tunable.
/// A read is a frozen copy (`push`, `splice` and index writes throw); write a whole array. Over capacity is refused naming the fix (world.insert/set err, a resource setter throws), never truncated. Scene text and looks write it on one line (`passes 3 5`; empty, the key alone). Its view: the element's typed array, stride capacity + 1, count first.
#[og::column(list)]
pub struct list;
```

<sub>Module `reflect` line 108</sub>
