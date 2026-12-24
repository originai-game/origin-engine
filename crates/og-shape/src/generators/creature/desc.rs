//! What a creature is grown from: a tree of limbs, each a chain of bones
//! with the cross-sections and masses its flesh has along them, and the one
//! set of limits every caller is checked against ([`Creature::check`]).
//!
//! No species is named here: a fox and a deer are two descriptions.

use glam::DVec3;

/// The most limbs and bones (a mirrored one counts twice) and lattice
/// samples one creature takes.
pub const MAX_LIMBS: usize = 128;
pub const MAX_BONES: usize = 256;
pub const MAX_SAMPLES: usize = 24_000_000;
/// The most blades one row holds.
pub const MAX_BLADES: usize = 512;

/// A body: y up, facing +z, its left at +x, standing on y = 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Creature {
    /// The individual: which way each limb's length and girth stray.
    pub seed: u32,
    /// How far an individual strays from the description (0..0.3, a share).
    pub variation: f64,
    /// Everything's size over the description's.
    pub scale: f64,
    /// The surface's sample spacing (m, before `scale`).
    pub cell: f64,
    /// How much of the coat's length the surface is grown out by: 0 the
    /// skin a coat grows from, 1 the outline the full coat would reach.
    pub fill: f64,
    /// Roots sampled over the coat.
    pub roots: u32,
    /// Parents before children; the first is the trunk.
    pub limbs: Vec<Limb>,
}

impl Default for Creature {
    fn default() -> Self {
        Creature {
            seed: 1,
            variation: 0.0,
            scale: 1.0,
            cell: 0.005,
            fill: 0.0,
            roots: 0,
            limbs: Vec::new(),
        }
    }
}

/// A chain of bones and its flesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Limb {
    pub name: String,
    /// The bone it hangs from (empty for the first limb only). A limb on a
    /// mirrored limb's bone is mirrored too.
    pub parent: String,
    /// Where along that bone (0..1), and how far from there (m).
    pub along: f64,
    pub offset: DVec3,
    /// Grown on both sides: as described at the left, reflected at the right.
    pub mirror: bool,
    /// The way its sections' widths run.
    pub side: DVec3,
    /// Its bones' lengths and its sections' sizes over the description's.
    pub length: f64,
    pub girth: f64,
    /// How evenly it curves through its joints: 1 turns all along its bones,
    /// 0 leaves a thin limb straight along each and turning near the joint.
    pub curve: f64,
    /// How far its flesh runs into its parent's while it is inside it (m).
    pub blend: f64,
    /// The surface it belongs to; empty is the body's. Flesh of one part is
    /// one continuous surface, another part's is a separate closed one.
    pub part: String,
    /// It carries the body: its last bone stands on the ground.
    pub foot: bool,
    /// Which way its hair lies: 1 towards its tip, -1 towards its root.
    pub lay: f64,
    pub bones: Vec<Bone>,
    pub sections: Vec<Section>,
    pub masses: Vec<Mass>,
    pub blades: Vec<Blades>,
}

impl Default for Limb {
    fn default() -> Self {
        Limb {
            name: String::new(),
            parent: String::new(),
            along: 1.0,
            offset: DVec3::ZERO,
            mirror: false,
            side: DVec3::X,
            length: 1.0,
            girth: 1.0,
            curve: 0.0,
            blend: 0.0,
            part: String::new(),
            foot: false,
            lay: 1.0,
            bones: Vec::new(),
            sections: Vec::new(),
            masses: Vec::new(),
            blades: Vec::new(),
        }
    }
}

/// A bone from its joint to its end, where the next bone's joint is.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    /// Joint to end at rest (m).
    pub reach: DVec3,
    /// The axis it bends about, and how far each way from rest (radians).
    pub hinge: DVec3,
    pub min: f64,
    pub max: f64,
    /// How far it swings off that axis (radians).
    pub swing: f64,
}

/// An elliptic cross-section. Between sections every number follows a
/// monotone curve, so nothing bulges past what is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Where, in bones: 0 the limb's root, 1.5 the middle of its second bone.
    pub at: f64,
    /// Half its size across (along `side`) and through (m).
    pub width: f64,
    pub height: f64,
    /// How far its middle stands off the bones, along the through axis (m).
    pub lift: f64,
    /// Its coat's length (m) and how much of the skin grows it (0..1).
    pub coat: f64,
    pub density: f64,
    /// How far it stands off the skin (radians): 0 lies along it, a right
    /// angle straight out.
    pub stand: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MassKind {
    /// Flesh added to the limb: a muscle, a cheek, a toe.
    Flesh,
    /// Flesh taken from the part: an eye's socket, an ear's cup.
    Hollow,
}

/// An ellipsoid on a limb. `offset` and `radius` are across (`side`),
/// through and along the limb there.
#[derive(Clone, Debug, PartialEq)]
pub struct Mass {
    pub at: f64,
    pub offset: DVec3,
    pub radius: DVec3,
    pub kind: MassKind,
    pub blend: f64,
    /// Flesh of its own part (an eyeball, a hoof); empty is the limb's.
    pub part: String,
}

/// Thin pieces rooted in a row along a limb, `count` of them spread evenly
/// from the first of `blades` to the last.
#[derive(Clone, Debug, PartialEq)]
pub struct Blades {
    /// The surface they make, no flesh's.
    pub part: String,
    pub count: usize,
    /// How far along their length a web joins each to the next (0..1).
    pub web: f64,
    /// How thick one is at its root (m).
    pub thick: f64,
    pub blades: Vec<Blade>,
}

/// A blade of a row. Between those described every number follows a monotone
/// curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blade {
    /// Where its root is, as [`Section::at`], and on which side of the limb
    /// (radians): 0 on its through axis, a right angle on its `side`.
    pub at: f64,
    pub around: f64,
    pub length: f64,
    pub width: f64,
    /// How far it leans from straight out towards the limb's tip (radians).
    pub sweep: f64,
}

fn within(what: &str, v: f64, low: f64, high: f64) -> Result<(), String> {
    if (low..=high).contains(&v) {
        Ok(())
    } else {
        Err(format!("{what} is {v}, outside {low} to {high}"))
    }
}

impl Creature {
    /// Whether it can be grown; the reason names what cannot.
    pub fn check(&self) -> Result<(), String> {
        within("variation", self.variation, 0.0, 0.3)?;
        within("scale", self.scale, 0.001, 1000.0)?;
        within("cell", self.cell, 1e-5, 10.0)?;
        within("fill", self.fill, 0.0, 1.0)?;
        within("roots", f64::from(self.roots), 0.0, 1_048_576.0)?;
        if self.limbs.is_empty() {
            return Err("a creature needs a limb: its trunk".into());
        }
        // Every bone so far, and whether it has a left and a right.
        let mut bones: Vec<(&str, bool)> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        let (mut limb_count, mut bone_count) = (0, 0);
        for (i, l) in self.limbs.iter().enumerate() {
            let who = format!("limb '{}'", l.name);
            if l.name.is_empty() || names.contains(&l.name.as_str()) {
                return Err(format!("limb {i} needs a name of its own"));
            }
            names.push(&l.name);
            let mirrored = if i == 0 {
                if !l.parent.is_empty() || l.mirror {
                    return Err(format!("{who} is the trunk: it has no parent or mirror"));
                }
                false
            } else {
                let Some(p) = bones.iter().find(|b| b.0 == l.parent) else {
                    return Err(format!(
                        "{who} hangs from '{}', which is no bone of a limb above it",
                        l.parent
                    ));
                };
                p.1 || l.mirror
            };
            l.check(&who)?;
            for b in &l.bones {
                if b.name.is_empty() || bones.iter().any(|o| o.0 == b.name) {
                    return Err(format!("a bone of {who} needs a name of its own"));
                }
                bones.push((&b.name, mirrored));
            }
            let flesh = |p: &str| {
                let of = |l: &Limb| l.part == p || l.masses.iter().any(|m| m.part == p);
                p.is_empty() || self.limbs.iter().any(of)
            };
            if let Some(row) = l.blades.iter().find(|r| flesh(&r.part)) {
                return Err(format!(
                    "{who}: its blades' part '{}' is flesh: give them one of their own",
                    row.part
                ));
            }
            let sides = 1 + usize::from(mirrored);
            limb_count += sides;
            bone_count += sides * l.bones.len();
        }
        if limb_count > MAX_LIMBS || bone_count > MAX_BONES {
            return Err(format!(
                "{limb_count} limbs and {bone_count} bones: at most {MAX_LIMBS} and {MAX_BONES}, both sides counted"
            ));
        }
        Ok(())
    }
}

impl Limb {
    fn check(&self, who: &str) -> Result<(), String> {
        within(&format!("{who}: along"), self.along, 0.0, 1.0)?;
        within(&format!("{who}: length"), self.length, 0.05, 20.0)?;
        within(&format!("{who}: girth"), self.girth, 0.05, 20.0)?;
        within(&format!("{who}: curve"), self.curve, 0.0, 1.0)?;
        within(&format!("{who}: blend"), self.blend, 0.0, 100.0)?;
        within(&format!("{who}: lay"), self.lay, -1.0, 1.0)?;
        if !self.offset.is_finite() || !self.side.is_finite() || self.side.length() < 1e-6 {
            return Err(format!(
                "{who}: offset and side must be finite, side not zero"
            ));
        }
        if self.bones.is_empty() {
            return Err(format!("{who} needs a bone"));
        }
        if self.foot && self.bones.len() < 3 {
            return Err(format!(
                "{who} is a foot with {} bones: a leg needs two that bend and one that stands",
                self.bones.len()
            ));
        }
        for b in &self.bones {
            let who = format!("bone '{}'", b.name);
            if !b.reach.is_finite() || b.reach.length() < 1e-5 {
                return Err(format!("{who} has no length"));
            }
            if b.reach.normalize().cross(self.side.normalize()).length() < 0.05 {
                return Err(format!(
                    "{who} runs along its limb's side: turn side across it"
                ));
            }
            if !b.hinge.is_finite() || b.hinge.length() < 1e-6 {
                return Err(format!("{who} needs a hinge axis"));
            }
            let pi = core::f64::consts::PI;
            for (what, v) in [("min", b.min), ("max", b.max), ("swing", b.swing)] {
                within(&format!("{who}: {what} (radians)"), v, -pi, pi)?;
            }
            if b.min > 0.0 || b.max < 0.0 {
                return Err(format!(
                    "{who} rests outside its own range: min must be at most 0 and max at least 0"
                ));
            }
            if b.swing < 0.0 {
                return Err(format!("{who}: swing must be at least 0"));
            }
        }
        let end = self.bones.len() as f64;
        if self.sections.len() < 2 {
            return Err(format!("{who} needs two sections or more"));
        }
        if self.sections.windows(2).any(|w| w[1].at <= w[0].at) {
            return Err(format!("{who}: its sections must run from root to tip"));
        }
        for s in &self.sections {
            let who = format!("{who}: section at {}", s.at);
            within(&who, s.at, 0.0, end)?;
            within(&format!("{who}: width"), s.width, 1e-5, 100.0)?;
            within(&format!("{who}: height"), s.height, 1e-5, 100.0)?;
            within(&format!("{who}: lift"), s.lift, -100.0, 100.0)?;
            within(&format!("{who}: coat"), s.coat, 0.0, 10.0)?;
            within(&format!("{who}: density"), s.density, 0.0, 1.0)?;
            let right = core::f64::consts::FRAC_PI_2;
            within(&format!("{who}: stand (radians)"), s.stand, 0.0, right)?;
        }
        for (k, m) in self.masses.iter().enumerate() {
            let who = format!("{who}: mass {k}");
            within(&who, m.at, 0.0, end)?;
            within(&format!("{who}: blend"), m.blend, 0.0, 100.0)?;
            if !m.offset.is_finite() || !m.radius.is_finite() || m.radius.min_element() < 1e-5 {
                return Err(format!("{who} needs a finite offset and a radius above 0"));
            }
            if m.kind == MassKind::Hollow && !m.part.is_empty() {
                return Err(format!("{who} is a hollow: it takes from its limb's part"));
            }
        }
        for (k, row) in self.blades.iter().enumerate() {
            let who = format!("{who}: blades {k}");
            if !(1..=MAX_BLADES).contains(&row.count) {
                return Err(format!(
                    "{who}: count is {}, outside 1 to {MAX_BLADES}",
                    row.count
                ));
            }
            within(&format!("{who}: web"), row.web, 0.0, 1.0)?;
            within(&format!("{who}: thick"), row.thick, 1e-6, 1.0)?;
            if row.blades.is_empty() || row.blades.windows(2).any(|w| w[1].at <= w[0].at) {
                return Err(format!("{who} must run from root to tip, one or more"));
            }
            let pi = core::f64::consts::PI;
            for b in &row.blades {
                within(&format!("{who}: at"), b.at, 0.0, end)?;
                within(&format!("{who}: around (radians)"), b.around, -pi, pi)?;
                within(&format!("{who}: length"), b.length, 1e-5, 100.0)?;
                within(&format!("{who}: width"), b.width, 1e-6, 100.0)?;
                within(&format!("{who}: sweep (radians)"), b.sweep, -pi, pi)?;
            }
        }
        Ok(())
    }
}
