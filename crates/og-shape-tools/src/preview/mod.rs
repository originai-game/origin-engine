//! Model inspection framing in source coordinates. The CLI draws these cameras with og-render.
use crate::{ExportError, Scene};
use og_core::math::double;
use og_shape::math::DVec3;
mod sheet;
pub use sheet::*;

/// An RGBA image, 8 bits per channel, rows top to bottom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// Turntable settings. The zero value is four 256 × 256 views.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Preview {
    /// Pixels across; 0 is 256.
    pub width: u32,
    /// Pixels down; 0 is the width.
    pub height: u32,
    /// Views evenly around the turntable; 0 is 4.
    pub views: u32,
    /// Camera height above the horizon, radians; `None` is 25°. Must lie
    /// in [0, π/2]: at 0 a level view sees the ground edge on.
    pub elevation: Option<f64>,
    /// Azimuth of the first view, radians from the side the kernel's −Y
    /// looks at (the front), turning counter-clockwise seen from above.
    pub azimuth: f64,
    /// Leave the real edges out.
    pub no_edges: bool,
    /// Leave the ground and its shadow out.
    pub no_ground: bool,
    /// Perspective: the vertical field of view, radians, in (0, π/3];
    /// `None` is orthographic. The camera stands as far off as fits the
    /// scene's bounding sphere into 92 % of the smaller side, as the
    /// orthographic view's scale does.
    pub fov: Option<f64>,
    /// Colour only: no light, so every pixel is its material's colour
    /// times its map and vertex colour. Edges and the ground stay unless
    /// [`Preview::no_edges`] and [`Preview::no_ground`] leave them out.
    pub unlit: bool,
    /// The box the camera frames and the ground lies under, corner to
    /// corner; `None` is the scene's own. One box for every frame of a
    /// motion keeps the camera still while the scene moves in it.
    pub frame: Option<(DVec3, DVec3)>,
    /// Off the model, alpha 0 (the ground and its shadow are not drawn):
    /// a cut-out, whose alpha is the model's silhouette.
    pub transparent: bool,
    /// One view from this camera instead of the turntable; `views`,
    /// `elevation` and `azimuth` are not read. Orthographic, it looks
    /// along `target − eye` at the framed box's centre; with
    /// [`Preview::fov`], it stands at `eye`.
    pub aim: Option<Aim>,
}

/// A camera given by where it stands and looks, in the scene's frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    /// Where the camera stands.
    pub eye: DVec3,
    /// The point it looks at.
    pub target: DVec3,
    /// Which way is up in the image; it need not be square to the view.
    pub up: DVec3,
}

/// Where a view looks from, in the scene's frame (kernel units, +Z up).
/// For three.js: a camera at `position` with this `up`, looking at
/// `target`; `PerspectiveCamera(fov in degrees, width / height)`, or an
/// `OrthographicCamera` `ortho_height` tall and `ortho_height × width /
/// height` wide. Pixel (0, 0) is the image's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewCamera {
    /// The eye. Orthographic: on the view's axis, three bounding-sphere
    /// radii from the target (any point on that line sees the same).
    pub position: DVec3,
    /// The point at the image's centre: the centre of the scene's box.
    pub target: DVec3,
    /// The image's up, a unit vector square to the view.
    pub up: DVec3,
    /// The vertical field of view, radians; `None` is orthographic.
    pub fov: Option<f64>,
    /// Orthographic: the scene units the image's height spans; 0 in
    /// perspective.
    pub ortho_height: f64,
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

pub(crate) const BACKGROUND: [u8; 3] = [246, 246, 244];

/// The longest side of a preview image, in pixels.
pub const MAX_SIDE: u32 = 8192;
/// The most views of one preview.
pub const MAX_VIEWS: u32 = 720;
/// The most pixels of one preview, all its views together (2²⁸: a
/// gigabyte of RGBA).
pub const MAX_PIXELS: u64 = 1 << 28;

/// Frame each view around the placed geometry or a shared animation box.
pub fn cameras(scene: &Scene, d: &Preview) -> Result<Vec<ViewCamera>, ExportError> {
    // The same checks as export, and each part's pose.
    let placed = crate::export::check(scene)?;
    let width = if d.width == 0 { 256 } else { d.width };
    let height = if d.height == 0 { width } else { d.height };
    let views = match (d.aim, d.views) {
        (Some(_), _) => 1,
        (None, 0) => 4,
        (None, n) => n,
    };
    // Bounds, so a caller that passes a request on need not check it:
    // an image side, the views, and the pixels of them all.
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(ExportError::TooLarge(format!(
            "{width} x {height} pixels; a side is at most {MAX_SIDE}"
        )));
    }
    if views > MAX_VIEWS {
        return Err(ExportError::TooLarge(format!(
            "{views} views; at most {MAX_VIEWS}"
        )));
    }
    let pixels = u64::from(width) * u64::from(height) * u64::from(views);
    if pixels > MAX_PIXELS {
        return Err(ExportError::TooLarge(format!(
            "{views} views of {width} x {height} are {pixels} pixels; at most {MAX_PIXELS} in all"
        )));
    }
    let elevation = d.elevation.unwrap_or(double::to_radians(25.0));
    if !(0.0..=double::PI / 2.0).contains(&elevation) || !d.azimuth.is_finite() {
        return Err(ExportError::NotFinite("the preview's elevation".into()));
    }
    if let Some(f) = d.fov
        && !(f > 0.0 && f <= double::PI / 3.0)
    {
        return Err(ExportError::NotFinite(
            "the preview's field of view (over 0, at most pi/3)".into(),
        ));
    }
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for (p, m) in scene.parts.iter().zip(placed) {
        for &v in p.solid.triangles.iter().flatten() {
            let q = m.apply(p.solid.positions[v as usize]);
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    if lo.x > hi.x {
        // Nothing to draw: the background only.
        lo = DVec3::ZERO;
        hi = DVec3::ZERO;
    }
    if let Some((a, b)) = d.frame {
        if !(a.is_finite() && b.is_finite()) {
            return Err(ExportError::NotFinite("the preview's frame".into()));
        }
        lo = a.min(b);
        hi = a.max(b);
    }
    let centre = (lo + hi) * 0.5;
    let radius = ((hi - lo) * 0.5).length().max(1e-9);
    let fit = f64::from(width.min(height)) * 0.5 * 0.92 / radius;
    // Perspective: the distance at which
    // the bounding sphere's silhouette fills 92 % of the smaller side:
    // tan(half-angle) = t, so radius / distance = t / √(1 + t²).
    let lens = d.fov.map(|f| {
        let tan = double::tan(f * 0.5);
        let t = 0.92 * tan * f64::from(width.min(height)) / f64::from(height);
        radius * (1.0 + t * t).sqrt() / t
    });
    let (se, ce) = double::sin_cos(elevation);
    // An aimed camera: the direction from the scene to it, and its right.
    let aimed = match d.aim {
        Some(a) => {
            let toward = (a.eye - a.target).normalize_or_zero();
            let right = a.up.cross(toward).normalize_or_zero();
            if !(a.eye.is_finite() && a.target.is_finite())
                || toward == DVec3::ZERO
                || right == DVec3::ZERO
            {
                return Err(ExportError::NotFinite(
                    "the preview's camera (an eye apart from its target, an up not along the view)"
                        .into(),
                ));
            }
            Some((a, toward, right))
        }
        None => None,
    };
    let mut out = Vec::with_capacity(views as usize);
    for k in 0..views {
        let az = d.azimuth + double::TAU * (f64::from(k) / f64::from(views));
        let (sa, ca) = double::sin_cos(az);
        // At azimuth 0 the camera stands at −Y looking at +Y.
        let (toward, right) = match aimed {
            Some((_, toward, right)) => (toward, right),
            // From the scene to the camera.
            None => (DVec3::new(sa * ce, -ca * ce, se), DVec3::new(ca, sa, 0.0)),
        };
        // Perspective from an aimed camera stands at its eye.
        let eye = |dist: f64| match aimed {
            Some((a, ..)) => a.eye,
            None => centre + toward * dist,
        };
        // Right-handed: right × up = toward; up leans to +Z.
        let up = toward.cross(right);
        out.push(ViewCamera {
            position: match lens {
                Some(dist) => eye(dist),
                None => centre + toward * (radius * 3.0),
            },
            target: match (aimed, lens) {
                (Some((a, ..)), Some(_)) => a.target,
                _ => centre,
            },
            up,
            fov: d.fov,
            ortho_height: if lens.is_some() {
                0.0
            } else {
                f64::from(height) / fit
            },
            width,
            height,
        });
    }
    Ok(out)
}
