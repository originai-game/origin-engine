//! Lightmaps: every lightmapped mesh's triangles rasterised into the
//! atlas pages, each covered texel traced from its surface point over the
//! hemisphere of its normal, progressively (passes of samples, each pass
//! added to the last), then the uncovered and inside-geometry texels filled
//! from their neighbours so bilinear filtering never reads black, and a
//! light edge-aware filter over each chart.
//!
//! A texel stores the irradiance from the scene over π (the renderer
//! multiplies it by the albedo, as it does the environment's irradiance),
//! its static lights' direct light included, in linear RGB, with alpha 1
//! where a surface was traced; and beside it the direction that light
//! arrives from: the mean of the arriving directions weighted by the
//! luminance each brings, a vector of length 1 when it all comes from one
//! direction and 0 when it comes evenly from the hemisphere. The renderer
//! weighs the irradiance by it along a normal map's bumps (lightmap.wgsl),
//! so a baked wall keeps its relief where only bounced light reaches it.

use crate::atlas::Atlas;
use crate::atrous::{DenoiseGuide, WelfordLuma, denoise, denoise_direction};
use crate::oidn;
use crate::profile::BakeProfile;
use crate::scene::Scene;
use crate::sky::luminance;
use crate::trace::{Rng, Tracer, cosine_dir, r2};
use glam::{Vec2, Vec3};
use std::time::Instant;

/// One traced page: `width × height` texels of each, row by row from the
/// top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightmapPage {
    /// Irradiance over π, linear RGB; alpha 1 traced, 0.5 dilated, 0 empty.
    pub irradiance: Vec<[f32; 4]>,
    /// The light's mean arriving direction (xyz, world space, length 0 to
    /// 1), with the irradiance's alpha.
    pub direction: Vec<[f32; 4]>,
}

/// The traced pages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lightmap {
    pub width: u32,
    pub height: u32,
    pub pages: Vec<LightmapPage>,
    /// Samples every covered texel got.
    pub samples: u32,
    /// Texels traced (covered by some triangle).
    pub texels: usize,
    /// `true` iff produced by [`BakeProfile::PreviewGpu`]; rejected by `og build`.
    pub is_preview: bool,
}

/// A covered texel: where on which surface it lies.
#[derive(Clone, Copy, Debug)]
struct Texel {
    page: u32,
    index: u32,
    /// Unique chart island id (across meshes and UV seams) so denoising never
    /// bleeds light across adjacent charts that share a similar normal.
    chart: u32,
    position: Vec3,
    normal: Vec3,
    face: Vec3,
    /// Its centre is inside its triangle (else the nearest point of one).
    interior: bool,
}

fn find_root(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        parent[x as usize] = parent[parent[x as usize] as usize];
        x = parent[x as usize];
    }
    x
}

/// Rasterises the atlas: per page, the texels its triangles cover, with
/// their world point and normals. `meshes[i]` is the scene mesh atlas
/// mesh `i` was charted from.
fn rasterise(scene: &Scene, atlas: &Atlas, meshes: &[usize]) -> Vec<Texel> {
    let (w, h) = (atlas.width as i32, atlas.height as i32);
    let pages = atlas.pages as usize;
    let mut slots: Vec<Option<Texel>> = vec![None; pages * (w * h) as usize];
    let mut next_chart = 1u32;
    for (am, &si) in atlas.meshes.iter().zip(meshes) {
        let src = &scene.meshes[si];
        // Connected components in `am.indices` correspond 1-to-1 with xatlas UV
        // charts because xatlas splits vertices along chart seams.
        let mut parent: Vec<u32> = (0..am.vertices.len() as u32).collect();
        for tri in am.indices.as_chunks::<3>().0 {
            let r0 = find_root(&mut parent, tri[0]);
            let r1 = find_root(&mut parent, tri[1]);
            let r2 = find_root(&mut parent, tri[2]);
            if r1 != r0 {
                parent[r1 as usize] = r0;
            }
            if r2 != r0 {
                parent[r2 as usize] = r0;
            }
        }
        let mut chart_of = vec![0u32; am.vertices.len()];
        for i in 0..am.vertices.len() {
            let r = find_root(&mut parent, i as u32) as usize;
            if chart_of[r] == 0 {
                chart_of[r] = next_chart;
                next_chart = next_chart.wrapping_add(1).max(1);
            }
            chart_of[i] = chart_of[r];
        }
        for tri in am.indices.as_chunks::<3>().0 {
            let chart = chart_of[tri[0] as usize];
            let v = [tri[0], tri[1], tri[2]].map(|i| am.vertices[i as usize]);
            let page = v[0].page;
            let uv = v.map(|x| Vec2::from(x.uv));
            let p = v.map(|x| src.positions[x.xref as usize]);
            let n = v.map(|x| src.normals.get(x.xref as usize).copied().unwrap_or(Vec3::Y));
            let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::ZERO);
            if face == Vec3::ZERO {
                continue;
            }
            let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
            if area.abs() < 1e-12 {
                continue;
            }
            let min = uv[0].min(uv[1]).min(uv[2]);
            let max = uv[0].max(uv[1]).max(uv[2]);
            let (x0, y0) = (
                (min.x - 1.0).floor().max(0.0) as i32,
                (min.y - 1.0).floor().max(0.0) as i32,
            );
            let (x1, y1) = (
                (max.x + 1.0).ceil().min(w as f32 - 1.0) as i32,
                (max.y + 1.0).ceil().min(h as f32 - 1.0) as i32,
            );
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let bary = |q: Vec2| {
                        let b1 = (q - uv[0]).perp_dot(uv[2] - uv[0]) / area;
                        let b2 = (uv[1] - uv[0]).perp_dot(q - uv[0]) / area;
                        Vec3::new(1.0 - b1 - b2, b1, b2)
                    };
                    let b = bary(c);
                    let inside = b.min_element() >= -1e-4;
                    let (b, interior) = if inside {
                        (b, true)
                    } else {
                        // The nearest point of the triangle, if within the texel.
                        let q = closest_on_triangle(c, uv);
                        if (q - c).length() > 0.75 {
                            continue;
                        }
                        // Nudged inside, off the edge.
                        let cen = (uv[0] + uv[1] + uv[2]) / 3.0;
                        (bary(q + (cen - q) * 0.01), false)
                    };
                    let slot = &mut slots[page as usize * (w * h) as usize + (y * w + x) as usize];
                    if slot.is_some_and(|s| s.interior || !interior) {
                        continue;
                    }
                    let position = p[0] * b.x + p[1] * b.y + p[2] * b.z;
                    let mut normal = (n[0] * b.x + n[1] * b.y + n[2] * b.z).normalize_or(face);
                    if normal.dot(face) < 0.0 {
                        normal = face;
                    }
                    *slot = Some(Texel {
                        page,
                        index: (y * w + x) as u32,
                        chart,
                        position,
                        normal,
                        face,
                        interior,
                    });
                }
            }
        }
    }
    slots.into_iter().flatten().collect()
}

fn closest_on_triangle(p: Vec2, t: [Vec2; 3]) -> Vec2 {
    let seg = |a: Vec2, b: Vec2| og_core::math::closest_on_segment(p, a, b);
    let cands = [seg(t[0], t[1]), seg(t[1], t[2]), seg(t[2], t[0])];
    cands
        .into_iter()
        .min_by(|a, b| {
            (*a - p)
                .length_squared()
                .total_cmp(&(*b - p).length_squared())
        })
        .unwrap_or(p)
}

/// Bakes the lightmap of `atlas` (charted from `meshes`, indices into the
/// scene's meshes) under `profile`.
///
/// Under [`BakeProfile::CanonicalCpu`], wall-clock truncation is strictly
/// forbidden and per-texel RNG streams depend only on `(seed, page, texel, sample)`
/// so output is bit-identical regardless of `threads`.
///
/// `progress` hears `(samples_done, total_samples, elapsed_seconds)` after each pass.
pub fn bake(
    scene: &Scene,
    atlas: &Atlas,
    meshes: &[usize],
    profile: &BakeProfile,
    progress: &mut dyn FnMut(u32, u32, f32),
) -> Lightmap {
    let started = Instant::now();
    let (total, pass_size, bounces, do_denoise, req_threads, base_seed, max_seconds, is_preview) =
        match *profile {
            BakeProfile::CanonicalCpu {
                samples,
                pass,
                bounces,
                denoise,
                threads,
                seed,
            } => (
                samples.max(1),
                pass.max(1),
                bounces,
                denoise,
                threads,
                seed,
                None,
                false,
            ),
            BakeProfile::PreviewGpu {
                target_samples,
                max_seconds,
                bounces,
                seed,
            } => (
                target_samples.max(1),
                16,
                bounces,
                true,
                0,
                seed,
                (max_seconds > 0.0).then_some(max_seconds),
                true,
            ),
        };

    let tracer = Tracer::new(scene, bounces);
    let statics = tracer.has_static();
    let texels = rasterise(scene, atlas, meshes);
    let n = texels.len();
    let threads = if req_threads == 0 {
        std::thread::available_parallelism().map_or(4, |n| n.get())
    } else {
        req_threads
    }
    .max(1);
    // Per texel: radiance sum, Welford online luminance stats, luminance-weighted
    // arriving direction, and count of samples that started inside geometry.
    let mut sums = vec![Vec3::ZERO; n];
    let mut welfords = vec![WelfordLuma::default(); n];
    let mut along = vec![(Vec3::ZERO, 0.0f32); n];
    let mut inside = vec![0u32; n];
    let pass = pass_size.clamp(1, total);
    let mut done = 0;

    #[cfg(feature = "gpu-preview")]
    let gpu_ran = if is_preview {
        let gpu_texels: Vec<crate::gpu::GpuTexel> = texels
            .iter()
            .map(|t| crate::gpu::GpuTexel {
                page: t.page,
                index: t.index,
                position: t.position,
                normal: t.normal,
                face: t.face,
            })
            .collect();
        if let Some(res) = crate::gpu::bake_lightmap(
            scene,
            &tracer,
            &gpu_texels,
            total,
            pass,
            bounces,
            base_seed,
            max_seconds,
            started,
            progress,
        ) {
            sums = res.sums;
            welfords = res.welfords;
            along = res.along;
            inside = res.inside;
            done = res.done;
            true
        } else {
            false
        }
    } else {
        false
    };
    #[cfg(not(feature = "gpu-preview"))]
    let gpu_ran = false;

    if !gpu_ran {
        while done < total {
            let count = pass.min(total - done);
            let chunk = n.div_ceil(threads).max(1);
            std::thread::scope(|s| {
                for ((((ts, sum), welf), dir), ins) in texels
                    .chunks(chunk)
                    .zip(sums.chunks_mut(chunk))
                    .zip(welfords.chunks_mut(chunk))
                    .zip(along.chunks_mut(chunk))
                    .zip(inside.chunks_mut(chunk))
                {
                    let tracer = &tracer;
                    s.spawn(move || {
                        for ((((t, sum), welf), dir), ins) in ts
                            .iter()
                            .zip(sum.iter_mut())
                            .zip(welf.iter_mut())
                            .zip(dir.iter_mut())
                            .zip(ins.iter_mut())
                        {
                            let seed = base_seed ^ ((t.page as u64) << 40) ^ t.index as u64;
                            let mut shift = Rng::new(seed);
                            let offset = Vec2::new(shift.next_f32(), shift.next_f32());
                            let origin = t.position + t.face * tracer.epsilon * 4.0;
                            for i in done..done + count {
                                // Strictly per-(texel, sample) RNG so output is
                                // bit-identical across pass sizes and thread counts.
                                let mut rng = Rng::new(
                                    seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(
                                        (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                                    ),
                                );
                                let mut d = cosine_dir(t.normal, r2(i, offset));
                                if d.dot(t.face) <= 0.0 {
                                    d = (d - t.face * d.dot(t.face) * 1.01).normalize_or(t.face);
                                }
                                let (l, back) = tracer.radiance(origin, d, &mut rng);
                                let mut sample_e = l;
                                *ins += back as u32;
                                // A cosine-weighted sample's share of the
                                // irradiance is its radiance.
                                let lum = luminance(l);
                                dir.0 += d * lum;
                                dir.1 += lum;
                                // A static light's direct light is the bake's
                                // too (one sample of each rect light a pass).
                                if statics {
                                    tracer.arriving(
                                        origin,
                                        Some(t.normal),
                                        true,
                                        &mut rng,
                                        &mut |e, to| {
                                            let e = e * t.normal.dot(to) / std::f32::consts::PI;
                                            sample_e += e;
                                            let lum = luminance(e);
                                            dir.0 += to * lum;
                                            dir.1 += lum;
                                        },
                                    );
                                }
                                *sum += sample_e;
                                welf.update(luminance(sample_e));
                            }
                        }
                    });
                }
            });
            done += count;
            let secs = started.elapsed().as_secs_f32();
            progress(done, total, secs);
            // Wall-clock early exit is ONLY permitted in PreviewGpu; CanonicalCpu
            // always runs all `total` samples deterministically.
            if let Some(limit) = max_seconds
                && secs >= limit
            {
                break;
            }
        }
    }
    let (w, h) = (atlas.width as usize, atlas.height as usize);
    let mut pages = vec![vec![[0.0f32; 4]; w * h]; atlas.pages as usize];
    let mut directions = vec![vec![[0.0f32; 4]; w * h]; atlas.pages as usize];
    // Per-texel guide buffers for the 4-pass Welford à-trous denoiser.
    let mut normals = vec![vec![Vec3::ZERO; w * h]; atlas.pages as usize];
    let mut positions = vec![vec![Vec3::ZERO; w * h]; atlas.pages as usize];
    let mut charts = vec![vec![0u32; w * h]; atlas.pages as usize];
    let mut variances = vec![vec![0.0f32; w * h]; atlas.pages as usize];
    for (i, t) in texels.iter().enumerate() {
        // A texel whose samples start inside geometry (behind a wall that
        // meets its surface) would show the inside's darkness: dropped,
        // and filled from its neighbours below.
        if inside[i] * 4 > done {
            continue;
        }
        let e = sums[i] / done.max(1) as f32;
        let p = t.page as usize;
        let idx = t.index as usize;
        pages[p][idx] = [e.x, e.y, e.z, 1.0];
        let (sum, weight) = along[i];
        let d = if weight > 0.0 {
            sum / weight
        } else {
            Vec3::ZERO
        };
        directions[p][idx] = [d.x, d.y, d.z, 1.0];
        normals[p][idx] = t.normal;
        positions[p][idx] = t.position;
        charts[p][idx] = t.chart;
        variances[p][idx] = welfords[i].variance();
    }
    // 4-pass SVGF variance-guided edge-stopping à-trous wavelet denoiser over each page
    // (with optional external Intel OIDN bridge for PreviewGpu only).
    if do_denoise {
        for p in 0..pages.len() {
            let texel_size = estimate_texel_size(&positions[p], &charts[p], w, h);
            let guide = DenoiseGuide {
                normals: &normals[p],
                positions: &positions[p],
                charts: &charts[p],
                variance: &variances[p],
                texel_size,
            };
            pages[p] = if is_preview {
                oidn::try_denoise(&pages[p], &normals[p], w, h)
                    .unwrap_or_else(|| denoise(&pages[p], &guide, w, h))
            } else {
                denoise(&pages[p], &guide, w, h)
            };
            directions[p] = denoise_direction(&directions[p], &guide, w, h);
        }
    }
    for page in pages.iter_mut().chain(&mut directions) {
        dilate(page, w, h, 8);
    }
    Lightmap {
        width: atlas.width,
        height: atlas.height,
        pages: pages
            .into_iter()
            .zip(directions)
            .map(|(irradiance, direction)| LightmapPage {
                irradiance,
                direction,
            })
            .collect(),
        samples: done,
        texels: n,
        is_preview,
    }
}

/// Estimates median/mean world-space texel spacing within same-chart adjacent
/// texels for plane-distance scaling in the à-trous denoiser.
fn estimate_texel_size(positions: &[Vec3], charts: &[u32], w: usize, h: usize) -> f32 {
    let mut sum = 0.0f32;
    let mut count = 0u32;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let c = charts[i];
            if c == 0 {
                continue;
            }
            if x + 1 < w && charts[i + 1] == c {
                let d = (positions[i + 1] - positions[i]).length();
                if d > 1e-6 && d.is_finite() {
                    sum += d;
                    count += 1;
                }
            }
            if y + 1 < h && charts[i + w] == c {
                let d = (positions[i + w] - positions[i]).length();
                if d > 1e-6 && d.is_finite() {
                    sum += d;
                    count += 1;
                }
            }
        }
    }
    if count > 0 {
        (sum / count as f32).max(1e-4)
    } else {
        0.1
    }
}

/// Fills empty texels (alpha 0) next to filled ones with their mean, ring
/// by ring, `rings` times; the filled ones keep alpha 1, the dilated ones
/// get 0.5 (still lit, never traced).
pub fn dilate(page: &mut [[f32; 4]], w: usize, h: usize, rings: u32) {
    if rings == 0 || page.is_empty() {
        return;
    }
    let mut src = vec![[0.0f32; 4]; page.len()];
    for _ in 0..rings {
        src.copy_from_slice(page);
        let mut grew = false;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if src[i][3] > 0.0 {
                    continue;
                }
                let mut sum = [0.0f32; 3];
                let mut count = 0.0;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                        if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                            continue;
                        }
                        let j = yy as usize * w + xx as usize;
                        if src[j][3] > 0.0 {
                            for k in 0..3 {
                                sum[k] += src[j][k];
                            }
                            count += 1.0;
                        }
                    }
                }
                if count > 0.0 {
                    page[i] = [sum[0] / count, sum[1] / count, sum[2] / count, 0.5];
                    grew = true;
                }
            }
        }
        if !grew {
            break;
        }
    }
}
