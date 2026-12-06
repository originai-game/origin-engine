//! Two-dimensional outlines in three.js's words: og.Shape and og.Path2 are three.js's Shape and Path, built by the same calls (moveTo, lineTo, bezierCurveTo, arc, absarc, ellipse, closePath, ...) and flattened to points by getPoints. og.render.shapeGeometry, extrudeGeometry and sweepGeometry take them; only their points cross to the engine.
//! They are TypeScript values, not world state: the geometry made from them is what the world keeps. Points come from basic arithmetic (no Math.sin), so they are the same on every host. A `type model` asset writes the same calls as text.
#![og::module(shapes, place = root, core(Path2, Shape))]

/// A shape's holes, as three.js Shape.holes: an array; push a path to add a hole.
pub trait PathList {
    /// How many holes.
    #[og::prop]
    #[og::host(false)]
    const length: u32;
    /// Add a hole (Array.push).
    #[og::host(false)]
    fn push(
        /// The hole's outline, either winding.
        path: Path2,
    ) -> u32;
}

/// An outline of curves, as three.js Path: each call adds a curve from the current point (moveTo only moves it). Every method but getPoints returns the path, so calls chain.
pub trait Path2 {
    /// Move the current point without drawing, as three.js Path.moveTo.
    #[og::host(false)]
    fn moveTo(
        /// x.
        x: f32,
        /// y.
        y: f32,
    ) -> This;
    /// A straight line to (x, y), as three.js Path.lineTo.
    #[og::host(false)]
    fn lineTo(
        /// x.
        x: f32,
        /// y.
        y: f32,
    ) -> This;
    /// A quadratic Bézier curve through one control point to (x, y), as three.js Path.quadraticCurveTo.
    #[og::host(false)]
    fn quadraticCurveTo(
        /// The control point's x.
        cpX: f32,
        /// The control point's y.
        cpY: f32,
        /// The end's x.
        x: f32,
        /// The end's y.
        y: f32,
    ) -> This;
    /// A cubic Bézier curve through two control points to (x, y), as three.js Path.bezierCurveTo.
    #[og::host(false)]
    fn bezierCurveTo(
        /// The first control point's x.
        cp1X: f32,
        /// The first control point's y.
        cp1Y: f32,
        /// The second control point's x.
        cp2X: f32,
        /// The second control point's y.
        cp2Y: f32,
        /// The end's x.
        x: f32,
        /// The end's y.
        y: f32,
    ) -> This;
    /// A Catmull-Rom spline from the current point through the points, as three.js Path.splineThru (a SplineCurve).
    #[og::host(false)]
    fn splineThru(
        /// The points it passes through, in order.
        points: List<Vector2>,
    ) -> This;
    /// A circular arc centred at (x, y) from the current point, as three.js Path.arc.
    #[og::host(false)]
    fn arc(
        /// The centre's x, from the current point.
        x: f32,
        /// The centre's y, from the current point.
        y: f32,
        /// The radius.
        radius: f32,
        /// Where it starts, from +x towards +y.
        startAngle: f32,
        /// Where it ends.
        endAngle: f32,
        /// Go clockwise.
        #[og::default(false)]
        clockwise: bool,
    ) -> This;
    /// A circular arc centred at (x, y), as three.js Path.absarc: a line joins it to the current point when they differ.
    #[og::host(false)]
    fn absarc(
        /// The centre's x.
        x: f32,
        /// The centre's y.
        y: f32,
        /// The radius.
        radius: f32,
        /// Where it starts, from +x towards +y.
        startAngle: f32,
        /// Where it ends.
        endAngle: f32,
        /// Go clockwise.
        #[og::default(false)]
        clockwise: bool,
    ) -> This;
    /// An elliptic arc centred at (x, y) from the current point, as three.js Path.ellipse.
    #[og::host(false)]
    fn ellipse(
        /// The centre's x, from the current point.
        x: f32,
        /// The centre's y, from the current point.
        y: f32,
        /// The radius along x.
        xRadius: f32,
        /// The radius along y.
        yRadius: f32,
        /// Where it starts.
        startAngle: f32,
        /// Where it ends.
        endAngle: f32,
        /// Go clockwise.
        #[og::default(false)]
        clockwise: bool,
        /// The ellipse's turn round its centre.
        #[og::default(0)]
        rotation: f32,
    ) -> This;
    /// An elliptic arc centred at (x, y), as three.js Path.absellipse.
    #[og::host(false)]
    fn absellipse(
        /// The centre's x.
        x: f32,
        /// The centre's y.
        y: f32,
        /// The radius along x.
        xRadius: f32,
        /// The radius along y.
        yRadius: f32,
        /// Where it starts.
        startAngle: f32,
        /// Where it ends.
        endAngle: f32,
        /// Go clockwise.
        #[og::default(false)]
        clockwise: bool,
        /// The ellipse's turn round its centre.
        #[og::default(0)]
        rotation: f32,
    ) -> This;
    /// Start at the first point and draw lines through the rest, as three.js Path.setFromPoints.
    #[og::host(false)]
    fn setFromPoints(
        /// The points.
        points: List<Vector2>,
    ) -> This;
    /// A line back to the first point when the outline does not end there, as three.js CurvePath.closePath.
    #[og::host(false)]
    fn closePath() -> This;
    /// The outline as points, as three.js CurvePath.getPoints: each curve divided into `divisions` (an ellipse twice as many, a spline as many per point, a line one), repeated points dropped.
    #[og::host(false)]
    fn getPoints(
        /// Divisions per curve.
        #[og::default(12)]
        divisions: u32,
    ) -> List<Vector2>;
}

/// An outline with holes, as three.js Shape.
#[og::aliases("three.js Shape, 2D path, polygon with holes, outline, Godot Path2D, vector shape")]
pub trait Shape: Path2 {
    /// The holes: `shape.holes.push(hole)`.
    #[og::prop]
    #[og::host(false)]
    const holes: PathList;
    /// The outline's and the holes' points, as three.js Shape.extractPoints.
    #[og::host(false)]
    fn extractPoints(
        /// Divisions per curve.
        #[og::default(12)]
        divisions: u32,
    ) -> ShapePoints;
}

/// og.Path2: `new og.Path2(points?)`.
pub trait Path2Class {
    /// A path, through the points when given (setFromPoints).
    #[og::host(false)]
    fn new(
        /// Points to start from.
        #[og::optional]
        points: Option<List<Vector2>>,
    ) -> Path2;
}

/// og.Shape: `new og.Shape(points?)`.
pub trait ShapeClass {
    /// A shape, through the points when given (setFromPoints).
    #[og::host(false)]
    fn new(
        /// Points to start from.
        #[og::optional]
        points: Option<List<Vector2>>,
    ) -> Shape;
}

/// three.js's Path (named Path2 beside og.path's 3D paths): `new og.Path2().moveTo(0, 0).lineTo(1, 0)`.
#[og::value]
pub const Path2: Path2Class = value;

/// three.js's Shape: `const s = new og.Shape(); s.moveTo(0, 0).lineTo(1, 0).lineTo(0, 1); s.holes.push(hole)`.
#[og::value]
pub const Shape: ShapeClass = value;
