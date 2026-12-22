//! One offscreen renderer per command, shared across views and clip poses.
use super::{Failure, failed, views::View};
use glam::{DVec3, Mat4, Vec3};
use og_render::{
    Antialias, Background, Camera, DebugView, EnvironmentMap, EnvironmentMapData, Exposure,
    IdSources, Projection, RenderDesc, RenderScene, RenderTarget, Renderer, Tonemap,
};
use og_shape_tools::{Image, Preview, Scene, ViewCamera, preview::cameras};

pub(super) fn environment(bytes: Vec<u8>) -> Result<EnvironmentMapData, String> {
    use og_render_data::bake::{Equirect, bake};
    let mut rgb = Vec::new();
    let (width, height) = if bytes.starts_with(b"#?") {
        let mut rows = og_cook::runtime::HdrRows::new(bytes)?;
        let mut row = Vec::new();
        while rows.next_row(&mut row)? {
            rgb.extend_from_slice(&row);
        }
        (rows.width(), rows.height())
    } else {
        let image = og_interop::texture::decode(&bytes).map_err(|e| e.to_string())?;
        for pixel in image.rgba.as_chunks::<4>().0 {
            rgb.extend(
                pixel[..3]
                    .iter()
                    .map(|&c| og_shape_tools::sampler::to_linear(f64::from(c) / 255.0) as f32),
            );
        }
        (image.width, image.height)
    };
    bake(
        &Equirect {
            width,
            height,
            rgb: &rgb,
        },
        &Default::default(),
    )
}

#[derive(Default)]
pub(in crate::commands::model) struct Studio(Option<Renderer>);

pub(super) struct Frames {
    pub images: Vec<Image>,
    pub cameras: Vec<ViewCamera>,
    pub undrawn: Vec<(String, String)>,
    ids: Vec<u32>,
}

fn gltf(v: DVec3) -> Vec3 {
    Vec3::new(v.x as f32, v.z as f32, -v.y as f32)
}

/// Where a view's key light is: above and over the viewer's left shoulder,
/// whichever side of the subject the camera stands on, so the back is lit
/// as the front is. Straight from above or below the picture's up is the
/// far side.
fn key_light(position: Vec3, target: Vec3, up: Vec3) -> Vec3 {
    let back = (position - target).normalize_or_zero();
    let flat = Vec3::new(back.x, 0., back.z);
    let (back, up) = if flat.length() > 0.1 {
        (flat.normalize(), Vec3::Y)
    } else {
        (back, (up - back * up.dot(back)).normalize_or_zero())
    };
    -0.6 * up.cross(back) + up + 0.65 * back
}

impl Studio {
    const EXPOSURE_EV: f32 = 0.;

    pub(super) fn report(&self, report: &mut serde_json::Value) {
        // UV layouts never open a renderer and have no camera exposure.
        if let Some(renderer) = &self.0 {
            let info = renderer.info();
            report["device"] = serde_json::json!(info.adapter);
            report["antialias"] = serde_json::json!(format!("{:?}", info.antialias));
            report["exposureEv"] = serde_json::json!(Self::EXPOSURE_EV);
        }
    }

    pub(in crate::commands::model) fn named(
        &mut self,
        source: &Scene,
        view: &View,
        size: (u32, u32),
        unlit: bool,
    ) -> Result<(Image, ViewCamera, Vec<u32>), Failure> {
        let d = Preview {
            transparent: true,
            no_ground: true,
            no_edges: unlit,
            unlit,
            ..view.preview(size)
        };
        let mut frames = self.draw(source, &d, None)?;
        Ok((frames.images.remove(0), frames.cameras[0], frames.ids))
    }

    pub(super) fn draw(
        &mut self,
        source: &Scene,
        d: &Preview,
        env: Option<&EnvironmentMapData>,
    ) -> Result<Frames, Failure> {
        let cameras = cameras(source, d).map_err(failed)?;
        // The renderer's glTF loader reads core images. Resolve extension
        // formats with the engine codec without changing the imported mesh.
        let mut prepared = std::borrow::Cow::Borrowed(source);
        let mut undrawn = Vec::new();
        for (index, part) in source.parts.iter().enumerate() {
            for (slot, (kind, map)) in part.material.map_slots().into_iter().enumerate() {
                let Some(map) = map else { continue };
                let replacement = if part.solid.uvs.is_none() {
                    undrawn.push((part.name.clone(), format!("{kind}: no UVs")));
                    None
                } else if matches!(map.mime.as_str(), "image/png" | "image/jpeg") {
                    continue;
                } else {
                    match og_interop::texture::decode(&map.bytes) {
                        Ok(image) => Some(og_shape_tools::Texture::from_bytes(
                            &map.name,
                            og_interop::texture::encode_png(&image),
                        )),
                        Err(e) => {
                            undrawn.push((part.name.clone(), format!("{kind}: {e}")));
                            None
                        }
                    }
                };
                *prepared.to_mut().parts[index].material.maps_mut()[slot].1 = replacement;
            }
        }
        let bytes = og_interop::gltf::write::glb(&prepared).map_err(failed)?;
        let model = og_render::gltf::load_glb(&bytes).map_err(failed)?;
        let mut scene = RenderScene::new();
        model
            .add_to(&mut scene)
            .instance(&mut scene, Mat4::IDENTITY);
        let (min, max) = d.frame.map_or((model.min, model.max), |(a, b)| {
            let (a, b) = (gltf(a) * 0.001, gltf(b) * 0.001);
            (a.min(b), a.max(b))
        });
        let span = (max - min).length();
        let center = (min + max) * 0.5;
        // Keep the shadow resolution on the subject, not the backdrop.
        scene.lighting.light.shadow_bounds = og_render_data::light::ShadowBounds::Sphere {
            center,
            radius: span,
        };
        if !d.no_ground && !d.transparent {
            let floor = scene.add_mesh(og_render_data::shapes::plane(span * 20., 1.));
            let material = scene.add_material(Default::default());
            let base = Vec3::new(center.x, min.y, center.z);
            scene.add_instance(floor, material, Mat4::from_translation(base));
        }
        if !d.no_edges {
            let mut points = Vec::new();
            for part in &source.parts {
                for (a, b) in part.solid.real_edges() {
                    points.extend([a, b].map(|i| gltf(part.solid.positions[i as usize]) * 0.001));
                }
            }
            let mut lines = og_render::debug::segments(points, [0.025, 0.025, 0.025, 0.65], 1.);
            lines.depth_test = true;
            lines.layer = og_render::LineLayer::Scene;
            scene.effects.lines.push(lines);
        }
        if let Some(map) = env {
            let map = scene.add_environment_map(map.clone());
            scene.lighting.environment_map = Some(EnvironmentMap::new(map));
        }
        scene.lighting.environment.background = Background::Color(Vec3::splat(0.55));
        scene.look.post.ssr = None;
        scene.look.post.gi = None;
        if d.unlit {
            scene.frame.debug = DebugView::Albedo;
            scene.look.post.tonemap = Tonemap::None;
            scene.look.post.bloom = None;
            scene.look.post.ao = None;
        }
        let mut images = Vec::new();
        let mut ids = Vec::new();
        for c in &cameras {
            let (width, height) = (c.width, c.height);
            let renderer = match &mut self.0 {
                Some(r) => {
                    if r.size() != (width, height) {
                        r.resize(width, height);
                    }
                    r
                }
                slot => slot.insert(
                    Renderer::new_blocking(&RenderDesc {
                        width,
                        height,
                        antialias: if d.unlit {
                            Antialias::Off
                        } else {
                            Antialias::Msaa4
                        },
                        ..Default::default()
                    })
                    .map_err(|e| match e {
                        og_render::RenderError::NoAdapter(_) => Failure::NoAdapter(e.to_string()),
                        _ => failed(e),
                    })?,
                ),
            };
            let position = gltf(c.position) * 0.001;
            let target = gltf(c.target) * 0.001;
            let distance = position.distance(target);
            scene.lighting.light.direction_to_light = key_light(position, target, gltf(c.up));
            scene.frame.camera = Camera {
                position,
                target,
                up: gltf(c.up),
                projection: match c.fov {
                    Some(f) => Projection::Perspective {
                        fov_y_degrees: f.to_degrees() as f32,
                    },
                    None => Projection::Orthographic {
                        height: c.ortho_height as f32 * 0.001,
                    },
                },
                near: distance * 0.001,
                far: distance + span * 15.0 + target.distance(center),
                exposure: Exposure::Manual {
                    ev: Self::EXPOSURE_EV,
                },
            };
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .map_err(failed)?;
            let mut rgba = renderer.read_offscreen().map_err(failed)?.pixels;
            if d.transparent {
                let sources = IdSources {
                    // The exporter assigns one material slot per source part, even when node traversal reverses them.
                    instances: model
                        .primitives
                        .iter()
                        .map(|p| p.material as u32 + 1)
                        .collect(),
                    ..Default::default()
                };
                ids = og_render::render_ids(&scene, &sources, &|_, _, _| None, width, height).ids;
                for (pixel, &id) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(&ids) {
                    if id == 0 {
                        pixel.fill(0);
                    }
                }
            }
            images.push(Image {
                width,
                height,
                rgba,
            });
        }
        Ok(Frames {
            images,
            cameras,
            undrawn,
            ids,
        })
    }
}
