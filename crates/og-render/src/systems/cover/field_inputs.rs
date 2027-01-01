//! What the cover field weighs on each terrain: its covers as the kernel's
//! rules (where each grows, as the copies and blades do) and as the
//! field's table (what each covers, in which colour, and from how far
//! the field stands in for its copies).

use super::field_mesh::{MeshLooks, material_color};
use super::limits::Grown;
use crate::fields::cover_field::{REACH_NEAR, REACH_OCTAVES};
use glam::Vec3;
use og_cover::fixed::{NONE, ONE, UNITS};
use og_cover::rules::{Cluster, Presence, Rule};

/// The most covers one terrain's field weighs (og-cover's rules per job).
pub(crate) const MAX_COVERS: usize = og_cover::gpu::MAX_RULES;
/// The most density maps one terrain's field reads (its covers' first).
pub(crate) const MAX_DENSITY_MAPS: usize = 4;

/// What grows: blades, copies low on the ground, or a canopy over it; and
/// what a drawn look strews, as blades are and seen as copies: the ground
/// between its cards is its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reach {
    Blades,
    Ground,
    Canopy,
    Strewn,
}

/// One cover as the field weighs it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldCover {
    pub reach: Reach,
    pub rule: Rule,
    /// Its mean albedo (linear) and covered fraction for blades, or
    /// projected area per square metre before overlap for placed copies.
    pub color: Vec3,
    pub fill: f32,
    /// Diffuse sky visibility at the foot of this blade canopy.
    pub root_sky: f32,
    /// Its cured colour and dryness (blades).
    pub dry: Vec3,
    pub dryness: f32,
    /// Its patches' size (m) and how much their tone varies, 0..1 (blades:
    /// [`crate::Grass::patch`], its colour variation).
    pub tone: [f32; 2],
    /// How far it follows the year (0 evergreen, 1 every season).
    pub season: f32,
    /// Its height (m): a canopy's crowns' tops.
    pub height: f32,
    /// A canopy's crowns' depth over their radius: how much more of the
    /// ground they hide seen aslant.
    pub aspect: f32,
    /// How far from the camera (m) its copies are drawn: the field stands
    /// in for them past it (`f32::MAX` for blades, between which the
    /// field's colour lies at every distance).
    pub handoff: f32,
    /// Its density map: what it grows thins where its red is below 1.
    pub density_map: Option<crate::TextureHandle>,
}

/// `CoverFieldCover` in cover_field_update.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct CoverGpu {
    pub color: [f32; 4],
    pub dry: [f32; 4],
    pub shape: [f32; 4],
    pub far: [f32; 4],
    pub look: [f32; 4],
}

/// Half the band of the cluster noise its patches thin out over (Q16).
const CLUSTER_BAND: u32 = ONE / 10;

/// A rule growing on the terrain layers of the mask `layers` (0:
/// anywhere) with an edge `edge` spacings wide and copies `spacing`
/// metres apart, in patches `patch.0` metres across past the threshold
/// `patch.1` (0: everywhere), as a scatter's
/// ([`crate::TerrainScatter::rule`]).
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
        cluster: (patch.1 > 0.0).then(|| Cluster {
            scale: (patch.0.max(0.1) * UNITS as f32) as u32,
            threshold: (patch.1.clamp(0.0, 1.0) * ONE as f32) as u32,
            band: CLUSTER_BAND,
        }),
        density: NONE,
        ..Rule::default()
    }
}

/// The field's covers of terrain `terrain` in `scene`, seen by a camera
/// of `focal` pixels per unit of tangent: its grass fields (blades), and
/// its scattered meshes and models, each placing scatter one cover with
/// its parts: a canopy where a part has leaves (its leaves' albedo and
/// crown, `MeshFoliage`), else a ground cover (its parts' materials over
/// their vertex colours). Copies from an instance set follow no rule and
/// are left out, and so is what grows past the first [`MAX_COVERS`]
/// (`cover/limits.rs` names those).
pub(crate) fn covers_of(
    scene: &crate::RenderScene,
    terrain: usize,
    focal: f32,
    looks: &mut MeshLooks,
) -> Vec<FieldCover> {
    let budget = super::budget::VegetationBudget::of(scene.frame.quality.vegetation);
    let mut out = Vec::new();
    let grown: Vec<Grown> = super::limits::grown_on(scene, terrain)
        .into_iter()
        .take(MAX_COVERS)
        .collect();
    for d in grown.iter().filter_map(|g| match g {
        Grown::Blades(i) => Some(&scene.world.grass[*i]),
        Grown::Copies(_) => None,
    }) {
        let g = &d.grass;
        let picture = (g.texture.and_then(|t| scene.texture_mean(t))).unwrap_or(crate::Vec3::ONE);
        // The blades from afar: their tips over their roots, the ground
        // between them hidden as they thicken.
        let cover = g.density.max(0.0) * g.width.max(0.0) * g.area(scene) * g.height.max(0.0);
        let [extinction, height] = super::blades::canopy(g, scene);
        let strewn = g.fallen.is_some() && scene.look.stylise.is_active();
        out.push(FieldCover {
            reach: if strewn { Reach::Strewn } else { Reach::Blades },
            rule: g.rule(),
            color: g.base_color.lerp(g.tip_color, 0.6) * picture,
            fill: if strewn {
                cover
            } else {
                1.0 - (-2.0 * cover).exp()
            },
            root_sky: (1.0 + 0.75 * extinction * height).powi(-2),
            dry: g.dry_color,
            dryness: g.dryness.clamp(0.0, 1.0),
            tone: [g.patch(), g.color_variation.clamp(0.0, 1.0)],
            season: f32::from(u8::from(g.seasonal)),
            height: g.height,
            aspect: 0.0,
            handoff: if strewn {
                budget.undergrowth_reach(g, focal)
            } else {
                f32::MAX
            },
            density_map: g.density_map,
        });
    }
    let all = &scene.world.scatters;
    let (placing, slots) = crate::scatter::ScatterDraw::placing(all);
    for (p, &(t, s)) in placing.iter().enumerate() {
        if !grown.contains(&Grown::Copies(p)) {
            continue;
        }
        let parts = crate::scatter::ScatterDraw::plant(all, &slots, p);
        if let Some(mut c) = cover_of(scene, &s, &parts, focal, &budget, looks) {
            if c.reach == Reach::Canopy {
                // Its job's reach is its chain's radii and footprints,
                // whatever canopies they hold.
                let ctx = crate::scatter::ScatterContext::of(
                    &placing,
                    &[],
                    p,
                    scene.world.terrains[t].layers.len(),
                );
                let rules = ctx.rules(&s);
                // A canopy has no cured colour. Its dry row describes
                // the placement job's chunk, the ground it reads and how
                // far into a chunk the terrain begins.
                let span = s.cell() * super::place::CHUNK_CELLS as f32;
                c.dry.x = span;
                c.dry.y = (og_cover::grid::reach(&rules) + 1) as f32 / UNITS as f32;
                if let Some(layout) = scene.terrain_layout(scene.world.terrains[t].terrain) {
                    let into = super::ground::CoverFrame::of(&layout)
                        .grid(glam::Vec2::splat(span))
                        .1;
                    (c.dry.z, c.dryness) = (into.x, into.y);
                }
            }
            out.push(c);
        }
    }
    out
}

/// The cover the copies of `parts` (one plant, placed by `s`) make.
fn cover_of(
    scene: &crate::RenderScene,
    s: &crate::scatter::TerrainScatter,
    parts: &[&crate::scatter::ScatterDraw],
    focal: f32,
    budget: &super::budget::VegetationBudget,
    looks: &mut MeshLooks,
) -> Option<FieldCover> {
    let scale = 0.5 * (s.scale[0] + s.scale[1]).max(0.0);
    let density = s.density.max(0.0);
    // Its copies' reach (scatter/prepare.rs: each part's own mesh).
    let reach = |radius: f32| super::place::reach(budget, s, radius, focal);
    let base = FieldCover {
        reach: Reach::Ground,
        rule: s.rule(),
        color: Vec3::ZERO,
        fill: 0.0,
        root_sky: 1.0,
        dry: Vec3::ZERO,
        dryness: 0.0,
        tone: [0.0; 2],
        season: 0.0,
        height: 0.0,
        aspect: 0.0,
        handoff: 0.0,
        density_map: s.density_map,
    };
    // A tree (`cover/canopy.rs`): its crown stands in for the copies, and
    // the rules placed after it grow by the canopy it holds.
    if let Some(crown) = super::canopy::crown_of(scene, s, parts, looks) {
        return Some(FieldCover {
            reach: Reach::Canopy,
            rule: Rule {
                canopy: crown.share(),
                ..s.rule()
            },
            color: crown.albedo,
            fill: crown.fill,
            season: 1.0,
            height: crown.height,
            aspect: crown.aspect,
            handoff: reach(crown.radius),
            ..base
        });
    }
    // Low copies: their parts' faces seen from above, each in its
    // material over its vertex colours.
    let (mut hidden, mut tint, mut seen, mut far) = (0.0f32, Vec3::ZERO, 0.0f32, 0.0f32);
    for d in parts {
        let Some(look) = looks.of(scene, d.mesh) else {
            continue;
        };
        hidden = hidden.max(look.hidden(scale));
        tint += look.color * material_color(scene, d.material) * look.seen;
        seen += look.seen;
        far = far.max(reach(look.radius));
    }
    (seen > 0.0 && hidden > 0.0).then(|| FieldCover {
        color: tint / seen,
        fill: density * hidden,
        handoff: far,
        ..base
    })
}

/// A reach as the texels hold it: its log over [`REACH_NEAR`] across
/// [`REACH_OCTAVES`], 0..1 (cover_field.wgsl `cover_reach`).
pub(crate) fn reach_code(metres: f32) -> f32 {
    ((metres.max(REACH_NEAR) / REACH_NEAR).log2() / REACH_OCTAVES).min(1.0)
}

impl FieldCover {
    /// It as the update reads it, its rule `k`-th in the job and its
    /// density map the job's `map`-th (`None`: none read).
    pub(crate) fn gpu(&self, k: usize, map: Option<usize>) -> CoverGpu {
        CoverGpu {
            color: self.color.extend(self.fill).to_array(),
            dry: self.dry.extend(self.dryness).to_array(),
            shape: [
                match self.reach {
                    Reach::Blades => 0.0,
                    Reach::Canopy => 1.0,
                    Reach::Ground | Reach::Strewn => 2.0,
                },
                self.season,
                self.height,
                k as f32,
            ],
            far: [
                reach_code(self.handoff),
                self.aspect,
                map.map_or(-1.0, |m| m as f32),
                self.root_sky,
            ],
            look: [self.tone[0], self.tone[1], 0.0, 0.0],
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
