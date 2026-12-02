//! What the cover field weighs on each terrain: its covers as the kernel's
//! rules (where each grows, as the copies and blades do) and as the
//! field's table (what each covers and in which colour).

use glam::Vec3;
use og_cover::fixed::{NONE, ONE, UNITS};
use og_cover::rules::{Cluster, Presence, Rule};

/// The most covers one terrain's field weighs (og-cover's rules per job).
pub(crate) const MAX_COVERS: usize = og_cover::gpu::MAX_RULES;

/// What grows: a low cover of the ground or a canopy over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reach {
    Ground,
    Canopy,
}

/// One cover as the field weighs it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldCover {
    pub reach: Reach,
    pub rule: Rule,
    /// Its mean albedo (linear) and how much of the ground (or the sky)
    /// its growth covers where it grows (0..1).
    pub color: Vec3,
    pub fill: f32,
    /// Its cured colour and dryness (ground covers).
    pub dry: Vec3,
    pub dryness: f32,
    /// How far it follows the year (0 evergreen, 1 every season).
    pub season: f32,
    /// Its height (m): a canopy's crowns' tops.
    pub height: f32,
    /// How far from the camera (m) its copies hand over to the far
    /// canopy (`f32::MAX`: never; a ground cover's blades hand over to
    /// the ground's colour by themselves).
    pub handoff: f32,
}

/// `CoverFieldCover` in cover_field_update.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct CoverGpu {
    pub color: [f32; 4],
    pub dry: [f32; 4],
    pub shape: [f32; 4],
}

/// A field of blades' edge about its layers, in its spacing: the blades
/// keep the layers' own transition (at least two control texels wide).
pub(crate) const BLADE_EDGE: f32 = 3.0;
/// Half the band of the cluster noise its patches thin out over (Q16).
const CLUSTER_BAND: u32 = ONE / 10;

/// A rule growing on the terrain layers of the mask `layers` (0:
/// anywhere) with an edge `edge` spacings wide and copies `spacing`
/// metres apart, in patches of `patch` metres past `threshold` (0 size:
/// none).
pub(crate) fn rule_of(layers: u32, edge: f32, spacing: f32, patch: (f32, f32), seed: u32) -> Rule {
    let radius =
        ((spacing.max(0.01) * UNITS as f32) as u32).clamp(1, og_cover::rules::MAX_DISTANCE);
    Rule {
        seed,
        radius: [radius, radius],
        presence: (layers != 0).then(|| Presence {
            layers,
            edge: (edge.clamp(0.0, 64.0) * 256.0) as u32,
        }),
        cluster: (patch.0 > 0.0).then(|| Cluster {
            scale: (patch.0 * UNITS as f32) as u32,
            threshold: (patch.1.clamp(0.0, 1.0) * ONE as f32) as u32,
            band: CLUSTER_BAND,
        }),
        density: NONE,
        ..Rule::default()
    }
}

/// The field's covers of terrain `terrain` in `scene`: its grass fields
/// (ground) and its scattered trees (canopy: copies whose mesh has
/// leaves), seen by a camera of `focal` pixels per unit of tangent.
/// `crown(mesh)`: a mesh's crown radius and top (m) when it is a tree's.
pub(crate) fn covers_of(
    scene: &crate::RenderScene,
    terrain: usize,
    focal: f32,
    crown: &dyn Fn(crate::MeshHandle) -> Option<(f32, f32)>,
) -> Vec<FieldCover> {
    let budget = super::budget::VegetationBudget::of(scene.frame.quality.vegetation);
    let mut out = Vec::new();
    for d in scene.world.grass.iter().filter(|d| d.terrain == terrain) {
        let g = &d.grass;
        if !g.usable() {
            continue;
        }
        // The blades from afar: their tips over their roots, the ground
        // between them hidden as they thicken.
        let cover = g.density.max(0.0) * g.width.max(0.0) * g.height.max(0.0);
        out.push(FieldCover {
            reach: Reach::Ground,
            rule: rule_of(
                g.layers,
                BLADE_EDGE,
                g.density.max(1e-3).sqrt().recip(),
                (0.0, 0.0),
                g.seed,
            ),
            color: g.base_color.lerp(g.tip_color, 0.6),
            fill: 1.0 - (-2.0 * cover).exp(),
            dry: g.dry_color,
            dryness: g.dryness.clamp(0.0, 1.0),
            season: f32::from(u8::from(g.seasonal)),
            height: g.height,
            handoff: f32::MAX,
        });
    }
    for d in scene.world.scatters.iter().filter(|d| d.terrain == terrain) {
        let s = &d.scatter;
        let Some((radius, top)) = crown(d.mesh) else {
            continue;
        };
        let scale = 0.5 * (s.scale[0] + s.scale[1]).max(0.0);
        let r = radius * scale;
        out.push(FieldCover {
            reach: Reach::Canopy,
            // The copies' own rule: the field grows where they do.
            rule: s.rule(),
            color: canopy_albedo(),
            fill: (s.density.max(0.0) * std::f32::consts::PI * r * r).min(1.0),
            dry: Vec3::ZERO,
            dryness: 0.0,
            season: 1.0,
            height: top * scale,
            // Where its copies give way: as small on screen as the budget
            // draws them (VegetationBudget::reach).
            handoff: budget.reach(r, focal, s.density),
        });
    }
    out.truncate(MAX_COVERS);
    out
}

/// A broadleaf canopy's mean albedo from afar (linear): its leaves'
/// colour with the crown's own shade between them.
fn canopy_albedo() -> Vec3 {
    Vec3::new(0.055, 0.085, 0.03)
}

impl FieldCover {
    /// It as the update reads it, its rule `k`-th in the job.
    pub(crate) fn gpu(&self, k: usize) -> CoverGpu {
        CoverGpu {
            color: self.color.extend(self.fill.clamp(0.0, 1.0)).to_array(),
            dry: self.dry.extend(self.dryness).to_array(),
            shape: [
                match self.reach {
                    Reach::Ground => 0.0,
                    Reach::Canopy => 1.0,
                },
                self.season,
                self.height,
                k as f32,
            ],
        }
    }
}

/// The area a field's job is made over: a unit's square. The field reads
/// only its rules' chances, which no area bounds; the grids the kernel
/// would place over stay empty.
pub(crate) const NO_AREA: og_cover::grid::Area = og_cover::grid::Area {
    lo: [0, 0],
    hi: [1, 1],
};
