//! Plain math values in the three.js vocabulary. They are data: the engine owns the operations, so results are identical on every host.
#![og::module(math, place = top, core(Vector2, Vector3, Quaternion, Matrix4, Color))]

/// A 2D vector, as three.js Vector2.
pub struct Vector2 {
    /// The x component.
    pub x: f32,
    /// The y component.
    pub y: f32,
}

/// A 3D vector, as three.js Vector3. The engine is right-handed with +Y up, as three.js.
pub struct Vector3 {
    /// The x component.
    pub x: f32,
    /// The y component.
    pub y: f32,
    /// The z component.
    pub z: f32,
}

/// A unit quaternion rotation, as three.js Quaternion. The zero value is the identity.
pub struct Quaternion {
    /// The x component.
    pub x: f32,
    /// The y component.
    pub y: f32,
    /// The z component.
    pub z: f32,
    /// The w (scalar) component.
    #[og::default(1)]
    pub w: f32,
}

/// A 4x4 matrix, as three.js Matrix4: sixteen elements in column-major order. The zero value is the identity.
pub struct Matrix4 {
    /// The elements, column-major, as three.js Matrix4.elements.
    #[og::default(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)]
    pub elements: Array<f32, 16>,
}

/// A linear RGB colour, as three.js Color with colour management on. Components are usually between 0 and 1; above 1 is HDR.
pub struct Color {
    /// The red component.
    pub r: f32,
    /// The green component.
    pub g: f32,
    /// The blue component.
    pub b: f32,
}

/// A ray, as three.js Ray.
pub struct Ray {
    /// Where the ray starts.
    pub origin: Vector3,
    /// The unit direction the ray points in.
    pub direction: Vector3,
}

/// An axis-aligned box, as three.js Box3. A box whose min exceeds its max on an axis is empty (box3.empty() makes one: min +Infinity, max -Infinity).
pub struct Box3 {
    /// The lower corner.
    pub min: Vector3,
    /// The upper corner.
    pub max: Vector3,
}

/// A sphere, as three.js Sphere. A negative radius is empty.
pub struct Sphere {
    /// The centre.
    pub center: Vector3,
    /// The radius.
    #[og::unit(m)]
    pub radius: f32,
}

/// A plane, as three.js Plane: the points p with dot(normal, p) + constant = 0; normal is unit length, and the positive side is where it points.
pub struct Plane {
    /// The unit normal.
    pub normal: Vector3,
    /// The signed distance from the origin to the plane, negated along the normal (three.js Plane.constant).
    #[og::unit(m)]
    pub constant: f32,
}

/// A view volume, as three.js Frustum: six planes whose normals point inwards (right, left, bottom, top, far, near, three.js's order). frustum.fromCamera and frustum.fromProjectionMatrix make one.
pub struct Frustum {
    /// The six planes, normals inwards.
    pub planes: List<Plane>,
}

/// Pure functions over Vector3, as three.js Vector3's methods of the same names: each returns a new value and changes none of its arguments. The value `vec3`: `vec3.add(a, b)`.
/// No member reads Math.sin, Math.pow or the clock: results are the same bits on every host, so a system may store them in world state.
pub trait Vector3Math {
    /// a + b, as three.js Vector3.addVectors.
    #[og::host(false)]
    fn add(
        /// The first vector.
        a: Vector3,
        /// The second vector.
        b: Vector3,
    ) -> Vector3;
    /// a - b, as three.js Vector3.subVectors.
    #[og::host(false)]
    fn sub(
        /// The vector subtracted from.
        a: Vector3,
        /// The vector subtracted.
        b: Vector3,
    ) -> Vector3;
    /// v * s, as three.js Vector3.multiplyScalar.
    #[og::host(false)]
    fn scale(
        /// The vector.
        v: Vector3,
        /// The factor.
        s: f32,
    ) -> Vector3;
    /// The dot product, as three.js Vector3.dot.
    #[og::host(false)]
    fn dot(
        /// The first vector.
        a: Vector3,
        /// The second vector.
        b: Vector3,
    ) -> f32;
    /// The cross product a x b (right-handed), as three.js Vector3.crossVectors.
    #[og::host(false)]
    fn cross(
        /// The first vector.
        a: Vector3,
        /// The second vector.
        b: Vector3,
    ) -> Vector3;
    /// The Euclidean length, as three.js Vector3.length.
    #[og::host(false)]
    fn length(
        /// The vector.
        v: Vector3,
    ) -> f32;
    /// The unit vector along v, as three.js Vector3.normalize; the zero vector stays zero.
    #[og::host(false)]
    fn normalize(
        /// The vector.
        v: Vector3,
    ) -> Vector3;
    /// a + (b - a) * t, as three.js Vector3.lerpVectors.
    #[og::host(false)]
    fn lerp(
        /// The value at t = 0.
        a: Vector3,
        /// The value at t = 1.
        b: Vector3,
        /// The fraction (not clamped).
        t: f32,
    ) -> Vector3;
    /// The distance between two points, as three.js Vector3.distanceTo.
    #[og::host(false)]
    fn distance(
        /// The first point.
        a: Vector3,
        /// The second point.
        b: Vector3,
    ) -> f32;
    /// v rotated by q, as three.js Vector3.applyQuaternion.
    #[og::host(false)]
    fn applyQuaternion(
        /// The vector.
        v: Vector3,
        /// The unit quaternion.
        q: Quaternion,
    ) -> Vector3;
}

/// Pure functions over Vector2, as three.js Vector2's methods of the same names, each returning a new value. The value `vec2`: `vec2.add(a, b)`. The same bits on every host.
pub trait Vector2Math {
    /// a + b, as three.js Vector2.addVectors.
    #[og::host(false)]
    fn add(
        /// The first vector.
        a: Vector2,
        /// The second vector.
        b: Vector2,
    ) -> Vector2;
    /// a - b, as three.js Vector2.subVectors.
    #[og::host(false)]
    fn sub(
        /// The vector subtracted from.
        a: Vector2,
        /// The vector subtracted.
        b: Vector2,
    ) -> Vector2;
    /// v * s, as three.js Vector2.multiplyScalar.
    #[og::host(false)]
    fn scale(
        /// The vector.
        v: Vector2,
        /// The factor.
        s: f32,
    ) -> Vector2;
    /// The dot product, as three.js Vector2.dot.
    #[og::host(false)]
    fn dot(
        /// The first vector.
        a: Vector2,
        /// The second vector.
        b: Vector2,
    ) -> f32;
    /// The 2D cross product a.x * b.y - a.y * b.x (the z of the 3D cross product), as three.js Vector2.cross: positive when b is counter-clockwise of a.
    #[og::host(false)]
    fn cross(
        /// The first vector.
        a: Vector2,
        /// The second vector.
        b: Vector2,
    ) -> f32;
    /// The Euclidean length, as three.js Vector2.length.
    #[og::host(false)]
    fn length(
        /// The vector.
        v: Vector2,
    ) -> f32;
    /// The unit vector along v, as three.js Vector2.normalize; the zero vector stays zero.
    #[og::host(false)]
    fn normalize(
        /// The vector.
        v: Vector2,
    ) -> Vector2;
    /// a + (b - a) * t, as three.js Vector2.lerpVectors.
    #[og::host(false)]
    fn lerp(
        /// The value at t = 0.
        a: Vector2,
        /// The value at t = 1.
        b: Vector2,
        /// The fraction (not clamped).
        t: f32,
    ) -> Vector2;
    /// The distance between two points, as three.js Vector2.distanceTo.
    #[og::host(false)]
    fn distance(
        /// The first point.
        a: Vector2,
        /// The second point.
        b: Vector2,
    ) -> f32;
    /// v rotated counter-clockwise by angle about center, as three.js Vector2.rotateAround (the 2D form of applyQuaternion).
    #[og::host(false)]
    fn rotateAround(
        /// The point.
        v: Vector2,
        /// The pivot.
        center: Vector2,
        /// The angle in radians, counter-clockwise.
        angle: f32,
    ) -> Vector2;
}

/// Pure functions over Quaternion, as three.js Quaternion's methods, each returning a new value. The value `quat`: `quat.multiply(a, b)`. The same bits on every host (trigonometry from + - * / and sqrt).
pub trait QuaternionMath {
    /// a * b: b's rotation, then a's, as three.js Quaternion.multiplyQuaternions.
    #[og::host(false)]
    fn multiply(
        /// The rotation applied second.
        a: Quaternion,
        /// The rotation applied first.
        b: Quaternion,
    ) -> Quaternion;
    /// The spherical interpolation from a to b by t along the shorter arc, as three.js Quaternion.slerpQuaternions.
    #[og::host(false)]
    fn slerp(
        /// The value at t = 0.
        a: Quaternion,
        /// The value at t = 1.
        b: Quaternion,
        /// The fraction, 0 to 1.
        t: f32,
    ) -> Quaternion;
    /// The rotation of Euler angles, as three.js Quaternion.setFromEuler: the x, y and z of `angles` in radians, applied in `order` (three.js Euler.order, intrinsic: "XYZ" turns about x, then the turned y, then the turned z).
    #[og::host(false)]
    fn fromEuler(
        /// The angles about x, y and z, in radians.
        angles: Vector3,
        /// "XYZ", "YXZ", "ZXY", "ZYX", "YZX" or "XZY".
        #[og::default("XYZ")]
        order: String,
    ) -> Quaternion;
    /// The inverse rotation (the conjugate of a unit quaternion), as three.js Quaternion.invert.
    #[og::host(false)]
    fn invert(
        /// The rotation.
        q: Quaternion,
    ) -> Quaternion;
    /// The vector v turned by q: vec3.applyQuaternion(v, q), from the rotation's side.
    #[og::host(false)]
    fn rotate(
        /// The rotation.
        q: Quaternion,
        /// The vector.
        v: Vector3,
    ) -> Vector3;
}

/// Pure functions over Matrix4 (column-major elements, as three.js), each returning a new value. The value `mat4`: `mat4.multiply(a, b)`.
pub trait Matrix4Math {
    /// a * b: b's transform, then a's, as three.js Matrix4.multiplyMatrices.
    #[og::host(false)]
    fn multiply(
        /// The transform applied second.
        a: Matrix4,
        /// The transform applied first.
        b: Matrix4,
    ) -> Matrix4;
    /// The inverse, as three.js Matrix4.invert; a singular matrix inverts to all zeros, as three.js.
    #[og::host(false)]
    fn invert(
        /// The matrix.
        m: Matrix4,
    ) -> Matrix4;
    /// The point p transformed by m with the perspective divide, as three.js Vector3.applyMatrix4.
    #[og::host(false)]
    fn transformPoint(
        /// The transform.
        m: Matrix4,
        /// The point.
        p: Vector3,
    ) -> Vector3;
    /// The direction d turned by m's upper 3x3 and normalised, as three.js Vector3.transformDirection (translation ignored).
    #[og::host(false)]
    fn transformDirection(
        /// The transform.
        m: Matrix4,
        /// The direction.
        d: Vector3,
    ) -> Vector3;
    /// The transform of a position, a rotation and a scale, as three.js Matrix4.compose: what og.Transform's fields make.
    #[og::host(false)]
    fn compose(
        /// The translation.
        position: Vector3,
        /// The rotation.
        quaternion: Quaternion,
        /// The scale.
        scale: Vector3,
    ) -> Matrix4;
}

/// Pure functions over Box3, as three.js Box3's methods, each returning a new value. The value `box3`.
pub trait Box3Math {
    /// The empty box (min +Infinity, max -Infinity), as new three.js Box3(): expandByPoint and union grow it.
    #[og::host(false)]
    fn empty() -> Box3;
    /// The smallest box holding every point, as three.js Box3.setFromPoints; no points is the empty box.
    #[og::host(false)]
    fn fromPoints(
        /// The points.
        points: List<Vector3>,
    ) -> Box3;
    /// Whether the box holds no point (min above max on some axis), as three.js Box3.isEmpty.
    #[og::host(false)]
    fn isEmpty(
        /// The box.
        r#box: Box3,
    ) -> bool;
    /// Whether p is inside or on the box, as three.js Box3.containsPoint.
    #[og::host(false)]
    fn containsPoint(
        /// The box.
        r#box: Box3,
        /// The point.
        p: Vector3,
    ) -> bool;
    /// Whether other lies wholly inside box, as three.js Box3.containsBox.
    #[og::host(false)]
    fn containsBox(
        /// The outer box.
        r#box: Box3,
        /// The inner box.
        other: Box3,
    ) -> bool;
    /// Whether two boxes overlap or touch, as three.js Box3.intersectsBox.
    #[og::host(false)]
    fn intersectsBox(
        /// The first box.
        a: Box3,
        /// The second box.
        b: Box3,
    ) -> bool;
    /// Whether the box and the sphere overlap, as three.js Box3.intersectsSphere.
    #[og::host(false)]
    fn intersectsSphere(
        /// The box.
        r#box: Box3,
        /// The sphere.
        sphere: Sphere,
    ) -> bool;
    /// The box grown to hold p, as three.js Box3.expandByPoint.
    #[og::host(false)]
    fn expandByPoint(
        /// The box.
        r#box: Box3,
        /// The point.
        p: Vector3,
    ) -> Box3;
    /// The smallest box holding both, as three.js Box3.union.
    #[og::host(false)]
    fn union(
        /// The first box.
        a: Box3,
        /// The second box.
        b: Box3,
    ) -> Box3;
    /// The centre, as three.js Box3.getCenter; the empty box's is the origin.
    #[og::host(false)]
    fn getCenter(
        /// The box.
        r#box: Box3,
    ) -> Vector3;
    /// The size along each axis, as three.js Box3.getSize; the empty box's is zero.
    #[og::host(false)]
    fn getSize(
        /// The box.
        r#box: Box3,
    ) -> Vector3;
    /// The box holding the eight corners transformed by m, as three.js Box3.applyMatrix4.
    #[og::host(false)]
    fn applyMatrix4(
        /// The box.
        r#box: Box3,
        /// The transform.
        m: Matrix4,
    ) -> Box3;
}

/// Pure functions over Sphere, as three.js Sphere's methods, each returning a new value. The value `sphere`.
pub trait SphereMath {
    /// A sphere around the points, as three.js Sphere.setFromPoints: centred on their bounding box's centre, with the radius of the farthest point.
    #[og::host(false)]
    fn fromPoints(
        /// The points.
        points: List<Vector3>,
    ) -> Sphere;
    /// Whether p is inside or on the sphere, as three.js Sphere.containsPoint.
    #[og::host(false)]
    fn containsPoint(
        /// The sphere.
        sphere: Sphere,
        /// The point.
        p: Vector3,
    ) -> bool;
    /// The distance from the surface to p, negative inside, as three.js Sphere.distanceToPoint.
    #[og::host(false)]
    fn distanceToPoint(
        /// The sphere.
        sphere: Sphere,
        /// The point.
        p: Vector3,
    ) -> f32;
    /// Whether two spheres overlap or touch, as three.js Sphere.intersectsSphere.
    #[og::host(false)]
    fn intersectsSphere(
        /// The first sphere.
        a: Sphere,
        /// The second sphere.
        b: Sphere,
    ) -> bool;
    /// Whether the sphere and the box overlap, as three.js Sphere.intersectsBox.
    #[og::host(false)]
    fn intersectsBox(
        /// The sphere.
        sphere: Sphere,
        /// The box.
        r#box: Box3,
    ) -> bool;
    /// The box around the sphere, as three.js Sphere.getBoundingBox.
    #[og::host(false)]
    fn getBoundingBox(
        /// The sphere.
        sphere: Sphere,
    ) -> Box3;
    /// The sphere transformed by m (its radius by m's largest axis scale), as three.js Sphere.applyMatrix4.
    #[og::host(false)]
    fn applyMatrix4(
        /// The sphere.
        sphere: Sphere,
        /// The transform.
        m: Matrix4,
    ) -> Sphere;
}

/// Pure functions over Plane, as three.js Plane's methods, each returning a new value. The value `plane`.
pub trait PlaneMath {
    /// The plane through p with the normal n (normalised), as three.js Plane.setFromNormalAndCoplanarPoint.
    #[og::host(false)]
    fn fromNormalAndCoplanarPoint(
        /// The normal.
        n: Vector3,
        /// A point on the plane.
        p: Vector3,
    ) -> Plane;
    /// The plane through a, b and c, its normal (b - a) x (c - a) normalised (counter-clockwise points face you), as three.js Plane.setFromCoplanarPoints.
    #[og::host(false)]
    fn fromCoplanarPoints(
        /// The first point.
        a: Vector3,
        /// The second point.
        b: Vector3,
        /// The third point.
        c: Vector3,
    ) -> Plane;
    /// The same plane with a unit normal, as three.js Plane.normalize.
    #[og::host(false)]
    fn normalize(
        /// The plane.
        plane: Plane,
    ) -> Plane;
    /// The signed distance from the plane to p, positive on the normal's side, as three.js Plane.distanceToPoint.
    #[og::host(false)]
    fn distanceToPoint(
        /// The plane.
        plane: Plane,
        /// The point.
        p: Vector3,
    ) -> f32;
    /// The point of the plane nearest p, as three.js Plane.projectPoint.
    #[og::host(false)]
    fn projectPoint(
        /// The plane.
        plane: Plane,
        /// The point.
        p: Vector3,
    ) -> Vector3;
    /// Whether the plane passes through the box, as three.js Plane.intersectsBox.
    #[og::host(false)]
    fn intersectsBox(
        /// The plane.
        plane: Plane,
        /// The box.
        r#box: Box3,
    ) -> bool;
    /// Whether the plane passes through the sphere, as three.js Plane.intersectsSphere.
    #[og::host(false)]
    fn intersectsSphere(
        /// The plane.
        plane: Plane,
        /// The sphere.
        sphere: Sphere,
    ) -> bool;
}

/// Pure functions over Frustum, as three.js Frustum's methods. The value `frustum`: `frustum.intersectsBox(frustum.fromCamera(camera, 16 / 9), box)` culls as the renderer would.
pub trait FrustumMath {
    /// The frustum of a view-projection matrix (projection * inverse camera world), as three.js Frustum.setFromProjectionMatrix (WebGL clip space, z from -1 to 1).
    #[og::host(false)]
    fn fromProjectionMatrix(
        /// The view-projection matrix.
        m: Matrix4,
    ) -> Frustum;
    /// The frustum og.Camera sees at an aspect ratio (width over height): its perspective projection (fov, near, far, zoom) or orthographic one (height, zoom), from its position and quaternion; shake, punch and kick, which are visual only, are left out.
    #[og::host(false)]
    fn fromCamera(
        /// The og.Camera resource's value (world.resource(og.Camera)).
        camera: Camera,
        /// The view's width over its height.
        aspect: f32,
    ) -> Frustum;
    /// Whether p is inside the frustum, as three.js Frustum.containsPoint.
    #[og::host(false)]
    fn containsPoint(
        /// The frustum.
        frustum: Frustum,
        /// The point.
        p: Vector3,
    ) -> bool;
    /// Whether the box is at least partly inside, as three.js Frustum.intersectsBox (conservative near the corners, as three.js).
    #[og::host(false)]
    fn intersectsBox(
        /// The frustum.
        frustum: Frustum,
        /// The box.
        r#box: Box3,
    ) -> bool;
    /// Whether the sphere is at least partly inside, as three.js Frustum.intersectsSphere.
    #[og::host(false)]
    fn intersectsSphere(
        /// The frustum.
        frustum: Frustum,
        /// The sphere.
        sphere: Sphere,
    ) -> bool;
}

/// Pure functions over Ray, as three.js Ray's methods. The value `ray`. Each intersection answers the nearest point at or after the origin, or null.
pub trait RayMath {
    /// The point t along the ray, as three.js Ray.at.
    #[og::host(false)]
    fn at(
        /// The ray.
        ray: Ray,
        /// The distance along the direction, in metres.
        t: f32,
    ) -> Vector3;
    /// The distance from p to the nearest point of the ray, as three.js Ray.distanceToPoint.
    #[og::host(false)]
    fn distanceToPoint(
        /// The ray.
        ray: Ray,
        /// The point.
        p: Vector3,
    ) -> f32;
    /// Where the ray enters the box (where it leaves, when it starts inside), as three.js Ray.intersectBox.
    #[og::host(false)]
    fn intersectBox(
        /// The ray.
        ray: Ray,
        /// The box.
        r#box: Box3,
    ) -> Option<Vector3>;
    /// Where the ray meets the sphere (where it leaves, when it starts inside), as three.js Ray.intersectSphere.
    #[og::host(false)]
    fn intersectSphere(
        /// The ray.
        ray: Ray,
        /// The sphere.
        sphere: Sphere,
    ) -> Option<Vector3>;
    /// Where the ray meets the plane (its origin when it lies in the plane), as three.js Ray.intersectPlane; null when parallel or pointing away.
    #[og::host(false)]
    fn intersectPlane(
        /// The ray.
        ray: Ray,
        /// The plane.
        plane: Plane,
    ) -> Option<Vector3>;
    /// Where the ray meets the triangle a, b, c, as three.js Ray.intersectTriangle; with backfaceCulling a triangle facing away (clockwise from the origin) is missed.
    #[og::host(false)]
    fn intersectTriangle(
        /// The ray.
        ray: Ray,
        /// The first corner.
        a: Vector3,
        /// The second corner.
        b: Vector3,
        /// The third corner.
        c: Vector3,
        /// Miss triangles facing away.
        #[og::default(false)]
        backfaceCulling: bool,
    ) -> Option<Vector3>;
}

/// Pure functions over Color (linear RGB), as three.js Color's methods with colour management on: hex and HSL are sRGB, converted to and from linear as three.js does. The value `color`: `color.fromHex(0xff8800)`. The same bits on every host (no Math.pow).
pub trait ColorMath {
    /// The linear colour of an sRGB hex number, as new three.js Color(0xrrggbb).
    #[og::host(false)]
    fn fromHex(
        /// 0xrrggbb, sRGB.
        hex: u32,
    ) -> Color;
    /// The sRGB hex number of a linear colour, each channel clamped to 0..1 and rounded, as three.js Color.getHex.
    #[og::host(false)]
    fn toHex(
        /// The colour.
        c: Color,
    ) -> u32;
    /// a + (b - a) * t in linear RGB, as three.js Color.lerpColors.
    #[og::host(false)]
    fn lerp(
        /// The value at t = 0.
        a: Color,
        /// The value at t = 1.
        b: Color,
        /// The fraction.
        t: f32,
    ) -> Color;
    /// The linear colour of sRGB hue, saturation and lightness, as three.js Color.setHSL (hue wraps, saturation and lightness clamp to 0..1).
    #[og::host(false)]
    fn fromHsl(
        /// The hue, 0 to 1 around the wheel (0 red, 1/3 green, 2/3 blue).
        h: f32,
        /// The saturation, 0 to 1.
        s: f32,
        /// The lightness, 0 to 1.
        l: f32,
    ) -> Color;
}

/// JavaScript's Math functions whose results differ between JavaScript engines (Math.sin, Math.pow and the rest are only approximations, and V8, JavaScriptCore and SpiderMonkey round them differently), written with + - * / and sqrt only: the same bits on every host and every browser. The value `math`: `math.sin(a)`. A system whose result reaches the world (lockstep, replays, saves) uses these; `og check` names each Math call that should be one in a game with og.Lockstep.
/// Math.sqrt, Math.abs, Math.floor, Math.round, Math.min and Math.max are exact everywhere; math.sqrt is Math.sqrt.
pub trait ScalarMath {
    /// The sine of x radians, as Math.sin.
    #[og::host(false)]
    fn sin(
        /// The angle, in radians.
        x: f64,
    ) -> f64;
    /// The cosine of x radians, as Math.cos.
    #[og::host(false)]
    fn cos(
        /// The angle, in radians.
        x: f64,
    ) -> f64;
    /// The tangent of x radians, as Math.tan.
    #[og::host(false)]
    fn tan(
        /// The angle, in radians.
        x: f64,
    ) -> f64;
    /// The arcsine, as Math.asin: -pi/2 to pi/2, NaN outside -1 to 1.
    #[og::host(false)]
    fn asin(
        /// The sine.
        x: f64,
    ) -> f64;
    /// The arccosine, as Math.acos: 0 to pi, NaN outside -1 to 1.
    #[og::host(false)]
    fn acos(
        /// The cosine.
        x: f64,
    ) -> f64;
    /// The arctangent, as Math.atan: -pi/2 to pi/2.
    #[og::host(false)]
    fn atan(
        /// The tangent.
        x: f64,
    ) -> f64;
    /// The angle of the point (x, y) from +x, as Math.atan2: -pi to pi, 0 at the origin.
    #[og::host(false)]
    fn atan2(
        /// The y coordinate.
        y: f64,
        /// The x coordinate.
        x: f64,
    ) -> f64;
    /// e to the x, as Math.exp.
    #[og::host(false)]
    fn exp(
        /// The exponent.
        x: f64,
    ) -> f64;
    /// The natural logarithm, as Math.log: -Infinity at 0, NaN below.
    #[og::host(false)]
    fn log(
        /// The value.
        x: f64,
    ) -> f64;
    /// The square root, as Math.sqrt (correctly rounded on every host, so the same bits): NaN below 0. Here so that every Math function a system uses has its `math` name.
    #[og::host(false)]
    fn sqrt(
        /// The value.
        x: f64,
    ) -> f64;
    /// x to the y, as Math.pow and `**`: an integer y is multiplication by squaring (x * x for 2), any other y exp(y log x), NaN for a negative x.
    #[og::host(false)]
    fn pow(
        /// The base.
        x: f64,
        /// The exponent.
        y: f64,
    ) -> f64;
}

/// Vector3's pure functions: `vec3.add(a, b)`, `vec3.normalize(v)`, `vec3.applyQuaternion(v, q)`.
#[og::value]
pub const vec3: Vector3Math = value;

/// Vector2's pure functions: `vec2.add(a, b)`, `vec2.rotateAround(v, c, angle)`.
#[og::value]
pub const vec2: Vector2Math = value;

/// Quaternion's pure functions: `quat.multiply(a, b)`, `quat.slerp(a, b, t)`, `quat.fromEuler({ x, y, z })`.
#[og::value]
pub const quat: QuaternionMath = value;

/// Matrix4's pure functions: `mat4.multiply(a, b)`, `mat4.invert(m)`, `mat4.transformPoint(m, p)`.
#[og::value]
pub const mat4: Matrix4Math = value;

/// Box3's pure functions: `box3.fromPoints(points)`, `box3.intersectsBox(a, b)`.
#[og::value]
pub const box3: Box3Math = value;

/// Sphere's pure functions: `sphere.containsPoint(s, p)`.
#[og::value]
pub const sphere: SphereMath = value;

/// Plane's pure functions: `plane.distanceToPoint(pl, p)`.
#[og::value]
pub const plane: PlaneMath = value;

/// Frustum's pure functions: `frustum.fromCamera(camera, aspect)`, `frustum.intersectsBox(f, box)`.
#[og::value]
pub const frustum: FrustumMath = value;

/// Ray's pure functions: `ray.intersectBox(r, box)`, `ray.intersectTriangle(r, a, b, c)`.
#[og::value]
pub const ray: RayMath = value;

/// Color's pure functions: `color.fromHex(0xff8800)`, `color.toHex(c)`, `color.fromHsl(h, s, l)`.
#[og::value]
pub const color: ColorMath = value;

/// Math's functions with the same bits on every host: `math.sin(a)`, `math.atan2(y, x)`, `math.pow(x, y)`, `math.sqrt(x)`.
#[og::value]
pub const math: ScalarMath = value;
