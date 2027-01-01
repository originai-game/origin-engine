//! Instances fading in and out by one dither (common.wgsl `dither_cut`):
//! `vegetation-fade`.

use super::plants::glade;
use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::plants::{Plant, bundle, card_distance, plant};
use glam::{Mat4, Vec3};
use og_render::{
    Camera, ImpostorDraw, InstanceFx, MaterialHandle, MeshHandle, Projection, RenderScene,
};

type Parts = Vec<(MeshHandle, MaterialHandle, Mat4)>;

/// One cross-fading instance's look (og-runtime's `levels` pair: the new
/// level revealed by `t`, the old one fading out by `1 - t`).
fn fading(reveal: f32, fade_out: bool) -> InstanceFx {
    InstanceFx {
        reveal,
        fade_out,
        ..InstanceFx::NONE
    }
}

/// Adds `parts` at `at` with the look `fx`.
fn add_faded(
    scene: &mut RenderScene,
    parts: &[(MeshHandle, MaterialHandle, Mat4)],
    at: Mat4,
    fx: InstanceFx,
) {
    for &(mesh, material, local) in parts {
        scene.add_instance(mesh, material, at * local);
        scene.objects.instances.last_mut().expect("added").fx = fx;
    }
}

/// Sets the look `fx` on every instance from `from` on.
fn fade_from(scene: &mut RenderScene, from: usize, fx: InstanceFx) {
    for inst in &mut scene.objects.instances[from..] {
        inst.fx = fx;
    }
}

/// A plant's parts at its level `k` (0 the full mesh), each part's own
/// mesh and material where it has the level.
fn level_parts(p: &Plant, k: usize) -> Parts {
    p.parts
        .iter()
        .enumerate()
        .map(|(i, &(mesh, material, local))| match k.checked_sub(1) {
            None => (mesh, material, local),
            Some(l) => {
                let m = p.levels[i][l].map_or(mesh, |x| x.0);
                (m, p.level_materials[i][l].unwrap_or(material), local)
            }
        })
        .collect()
}

/// The camera of `vegetation-fade`: 8 m over the glade, looking down its
/// length.
const EYE: Vec3 = Vec3::new(0.0, 8.0, 26.0);

/// `vegetation-fade`: og-runtime's fades, all by `InstanceFx.reveal` and
/// `fade_out` (and `ImpostorDraw.reveal`), in one glade under the fair
/// afternoon, a quarter, half and three quarters of the way through each.
/// - Foreground left: three shrubs (scaled up) cross-fading from their
///   full mesh to their first coarser level.
/// - Foreground right: a column and a boulder at each of the three steps
///   of being revealed (a streamed model fading in), and at the right a
///   column cross-fading against a copy of itself half way, as an HLOD
///   proxy does with its members: the pair draws each pixel once.
/// - Beyond, at the distance og-runtime hands a plant over to its card (a
///   card texel a pixel, [`card_distance`]): five oaks from their coarsest
///   mesh (left) through the hand-over to their cooked octahedral impostor
///   (right), the card carrying the leaves' season as the mesh does; the
///   first and the last are the mesh and the card alone, read side by side.
pub fn fade(g: &mut GfxScene) -> Result<(), String> {
    let bundle = bundle()?;
    let scene = &mut g.scene;
    glade(scene, 160.0, false);
    let steps = [0.25, 0.5, 0.75];

    let shrub = plant(scene, &bundle, "bush")?;
    let (full, coarse) = (level_parts(&shrub, 0), level_parts(&shrub, 1));
    for (i, t) in steps.into_iter().enumerate() {
        let at = Mat4::from_translation(Vec3::new(-13.5 + 4.5 * i as f32, 0.0, 6.0))
            * Mat4::from_scale(Vec3::splat(1.8));
        add_faded(scene, &coarse, at, fading(t, false));
        add_faded(scene, &full, at, fading(1.0 - t, true));
    }

    let column = kit::prop(scene, "column");
    let boulder = kit::boulder(scene);
    for (i, t) in steps.into_iter().enumerate() {
        let at = Vec3::new(-0.5 + 4.0 * i as f32, 0.0, 6.0);
        let n = scene.objects.instances.len();
        column.place(scene, at, 0.4, 4.0);
        boulder.place(scene, at + Vec3::new(1.6, 0.0, 1.5), 1.3, 1.2);
        fade_from(scene, n, fading(t, false));
    }
    let at = Vec3::new(12.5, 0.0, 8.0);
    let n = scene.objects.instances.len();
    column.place(scene, at, 1.1, 4.0);
    fade_from(scene, n, fading(0.5, false));
    let n = scene.objects.instances.len();
    column.place(scene, at, 1.1, 4.0);
    fade_from(scene, n, fading(0.5, true));

    let oak = plant(scene, &bundle, "oak")?;
    let impostor = oak
        .impostor
        .ok_or("the oak was cooked without its impostor")?;
    let coarsest = (0..=2)
        .rev()
        .find(|&k| k == 0 || oak.levels.iter().any(|l| l[k - 1].is_some()))
        .unwrap_or(0);
    let mesh = level_parts(&oak, coarsest);
    let foliage = oak
        .parts
        .iter()
        .map(|p| (p.0, p.1))
        .find(|&(m, _)| scene.mesh_foliage(m).is_some_and(|f| f.season.season > 0.0));
    let z = EYE.z - card_distance(impostor);
    for (i, t) in [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let m = Mat4::from_translation(Vec3::new(-32.0 + 16.0 * i as f32, 0.0, z));
        add_faded(scene, &mesh, m, fading(1.0 - t, true));
        scene.objects.impostors.push(ImpostorDraw {
            impostor,
            transform: m,
            cast_shadows: true,
            sway: 0.0,
            top: 0.0,
            reveal: t,
            fade_out: false,
            foliage: [foliage, None],
        });
    }
    scene.frame.camera = Camera {
        position: EYE,
        target: Vec3::new(0.0, 3.0, z * 0.5),
        far: 4000.0,
        projection: Projection::Perspective {
            fov_y_degrees: 50.0,
        },
        ..Default::default()
    };
    Ok(())
}
