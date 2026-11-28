<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `transform` module

Transforms in the three.js vocabulary: position, quaternion and scale, composed into matrixWorld down the parent chain.

- **TypeScript**: functions are the namespace `og.transform`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `og.Transform`, `og.MatrixWorld`, `og.transform.matrixWorld`, `og.transform.lookAt`, `og.transform.fromAxisAngle`; 20 more are advanced (`og api show transform --all`).
- **Index**: [every module](index.md).

```rust
//! Transforms in the three.js vocabulary: position, quaternion and scale, composed into matrixWorld down the parent chain.
#![og::module(
    transform,
    core(Transform, MatrixWorld, matrixWorld, lookAt, fromAxisAngle)
)]
  // declarations follow, each on its own page
```

<sub>Module `transform` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`og.Transform`](transform/record-Transform.md) | component |  | Where an entity is, relative to its parent (or the world). |
| [`og.Parent`](transform/record-Parent.md) | component |  | The entity this one's Transform is relative to. |
| [`og.MatrixWorld`](transform/record-MatrixWorld.md) | component |  | The world matrix of an entity attached to a bone (og.BoneAttachment), written after og.anim poses it, as three.js Object3D.matrixWorld. |
| [`og.Volume`](transform/record-Volume.md) | component |  | The shape of a region of the world: a box along the entity's axes, or a sphere about it, with a fade past its surface. |
| [`WorldOriginPlane`](transform/type-WorldOriginPlane.md) | enum |  | The axes og.WorldOrigin moves the world's zero along. |
| [`WorldOriginPlane()`](#column-WorldOriginPlane) | column kind |  | A WorldOriginPlane field: the variant's index. |
| [`og.WorldOrigin`](transform/record-WorldOrigin.md) | resource |  | Large worlds: naming it keeps every place near the zero. |
| [`og.OriginShifted`](transform/record-OriginShifted.md) | event |  | og.WorldOrigin shifted the world as this tick started, before any system ran: every marked place moved by `delta`. |
| [`og.transform.compose`](transform/fn-compose.md) | function | `(position: Vector3, quaternion: Quaternion, scale: Vector3): Matrix4` | A matrix from position, rotation and scale, as three.js Matrix4.compose. |
| [`og.transform.decompose`](transform/fn-decompose.md) | function | `(matrix: Matrix4): Transform` | Position, rotation and scale from a matrix, as three.js Matrix4.decompose. |
| [`og.transform.matrixWorld`](transform/fn-matrixWorld.md) | function | `(world: World, entity: Entity): Result<Matrix4>` | An entity's world matrix, as three.js Object3D.matrixWorld after updateMatrixWorld: its og.Transform composed with its parents' down the og.Parent chain (a bone attachment's posed bone included), fro… |
| [`og.transform.lookAt`](transform/fn-lookAt.md) | function | `(eye: Vector3, target: Vector3, up?: Vector3): Quaternion` | The rotation that points -Z from an eye towards a target, as three.js Object3D.lookAt for cameras and lights. |
| [`og.transform.face`](transform/fn-face.md) | function | `(position: Vector3, target: Vector3, up?: Vector3): Quaternion` | The rotation that turns an object at a position to face a target: its +Z towards it, as three.js Object3D.lookAt for a mesh. |
| [`og.transform.forward`](transform/fn-forward.md) | function | `(quaternion: Quaternion): Vector3` | The way an object with this rotation faces: its local +Z, as a unit vector. |
| [`og.transform.right`](transform/fn-right.md) | function | `(quaternion: Quaternion): Vector3` | An object's right: its local -X, as a unit vector (forward × up). |
| [`og.transform.up`](transform/fn-up.md) | function | `(quaternion: Quaternion): Vector3` | An object's, a camera's or a light's up: its local +Y, as a unit vector. |
| [`og.transform.cameraForward`](transform/fn-cameraForward.md) | function | `(quaternion: Quaternion): Vector3` | The way a camera or a light with this rotation looks: its local -Z, as a unit vector. |
| [`og.transform.cameraRight`](transform/fn-cameraRight.md) | function | `(quaternion: Quaternion): Vector3` | A camera's or a light's right: its local +X, the right of the screen, as a unit vector. |
| [`og.transform.heading`](transform/fn-heading.md) | function | `(quaternion: Quaternion): number` | The heading an object with this rotation faces: the angle about +Y from +Z towards +X of its forward, so 0 faces +Z and half pi faces +X. |
| [`og.transform.fromHeading`](transform/fn-fromHeading.md) | function | `(heading: number): Quaternion` | The rotation of an upright object facing a heading: a turn about +Y from +Z towards +X, so 0 faces +Z and half pi faces +X. |
| [`og.transform.face2d`](transform/fn-face2d.md) | function | `(position: Vector3, target: Vector3): Quaternion` | The rotation that turns a 2D thing at a position to face a target: about +Z, its +X towards it, staying in the xy plane. |
| [`og.transform.forward2d`](transform/fn-forward2d.md) | function | `(quaternion: Quaternion): Vector3` | The way a 2D thing with this rotation faces: its local +X, as a unit vector. |
| [`og.transform.heading2d`](transform/fn-heading2d.md) | function | `(quaternion: Quaternion): number` | The 2D heading a thing with this rotation faces: the angle about +Z from +X towards +Y of its forward, so 0 faces +X and half pi faces +Y (up). |
| [`og.transform.fromHeading2d`](transform/fn-fromHeading2d.md) | function | `(heading: number): Quaternion` | The rotation of a 2D thing facing a heading: a turn about +Z from +X towards +Y, so 0 faces +X and half pi faces +Y (up). |
| [`og.transform.fromAxisAngle`](transform/fn-fromAxisAngle.md) | function | `(axis: Vector3, angle: number): Quaternion` | A rotation about an axis, as three.js Quaternion.setFromAxisAngle. |

## Column kinds

Each is a factory, `WorldOriginPlane(value?, options?)`, that makes one field of a component or resource layout.

| Column | Value | Typed array | Stride | Doc |
|---|---|---|---|---|
| <a id="column-WorldOriginPlane"></a>`WorldOriginPlane` | `WorldOriginPlane` | `Uint32Array` | 1 | A WorldOriginPlane field: the variant's index. |

```rust
/// A WorldOriginPlane field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WorldOriginPlane)]
pub struct WorldOriginPlane;
```

<sub>Module `transform` line 68</sub>
