//! Origin Engine light baking (`og bake lightmaps`).
//!
//! Pure CPU and native: lightmap UVs from xatlas ([`atlas`]), a BVH
//! ([`bvh`]), a progressive diffuse path tracer ([`trace`]) that fills
//! lightmap pages ([`lightmap`]) and spherical-harmonic probe grids
//! (an irradiance region's, [`volume`]), and the transfer of a detailed surface's look into a
//! simpler mesh's pages ([`transfer`], og-cook's HLOD proxies). The crate knows nothing about cooked files or the ECS:
//! og-cli's `bake_lightmaps.rs` builds a [`scene::Scene`] from a cooked
//! scene and writes what comes back.
//!
//! What is baked is the light that arrives from the scene: light bounced
//! off its surfaces, the sky, emissive surfaces, and the direct light of
//! its static lights (`og_render_data::light::LightMobility`). A stationary
//! light's direct term stays the renderer's, drawn every frame with its
//! shadows and specular highlights, so a baked scene keeps its moving
//! shadows and such a light can still be dimmed or switched off (its
//! bounce stays until the next bake); a movable light is not baked at all.

pub mod atlas;
pub mod atrous;
pub mod bvh;
#[cfg(feature = "gpu-preview")]
pub mod gpu;
pub mod impostor;
pub mod lightmap;
pub mod mis;
pub mod oidn;
pub mod profile;
pub mod projection;
pub mod scene;
pub mod sky;
pub mod trace;
pub mod transfer;
pub mod volume;

pub use atlas::{
    Atlas, AtlasMesh, AtlasVertex, PackSettings, UnwrapMesh, UnwrapSettings, unwrap,
    unwrap_with_options,
};
pub use atrous::{DenoiseGuide, WelfordLuma};
pub use lightmap::{Lightmap, LightmapPage};
pub use mis::{EmissiveLightTable, EmissiveSample, EmissiveTri, power_heuristic};
pub use profile::{
    BakeOutputError, BakeProfile, PREVIEW_MARKER, reject_preview_for_release,
    reject_preview_source_for_release,
};
pub use scene::{Image, Material, Mesh, Scene};
pub use sky::{EquirectEnv, SkyModel};
pub use volume::{MAX_PROBES, ResolvedVolumeGrid, Volume, VolumeDesc};

/// Resolves worker thread count (`0` queries hardware parallelism, fallback `4`).
pub(crate) fn resolve_threads(n: usize) -> usize {
    if n == 0 {
        std::thread::available_parallelism().map_or(4, |n| n.get())
    } else {
        n
    }
    .max(1)
}

/// Chunk size for evenly partitioning `len` items across `threads` workers.
pub(crate) fn par_chunk_size(len: usize, threads: usize) -> usize {
    len.div_ceil(threads.max(1)).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn bvh_closest_hit_respects_distance_winding_and_empty_tree() {
        let empty = bvh::Bvh::new(Vec::new());
        assert!(empty.is_empty());
        assert!(empty.closest(Vec3::ZERO, Vec3::NEG_Z, 100.0).is_none());

        let tris = vec![
            // Far quad triangle at z = -5
            [
                Vec3::new(-2.0, -2.0, -5.0),
                Vec3::new(2.0, -2.0, -5.0),
                Vec3::new(0.0, 2.0, -5.0),
            ],
            // Near triangle at z = -2 (CCW facing +Z)
            [
                Vec3::new(-1.0, -1.0, -2.0),
                Vec3::new(1.0, -1.0, -2.0),
                Vec3::new(0.0, 1.0, -2.0),
            ],
        ];
        let tree = bvh::Bvh::new(tris);
        assert_eq!(tree.len(), 2);
        let hit = tree
            .closest(Vec3::ZERO, Vec3::NEG_Z, 10.0)
            .expect("should hit near triangle");
        assert_eq!(hit.triangle, 1);
        assert!((hit.t - 2.0).abs() < 1e-4);
        assert!(!hit.back);
        // Short t_max misses both triangles.
        assert!(tree.closest(Vec3::ZERO, Vec3::NEG_Z, 1.5).is_none());
        // Ray from behind hits back face.
        let back = tree
            .closest(Vec3::new(0.0, 0.0, -3.0), Vec3::Z, 10.0)
            .expect("hits back");
        assert_eq!(back.triangle, 1);
        assert!(back.back);
    }

    #[test]
    fn resolved_volume_grid_clamps_64_cubed_within_max_probes() {
        let desc = VolumeDesc {
            min: Vec3::ZERO,
            max: Vec3::splat(100.0),
            spacing: 0.5,
        };
        let grid = desc.resolve();
        let total =
            (grid.counts[0] as usize) * (grid.counts[1] as usize) * (grid.counts[2] as usize);
        assert!(grid.clamped, "64^3 box must be clamped");
        assert!(
            total <= MAX_PROBES,
            "resolved probe count {total} exceeded MAX_PROBES ({MAX_PROBES})"
        );
        assert!(grid.effective_spacing > desc.spacing);
        // Small box stays unclamped.
        let small = VolumeDesc {
            min: Vec3::ZERO,
            max: Vec3::splat(4.0),
            spacing: 1.0,
        };
        let sg = small.resolve();
        assert!(!sg.clamped);
        assert_eq!(sg.counts, [5, 5, 5]);
    }

    #[test]
    fn sky_models_evaluate_and_sample_finitely_with_positive_energy() {
        let constant = SkyModel::Constant(Vec3::new(0.4, 0.5, 0.6));
        assert_eq!(constant.eval(Vec3::Y), Vec3::new(0.4, 0.5, 0.6));
        let (_, rad_c, pdf_c) = constant.sample(glam::Vec2::new(0.25, 0.75));
        assert!(rad_c.is_finite() && pdf_c > 0.0);

        let nishita = SkyModel::Nishita {
            sun_dir: Vec3::new(0.3, 0.8, 0.5).normalize(),
            sun_radiance: Vec3::splat(18.0),
            turbidity: 2.5,
            rayleigh_scale: 1.0,
            mie_scale: 1.0,
            ground_albedo: Vec3::splat(0.2),
        };
        let zenith = nishita.eval(Vec3::Y);
        let ground = nishita.eval(Vec3::NEG_Y);
        assert!(zenith.is_finite() && zenith.min_element() >= 0.0 && zenith.max_element() > 0.0);
        assert!(ground.is_finite() && ground.min_element() >= 0.0);
        let (dir_n, rad_n, pdf_n) = nishita.sample(glam::Vec2::new(0.5, 0.3));
        assert!(dir_n.is_finite() && rad_n.is_finite() && pdf_n > 0.0);

        // Equirect with one bright hotspot in the upper-left quadrant.
        let mut pixels = vec![Vec3::splat(0.05); 8 * 4];
        pixels[8 + 2] = Vec3::new(20.0, 15.0, 10.0);
        let env = std::sync::Arc::new(EquirectEnv::new(8, 4, pixels));
        let eq = SkyModel::Equirect(env);
        let (dir_e, rad_e, pdf_e) = eq.sample(glam::Vec2::new(0.35, 0.35));
        assert!(dir_e.is_finite() && rad_e.is_finite() && pdf_e > 0.0);
        assert!(eq.eval(dir_e).is_finite());
    }

    #[test]
    fn alpha_cutoff_continues_rays_through_transparent_texels() {
        // 2x2 texture: left half alpha=0, right half alpha=1.
        let img = Image {
            width: 2,
            height: 2,
            texels: vec![
                [1.0, 1.0, 1.0, 0.0],
                [1.0, 1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, 0.0],
                [1.0, 1.0, 1.0, 1.0],
            ],
        };
        let quad = |z: f32, mat: usize| Mesh {
            positions: vec![
                Vec3::new(-1.0, -1.0, z),
                Vec3::new(1.0, -1.0, z),
                Vec3::new(1.0, 1.0, z),
                Vec3::new(-1.0, 1.0, z),
            ],
            normals: vec![Vec3::Z; 4],
            uvs: vec![
                glam::Vec2::new(0.0, 0.0),
                glam::Vec2::new(1.0, 0.0),
                glam::Vec2::new(1.0, 1.0),
                glam::Vec2::new(0.0, 1.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: mat,
            ..Default::default()
        };
        let scene = Scene {
            meshes: vec![quad(-2.0, 0), quad(-5.0, 1)],
            materials: vec![
                Material {
                    base_map: Some(0),
                    alpha_cutoff: 0.5,
                    double_sided: true,
                    ..Default::default()
                },
                Material {
                    base_color: Vec3::new(0.0, 1.0, 0.0),
                    double_sided: true,
                    ..Default::default()
                },
            ],
            images: vec![img],
            ..Default::default()
        };
        let tracer = trace::Tracer::new(&scene, 1);
        // Ray through transparent left half (x = -0.6) passes z=-2 and hits z=-5!
        let (hit_pass, surf_pass) = tracer
            .hit(Vec3::new(-0.6, 0.0, 0.0), Vec3::NEG_Z)
            .expect("ray should pass transparent cutout and hit back quad");
        assert!((hit_pass.t - 5.0).abs() < 1e-3);
        assert!(surf_pass.albedo.y > 0.9);
        assert!(!tracer.occluded(Vec3::new(-0.6, 0.0, 0.0), Vec3::NEG_Z, 3.0));

        // Ray through opaque right half (x = +0.6) stops at z=-2!
        let (hit_block, _) = tracer
            .hit(Vec3::new(0.6, 0.0, 0.0), Vec3::NEG_Z)
            .expect("ray should hit opaque cutout half");
        assert!((hit_block.t - 2.0).abs() < 1e-3);
        assert!(tracer.occluded(Vec3::new(0.6, 0.0, 0.0), Vec3::NEG_Z, 3.0));
    }

    #[test]
    fn emissive_light_table_mis_and_atrous_denoiser_preserve_chart_isolation() {
        // Scene with an emissive ceiling quad over a diffuse floor quad.
        let floor = Mesh {
            positions: vec![
                Vec3::new(-2.0, 0.0, -2.0),
                Vec3::new(2.0, 0.0, -2.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(-2.0, 0.0, 2.0),
            ],
            normals: vec![Vec3::Y; 4],
            indices: vec![0, 2, 1, 0, 3, 2],
            material: 0,
            lightmapped: true,
            ..Default::default()
        };
        let lamp = Mesh {
            positions: vec![
                Vec3::new(-0.5, 2.0, -0.5),
                Vec3::new(0.5, 2.0, -0.5),
                Vec3::new(0.5, 2.0, 0.5),
                Vec3::new(-0.5, 2.0, 0.5),
            ],
            normals: vec![Vec3::NEG_Y; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 1,
            ..Default::default()
        };
        let scene = Scene {
            meshes: vec![floor, lamp],
            materials: vec![
                Material {
                    base_color: Vec3::splat(0.8),
                    ..Default::default()
                },
                Material {
                    base_color: Vec3::ZERO,
                    emissive: Vec3::splat(12.0),
                    double_sided: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let tracer = trace::Tracer::new(&scene, 2);
        assert_eq!(tracer.emissive.len(), 2);
        let em_sample = tracer
            .emissive
            .sample(0.25, glam::Vec2::new(0.4, 0.6))
            .expect("emissive sample");
        assert!(em_sample.pdf_area > 0.0 && em_sample.emissive.x > 10.0);
        assert!((power_heuristic(2.0, 2.0) - 0.5).abs() < 1e-6);

        // Verify 4-pass a-trous reduces noisy chart variance while keeping
        // chart 1 (bright) strictly isolated from chart 2 (dark).
        let (w, h) = (8, 4);
        let mut page = vec![[0.0f32; 4]; w * h];
        let mut charts = vec![0u32; w * h];
        let normals = vec![Vec3::Y; w * h];
        let mut positions = vec![Vec3::ZERO; w * h];
        let mut variance = vec![0.25f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                positions[i] = Vec3::new(x as f32 * 0.1, 0.0, y as f32 * 0.1);
                if x < 4 {
                    charts[i] = 1;
                    let noisy = if (x + y) % 2 == 0 { 1.4 } else { 0.6 };
                    page[i] = [noisy, noisy, noisy, 1.0];
                } else {
                    charts[i] = 2;
                    page[i] = [0.0, 0.0, 0.0, 1.0];
                    variance[i] = 0.0;
                }
            }
        }
        let guide = DenoiseGuide {
            normals: &normals,
            positions: &positions,
            charts: &charts,
            variance: &variance,
            texel_size: 0.1,
        };
        let denoised = atrous::denoise(&page, &guide, w, h);
        // Chart 2 stays strictly 0.0 (zero seam bleed across chart boundary!).
        for y in 0..h {
            for x in 4..w {
                assert_eq!(denoised[y * w + x][0], 0.0);
            }
        }
        // Chart 1 noise is smoothed towards 1.0.
        let denoised_ref = &denoised;
        let spread: f32 = (0..h)
            .flat_map(|y| (0..4).map(move |x| (denoised_ref[y * w + x][0] - 1.0).abs()))
            .fold(0.0, f32::max);
        assert!(
            spread < 0.2,
            "a-trous should reduce checkerboard noise, got spread {spread}"
        );
    }

    #[test]
    fn canonical_cpu_is_bit_identical_across_thread_counts_and_preview_rejected() {
        let floor = Mesh {
            positions: vec![
                Vec3::new(-1.0, 0.0, -1.0),
                Vec3::new(1.0, 0.0, -1.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(-1.0, 0.0, 1.0),
            ],
            normals: vec![Vec3::Y; 4],
            indices: vec![0, 2, 1, 0, 3, 2],
            material: 0,
            lightmapped: true,
            ..Default::default()
        };
        let scene = Scene {
            meshes: vec![floor],
            materials: vec![Material {
                base_color: Vec3::splat(0.7),
                ..Default::default()
            }],
            sky: SkyModel::Constant(Vec3::new(0.5, 0.6, 0.8)),
            ..Default::default()
        };
        let unwrap_mesh = vec![UnwrapMesh {
            positions: scene.meshes[0]
                .positions
                .iter()
                .map(|p| p.to_array())
                .collect(),
            normals: scene.meshes[0]
                .normals
                .iter()
                .map(|n| n.to_array())
                .collect(),
            indices: scene.meshes[0].indices.clone(),
        }];
        let atlas = unwrap(
            &unwrap_mesh,
            &PackSettings {
                texels_per_unit: 4.0,
                max_size: 32,
                ..Default::default()
            },
        )
        .expect("unwrap");
        let p1 = BakeProfile::CanonicalCpu {
            samples: 8,
            pass: 4,
            bounces: 2,
            denoise: true,
            threads: 1,
            seed: 42,
        };
        let p4 = BakeProfile::CanonicalCpu {
            samples: 8,
            pass: 8,
            bounces: 2,
            denoise: true,
            threads: 4,
            seed: 42,
        };
        let lm1 = lightmap::bake(&scene, &atlas, &[0], &p1, &mut |_, _, _| {});
        let lm4 = lightmap::bake(&scene, &atlas, &[0], &p4, &mut |_, _, _| {});
        assert!(!lm1.is_preview && !lm4.is_preview);
        assert_eq!(lm1.samples, 8);
        assert_eq!(
            lm1.pages, lm4.pages,
            "CanonicalCpu must be bit-identical across threads & pass sizes"
        );

        let vol_desc = VolumeDesc {
            min: Vec3::new(-1.0, 0.2, -1.0),
            max: Vec3::new(1.0, 1.2, 1.0),
            spacing: 1.0,
        };
        let v1 = volume::bake(&scene, &vol_desc, &p1);
        let v4 = volume::bake(&scene, &vol_desc, &p4);
        assert_eq!(
            v1.probes, v4.probes,
            "CanonicalCpu volume must be bit-identical across threads"
        );
        assert!(!v1.is_preview);

        // PreviewGpu produces is_preview = true and is hard-rejected by release gate.
        let preview = BakeProfile::PreviewGpu {
            target_samples: 4,
            max_seconds: 0.0,
            bounces: 1,
            seed: 42,
        };
        let lm_prev = lightmap::bake(&scene, &atlas, &[0], &preview, &mut |_, _, _| {});
        assert!(lm_prev.is_preview);
        assert!(reject_preview_for_release("level1", lm_prev.is_preview).is_err());
        assert!(reject_preview_for_release("level1", lm1.is_preview).is_ok());
        assert!(
            reject_preview_source_for_release(
                "content/lightmaps/level1.ts",
                &format!("// {PREVIEW_MARKER}\nexport default file.lightmap({{}});")
            )
            .is_err()
        );
    }

    #[cfg(feature = "gpu-preview")]
    #[test]
    fn gpu_preview_lightmap_and_volume_converge_to_canonical_cpu() {
        use og_render_data::light::{LightDesc, LightKind, LightMobility};

        let floor = Mesh {
            positions: vec![
                Vec3::new(-2.0, 0.0, -2.0),
                Vec3::new(2.0, 0.0, -2.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(-2.0, 0.0, 2.0),
            ],
            normals: vec![Vec3::Y; 4],
            indices: vec![0, 2, 1, 0, 3, 2],
            material: 0,
            lightmapped: true,
            ..Default::default()
        };
        let lamp = Mesh {
            positions: vec![
                Vec3::new(-0.5, 2.0, -0.5),
                Vec3::new(0.5, 2.0, -0.5),
                Vec3::new(0.5, 2.0, 0.5),
                Vec3::new(-0.5, 2.0, 0.5),
            ],
            normals: vec![Vec3::NEG_Y; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 1,
            ..Default::default()
        };
        let scene = Scene {
            meshes: vec![floor, lamp],
            materials: vec![
                Material {
                    base_color: Vec3::splat(0.75),
                    ..Default::default()
                },
                Material {
                    base_color: Vec3::ZERO,
                    emissive: Vec3::new(8.0, 6.0, 4.0),
                    double_sided: true,
                    ..Default::default()
                },
            ],
            lights: vec![LightDesc {
                kind: LightKind::Point,
                position: Vec3::new(0.0, 1.5, 0.0),
                color: Vec3::new(0.8, 0.9, 1.0),
                intensity: 6.0,
                range: 10.0,
                radius: 0.1,
                cast_shadows: false,
                sheltered: false,
                exposure_weight: 1.0,
                mobility: LightMobility::Static,
            }],
            sky: SkyModel::Constant(Vec3::new(0.25, 0.35, 0.5)),
            ..Default::default()
        };
        let unwrap_mesh = vec![UnwrapMesh {
            positions: scene.meshes[0]
                .positions
                .iter()
                .map(|p| p.to_array())
                .collect(),
            normals: scene.meshes[0]
                .normals
                .iter()
                .map(|n| n.to_array())
                .collect(),
            indices: scene.meshes[0].indices.clone(),
        }];
        let atlas = unwrap(
            &unwrap_mesh,
            &PackSettings {
                texels_per_unit: 4.0,
                max_size: 32,
                ..Default::default()
            },
        )
        .expect("unwrap");

        let cpu_profile = BakeProfile::CanonicalCpu {
            samples: 64,
            pass: 32,
            bounces: 2,
            denoise: true,
            threads: 4,
            seed: 99,
        };
        let gpu_profile = BakeProfile::PreviewGpu {
            target_samples: 64,
            max_seconds: 0.0,
            bounces: 2,
            seed: 99,
        };
        let lm_cpu = lightmap::bake(&scene, &atlas, &[0], &cpu_profile, &mut |_, _, _| {});
        let lm_gpu = lightmap::bake(&scene, &atlas, &[0], &gpu_profile, &mut |_, _, _| {});
        assert!(lm_gpu.is_preview);
        assert_eq!(lm_gpu.samples, 64);

        let mean_rgb = |lm: &Lightmap| -> Vec3 {
            let mut sum = Vec3::ZERO;
            let mut cnt = 0.0f32;
            for px in &lm.pages[0].irradiance {
                if px[3] >= 0.99 {
                    sum += Vec3::new(px[0], px[1], px[2]);
                    cnt += 1.0;
                }
            }
            sum / cnt.max(1.0)
        };
        let m_cpu = mean_rgb(&lm_cpu);
        let m_gpu = mean_rgb(&lm_gpu);
        assert!(
            m_cpu.min_element() > 0.1 && m_gpu.min_element() > 0.1,
            "both CPU ({m_cpu:?}) and GPU ({m_gpu:?}) must receive positive light"
        );
        let rel_err = (m_gpu - m_cpu).length() / m_cpu.length().max(1e-4);
        assert!(
            rel_err < 0.15,
            "GPU preview mean irradiance ({m_gpu:?}) diverged from CanonicalCpu ({m_cpu:?}) by {:.1}%",
            rel_err * 100.0
        );

        let vol_desc = VolumeDesc {
            min: Vec3::new(-1.0, 0.3, -1.0),
            max: Vec3::new(1.0, 1.3, 1.0),
            spacing: 1.0,
        };
        let v_cpu = volume::bake(&scene, &vol_desc, &cpu_profile);
        let v_gpu = volume::bake(&scene, &vol_desc, &gpu_profile);
        assert!(v_gpu.is_preview);
        assert_eq!(v_cpu.probes.len(), v_gpu.probes.len());
        let avg_vol = |v: &Volume| -> Vec3 {
            let sum: Vec3 = v
                .probes
                .iter()
                .map(|p| volume::irradiance(p, Vec3::Y))
                .sum();
            sum / v.probes.len().max(1) as f32
        };
        let vc = avg_vol(&v_cpu);
        let vg = avg_vol(&v_gpu);
        let vol_err = (vg - vc).length() / vc.length().max(1e-4);
        assert!(
            vol_err < 0.15,
            "GPU preview volume ({vg:?}) diverged from CanonicalCpu ({vc:?}) by {:.1}%",
            vol_err * 100.0
        );
    }
}
