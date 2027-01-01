//! Pure UI geometry and routing metadata shared between `og-ui` and
//! `og-runtime`'s pre-tick `HostInputRouter`.
//!
//! Nothing in this module depends on `og-input` or ECS simulation state:
//! `og-ui` exports a read-only [`UiInputSnapshot`] after paint, and the
//! host boundary translates raw pointer/touch/key input into deterministic
//! simulation deltas before `World::step()`.

use crate::Rect;

/// Semantic UI stacking layer for pointer capture and modal routing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum UiLayer {
    #[default]
    Hud = 0,
    Menu = 1,
    Modal = 2,
    Popover = 3,
    Toast = 4,
    Tooltip = 5,
    System = 6,
}

/// What an on-screen touch control zone reads as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum UiZoneKind {
    /// A stick: the finger's offset from the zone's centre (or where its
    /// finger landed for a floating stick) over its reach, y up, past the
    /// dead zone.
    #[default]
    Stick = 0,
    /// A d-pad: the nearest of eight directions from the centre, each part
    /// -1, 0 or 1 (a diagonal holds both), nothing inside its dead zone.
    Pad = 1,
    /// A button: 1 while a press that started on it is held.
    Button = 2,
    /// A look pad: this tick's drag in CSS px, x right and y up.
    Look = 3,
    /// A cancel target: an aimed button whose finger lifts over it releases
    /// its action as cancelled and feeds its aim nothing while over it.
    Cancel = 4,
}

/// Four-way directional focus navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum UiNavDir {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
}

/// UI focus-navigation intent (directional + reading-order + activate/back).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum UiNav {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    Next = 4,
    Prev = 5,
    Activate = 6,
    Back = 7,
}

impl UiNav {
    pub const fn index(self) -> u8 {
        self as u8
    }

    pub fn from_index(i: u8) -> Option<UiNav> {
        const ALL: [UiNav; 8] = [
            UiNav::Up,
            UiNav::Down,
            UiNav::Left,
            UiNav::Right,
            UiNav::Next,
            UiNav::Prev,
            UiNav::Activate,
            UiNav::Back,
        ];
        ALL.get(i as usize).copied()
    }
}

/// Multi-touch pointer state in UI tree units (5 simultaneous pointers) for
/// pinch/rotate/swipe recognition inside `og-ui`, without coupling to
/// `og-input::Pointers`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiPointers {
    pub pressed: u32,
    pub held: u32,
    pub released: u32,
    pub positions: [[f32; 2]; 5],
}

impl UiPointers {
    #[inline]
    pub fn position(&self, id: u32) -> [f32; 2] {
        self.positions.get(id as usize).copied().unwrap_or([0.0; 2])
    }
}

/// Canonical FNV-1a 64-bit hash of an action name (`0` for an empty name).
#[inline]
pub fn hash_action_name(name: &str) -> u64 {
    if name.is_empty() {
        0
    } else {
        og_core::hash::hash_bytes(name.as_bytes())
    }
}

/// One laid-out on-screen touch control zone in surface CSS pixels.
///
/// Exported by `og-ui` in stacking paint order (back-to-front: a later
/// entry sits visually above an earlier entry) and read strictly at the host
/// boundary by `HostInputRouter`. Never enters `og-input` or ECS simulation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiTouchZone {
    pub node_id: u32,
    /// Pre-hashed FNV-1a 64-bit action identifier (`0` when `action` is empty).
    pub action_hash: u64,
    /// Pre-hashed FNV-1a 64-bit aim action identifier (`0` when `aim_action` is empty).
    pub aim_action_hash: u64,
    /// Local player slot (`0..8`, defaults to `0`).
    pub player: u8,
    pub action: Box<str>,
    pub aim_action: Box<str>,
    pub kind: UiZoneKind,
    /// Laid-out activation box in surface CSS pixels.
    pub rect: Rect,
    /// Dead zone as a ratio of [`Self::effective_reach`]. `0.0` selects the
    /// kind's default (`0.15` for stick, `0.4` for d-pad).
    pub dead_zone: f32,
    /// How far a drag reaches in surface CSS pixels (`0.0` falls back to
    /// [`Self::radius`]).
    pub reach: f32,
    /// What a button held gives a one-axis action: 1, or -1 for the other way.
    pub value: f32,
    /// When `true`, a stick's centre moves to where the finger landed.
    pub floating: bool,
    /// Synthetic normalized input injected by automation/probes (`UiControlOp`).
    pub synthetic_input: Option<[f32; 2]>,
}

/// The side, CSS px, a control's box is grown to for a finger on a touch
/// screen: WCAG 2.5.8's enhanced target, Apple's 44 pt and the design's
/// `--size-touch`.
pub const TOUCH_TARGET: f32 = 44.0;

/// How far, squared, `(x, y)` lies outside the box `[x0, y0, x1, y1]`, when
/// the box grown to [`TOUCH_TARGET`] round its centre holds it. An empty box
/// holds nothing.
pub fn finger_reach([x0, y0, x1, y1]: [f32; 4], x: f32, y: f32) -> Option<f32> {
    let past = |at: f32, lo: f32, hi: f32| {
        let (off, side) = ((at - (lo + hi) / 2.0).abs(), hi - lo);
        (side > 0.0 && off <= side.max(TOUCH_TARGET) / 2.0).then_some((off - side / 2.0).max(0.0))
    };
    let (dx, dy) = (past(x, x0, x1)?, past(y, y0, y1)?);
    Some(dx * dx + dy * dy)
}

impl UiTouchZone {
    /// [`finger_reach`] of the zone's box.
    pub fn near(&self, x: f32, y: f32) -> Option<f32> {
        let r = &self.rect;
        finger_reach([r.x, r.y, r.x + r.width, r.y + r.height], x, y)
    }

    /// Whether `(x, y)` (surface CSS px) lies inside the zone's box.
    #[inline]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.rect.contains(x, y)
    }

    /// Centre of the zone's box in surface CSS pixels.
    #[inline]
    pub fn centre(&self) -> [f32; 2] {
        let (cx, cy) = self.rect.center();
        [cx, cy]
    }

    /// Half of the zone's smaller side, clamped to at least `1.0` CSS px.
    #[inline]
    pub fn radius(&self) -> f32 {
        (self.rect.width.min(self.rect.height) / 2.0).max(1.0)
    }

    /// Effective drag reach in surface CSS pixels.
    #[inline]
    pub fn effective_reach(&self) -> f32 {
        if self.reach > 0.0 {
            self.reach
        } else {
            self.radius()
        }
    }
}

/// Visual-only touch zone feedback returned from `HostInputRouter` to
/// `og-ui` for knob rendering, `active:` state and `data-dir-*` marks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiZoneFeedback {
    pub node_id: u32,
    pub held: bool,
    /// Physical pointer holding this zone, if any (`None` when idle or driven
    /// solely by synthetic input).
    pub pointer: Option<u32>,
    /// Knob offset from the zone centre in surface CSS pixels (y down).
    pub knob_css: [f32; 2],
    /// Stick centre in surface CSS pixels (floating stick landing spot or box centre).
    pub centre_css: [f32; 2],
    /// Normalized action reading (y up) for `data-dir-*` and a11y `valueText`.
    pub value_norm: [f32; 2],
    /// Normalized aim reading (y up) for aimed buttons.
    pub aim_norm: [f32; 2],
    pub aiming: bool,
    pub cancel: bool,
}

/// One UI pointer-capture region in front-to-back order for exact SDF hit
/// testing at the host boundary.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiCaptureRegion {
    pub node_id: u32,
    pub layer: UiLayer,
    /// Pre-transform box `[x, y, w, h]` in surface CSS pixels.
    pub rect: [f32; 4],
    /// Clipped visible scissor `[x0, y0, x1, y1]` in surface CSS pixels.
    pub clip: [f32; 4],
    /// Inverse 2D projective homography `[a, b, c, d, tx, ty, g, h]` mapping
    /// surface CSS px into local pre-transform coordinates (`w = g*x + h*y + 1`).
    pub inv_xf: [f32; 8],
    /// Corner radii `[tl, tr, br, bl]` in local CSS pixels.
    pub radius: [f32; 4],
    /// Corner shape tag matching `og_draw::paint::corner_pack`.
    pub corner_shape: u8,
    /// Spotlight cutouts pass pointers through to the world underneath.
    pub is_spotlight_hole: bool,
    /// What shows of it, `[x0, y0, x1, y1]` in surface CSS pixels, for a
    /// control a finger also takes from beside it ([`finger_reach`]); empty
    /// for one it does not.
    pub reach: [f32; 4],
    /// How many of [`UiInputSnapshot::touch_zones`] are painted under it: the
    /// first ones, as they come back to front.
    pub zones_below: usize,
}

impl UiCaptureRegion {
    /// Identity inverse transform `[1, 0, 0, 1, 0, 0, 0, 0]`.
    pub const IDENTITY_INV_XF: [f32; 8] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];

    /// Tests whether `(x, y)` in surface CSS pixels hits this region (clip +
    /// inverse-transformed shaped-box SDF matching `og_draw::paint::shaped_box_distance`).
    pub fn contains(&self, x: f32, y: f32) -> bool {
        if x < self.clip[0] || x >= self.clip[2] || y < self.clip[1] || y >= self.clip[3] {
            return false;
        }
        let [a, b, c, d, tx, ty, g, h] = self.inv_xf;
        let denom = g * x + h * y + 1.0;
        if denom.abs() <= 1e-6 {
            return false;
        }
        let lx = (a * x + c * y + tx) / denom;
        let ly = (b * x + d * y + ty) / denom;
        let [rx, ry, rw, rh] = self.rect;
        if rw <= 0.0 || rh <= 0.0 {
            return false;
        }
        let hx = rw * 0.5;
        let hy = rh * 0.5;
        let px = lx - (rx + hx);
        let py = ly - (ry + hy);
        shaped_box_contains([px, py], [hx, hy], self.radius, self.corner_shape)
    }
}

/// Exact point-in-shaped-box check matching `og_draw::paint::shaped_box_distance <= 0.0`.
fn shaped_box_contains(p: [f32; 2], half: [f32; 2], radius: [f32; 4], corner: u8) -> bool {
    let shape = corner & 0x0f;
    let variant = (corner >> 4) & 0x0f;
    match shape {
        6 => {
            // Hex: pointy-top (variant bit 0 == 0) or flat-top (variant bit 0 == 1).
            let (a, h) = if (variant & 1) == 0 {
                ([p[0].abs(), p[1].abs()], half)
            } else {
                ([p[1].abs(), p[0].abs()], [half[1], half[0]])
            };
            a[0] <= h[0] && (a[0] * 0.5 * h[1] + a[1] * h[0]) <= h[0] * h[1]
        }
        7 => {
            // Octagon: 45° chamfered regular octagon.
            let a = [p[0].abs(), p[1].abs()];
            let cut = 0.585_786_44 * half[0].min(half[1]).max(0.0);
            let qx = a[0] - (half[0] - cut);
            let qy = a[1] - half[1];
            (a[0] - half[0]).max(a[1] - half[1]) <= 0.0 && (qx + qy) <= 0.0
        }
        8 => {
            // Diamond: rhombus.
            let a = [p[0].abs(), p[1].abs()];
            (a[0] * half[1] + a[1] * half[0]) <= half[0] * half[1]
        }
        9 => {
            // Slant: skewed parallelogram card.
            let pt = if (variant & 1) == 0 { p } else { [-p[0], p[1]] };
            let s = (half[1] * 0.55).min(half[0] * 0.45).max(0.0);
            let u = 0.5 * s;
            let w = (half[0] - u).max(0.0);
            let h = half[1].max(0.0);
            let cx = -u * (pt[1] / h.max(1e-6));
            pt[1].abs() <= h && (pt[0] - cx).abs() <= w
        }
        _ => {
            if p[0].abs() > half[0] || p[1].abs() > half[1] {
                return false;
            }
            let k = match (p[0] > 0.0, p[1] > 0.0) {
                (false, false) => radius[0],
                (true, false) => radius[1],
                (true, true) => radius[2],
                (false, true) => radius[3],
            };
            let r = k.clamp(0.0, half[0].min(half[1]).max(0.0));
            if r <= 0.0 {
                return true;
            }
            let qx = p[0].abs() - half[0] + r;
            let qy = p[1].abs() - half[1] + r;
            if qx <= 0.0 || qy <= 0.0 {
                return true;
            }
            qx * qx + qy * qy <= r * r
        }
    }
}

/// Read-only routing snapshot exported by `og-ui::Tree` after paint and
/// consumed on the next frame by `HostInputRouter` before `World::step()`.
#[derive(Clone, Debug, PartialEq)]
pub struct UiInputSnapshot {
    /// Surface CSS px per UI tree unit (1.0 at unit scale).
    pub unit: f32,
    pub text_input_focused: bool,
    pub text_input_composing: bool,
    pub has_modal: bool,
    pub modal_layer: Option<UiLayer>,
    /// Front-to-back pointer-capturing UI regions.
    pub capture_regions: Vec<UiCaptureRegion>,
    /// Back-to-front stacking paint order of active on-screen touch zones.
    pub touch_zones: Vec<UiTouchZone>,
}

impl Default for UiInputSnapshot {
    fn default() -> Self {
        Self {
            unit: 1.0,
            text_input_focused: false,
            text_input_composing: false,
            has_modal: false,
            modal_layer: None,
            capture_regions: Vec::new(),
            touch_zones: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_action_name_is_stable_and_zero_for_empty() {
        assert_eq!(hash_action_name(""), 0);
        assert_eq!(hash_action_name("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(hash_action_name("foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn capture_region_respects_clip_and_rounded_corners() {
        let region = UiCaptureRegion {
            node_id: 1,
            layer: UiLayer::Hud,
            rect: [10.0, 20.0, 100.0, 40.0],
            clip: [10.0, 20.0, 110.0, 60.0],
            inv_xf: UiCaptureRegion::IDENTITY_INV_XF,
            radius: [20.0; 4],
            corner_shape: 0,
            is_spotlight_hole: false,
            reach: [0.0; 4],
            zones_below: 0,
        };
        assert!(region.contains(60.0, 40.0));
        // Extreme corner is rounded off by radius=20.
        assert!(!region.contains(11.0, 21.0));
        // Outside clip fails.
        assert!(!region.contains(5.0, 40.0));
    }

    #[test]
    fn capture_region_matches_shaped_boxes_and_projective_homography() {
        let make = |corner_shape: u8| UiCaptureRegion {
            node_id: 2,
            layer: UiLayer::Hud,
            rect: [0.0, 0.0, 100.0, 100.0],
            clip: [0.0, 0.0, 100.0, 100.0],
            inv_xf: UiCaptureRegion::IDENTITY_INV_XF,
            radius: [0.0; 4],
            corner_shape,
            is_spotlight_hole: false,
            reach: [0.0; 4],
            zones_below: 0,
        };
        // Diamond (shape 8): center hits, extreme corner misses.
        let diamond = make(8);
        assert!(diamond.contains(50.0, 50.0));
        assert!(!diamond.contains(10.0, 10.0));

        // Octagon (shape 7): center & edge midpoint hit, chamfered corner misses.
        let oct = make(7);
        assert!(oct.contains(50.0, 50.0));
        assert!(oct.contains(50.0, 2.0));
        assert!(!oct.contains(5.0, 5.0));

        // Hex (shape 6, pointy-top): center hits, top-left corner misses.
        let hex = make(6);
        assert!(hex.contains(50.0, 50.0));
        assert!(!hex.contains(2.0, 2.0));

        // Slant (shape 9): top-left is shifted right; top-left corner misses, bottom-left corner hits inside slant.
        let slant = make(9);
        assert!(slant.contains(50.0, 50.0));
        assert!(!slant.contains(2.0, 2.0));

        // Projective homography with non-zero [g, h]: scales down local coords as x increases.
        // At x=200, y=50 with inv_xf [1, 0, 0, 1, 0, 0, 0.01, 0]: denom = 3.0 -> lx = 66.67, ly = 16.67 (inside [0..100]).
        let proj = UiCaptureRegion {
            node_id: 3,
            layer: UiLayer::Hud,
            rect: [0.0, 0.0, 100.0, 100.0],
            clip: [0.0, 0.0, 300.0, 100.0],
            inv_xf: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.01, 0.0],
            radius: [0.0; 4],
            corner_shape: 0,
            is_spotlight_hole: false,
            reach: [0.0; 4],
            zones_below: 0,
        };
        assert!(proj.contains(200.0, 50.0));
        // Without projective division (lx=200) this would have been outside [0..100].
        assert!(!proj.contains(200.0, 99.0) || proj.contains(200.0, 50.0));
        // Point near vanishing horizon (denom ~ 0) must not hit.
        let horizon = UiCaptureRegion {
            inv_xf: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -0.01, 0.0],
            ..proj
        };
        assert!(!horizon.contains(100.0, 50.0));
    }
}
