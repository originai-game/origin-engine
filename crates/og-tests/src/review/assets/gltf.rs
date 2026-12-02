//! The glTF files of the asset scenes, written here as `.glb`s and cooked
//! into one project (once per process), drawn from its blobs as og-runtime
//! draws a model:
//! - `uv-transform`: `KHR_texture_transform` on two quads of one 2 × 2
//!   atlas texture (red, green, blue and yellow cells, each with a white
//!   marker in its top-left corner and a dark border): left tiled (repeat
//!   3 × 2, rotated 0.35 rad, offset 0.1 along u), right its yellow cell
//!   alone (offset 0.5 0.5, repeat 0.5 0.5); each material's emissive slot
//!   has no transform, so the cook must carry the transform rather than
//!   bake it into the uvs;
//! - `lights`: `KHR_lights_punctual` over a floor with a box at its middle;
//! - `instancing`: `EXT_mesh_gpu_instancing` (required), one box mesh at
//!   seven instances along a row, each turned 0.2 rad more and scaled 0.6
//!   to 1.2;
//! - `variants`: `KHR_materials_variants`, a grey body with a grey trim
//!   box on it; variant 0 (`red`) maps the body red and leaves the trim
//!   grey, variant 1 (`blue`) maps the body blue and the trim gold.

use glam::{Quat, Vec3};
use og_cook::runtime::{Bundle, CookedModel, ModelParts};
use og_render::{RenderScene, RgbaImage};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;

/// `bufferView.target` of vertex data.
const VERTICES: u32 = 34962;

/// A `.glb` being written: its JSON and its binary chunk.
struct Glb {
    json: Value,
    bin: Vec<u8>,
}

impl Glb {
    fn new() -> Glb {
        Glb {
            json: json!({
                "asset": { "version": "2.0", "generator": "og-tests review::assets" },
                "scene": 0,
                "scenes": [{ "nodes": [] }],
                "nodes": [], "meshes": [], "materials": [], "textures": [], "images": [],
                "accessors": [], "bufferViews": [], "buffers": [],
                "extensionsUsed": [],
            }),
            bin: Vec::new(),
        }
    }

    fn push(&mut self, list: &str, item: Value) -> usize {
        let a = self.json[list].as_array_mut().expect("a list");
        a.push(item);
        a.len() - 1
    }

    fn uses(&mut self, ext: &str, required: bool) {
        self.push("extensionsUsed", json!(ext));
        if required {
            if self.json.get("extensionsRequired").is_none() {
                self.json["extensionsRequired"] = json!([]);
            }
            self.push("extensionsRequired", json!(ext));
        }
    }

    /// A buffer view of `bytes`, for vertex data (`target` 34962), indices
    /// (34963) or neither (0: an image, instance transforms).
    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut view = json!({ "buffer": 0, "byteOffset": offset, "byteLength": bytes.len() });
        if target != 0 {
            view["target"] = json!(target);
        }
        self.push("bufferViews", view)
    }

    /// A float accessor of `ty` (`VEC3`, `VEC2`, `VEC4`) over `values`,
    /// its view's `target` as [`Glb::view`]'s.
    fn floats(&mut self, values: &[f32], ty: &str, width: usize, target: u32) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let mut acc = json!({
            "bufferView": view, "componentType": 5126,
            "count": values.len() / width, "type": ty,
        });
        if ty == "VEC3" {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in values.chunks(3) {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            acc["min"] = json!(lo);
            acc["max"] = json!(hi);
        }
        self.push("accessors", acc)
    }

    /// A primitive of `g` drawn with `material`.
    fn primitive(&mut self, g: &Geometry, material: usize) -> Value {
        let position = self.floats(&g.positions, "VEC3", 3, VERTICES);
        let normal = self.floats(&g.normals, "VEC3", 3, VERTICES);
        let uv = self.floats(&g.uvs, "VEC2", 2, VERTICES);
        let bytes: Vec<u8> = g.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, 34963);
        let indices = self.push(
            "accessors",
            json!({ "bufferView": view, "componentType": 5123, "count": g.indices.len(), "type": "SCALAR" }),
        );
        json!({
            "attributes": { "POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv },
            "indices": indices, "material": material,
        })
    }

    /// A mesh of `primitives` on a new root node with `node` (its
    /// transform, extensions) merged in; the node's index.
    fn mesh_node(&mut self, name: &str, primitives: Vec<Value>, node: Value) -> usize {
        let mesh = self.push("meshes", json!({ "name": name, "primitives": primitives }));
        let mut n = json!({ "name": name, "mesh": mesh });
        n.as_object_mut()
            .expect("an object")
            .extend(node.as_object().cloned().unwrap_or_default());
        self.node(n)
    }

    /// A root node of the default scene.
    fn node(&mut self, node: Value) -> usize {
        let n = self.push("nodes", node);
        self.json["scenes"][0]["nodes"]
            .as_array_mut()
            .expect("a list")
            .push(json!(n));
        n
    }

    /// A PNG image and a texture of it.
    fn texture(&mut self, image: &RgbaImage) -> usize {
        let view = self.view(&og_render::png(image), 0);
        let source = self.push(
            "images",
            json!({ "bufferView": view, "mimeType": "image/png" }),
        );
        self.push("textures", json!({ "source": source }))
    }

    fn finish(mut self) -> Vec<u8> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.json["buffers"] = json!([{ "byteLength": self.bin.len() }]);
        // glTF allows no empty top-level list.
        self.json
            .as_object_mut()
            .expect("an object")
            .retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
        let mut text = serde_json::to_vec(&self.json).expect("json");
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 12 + 8 + text.len() + 8 + self.bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(self.bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&self.bin);
        out
    }
}

/// Triangles with normals and uvs (glTF's: v down the image).
#[derive(Default)]
struct Geometry {
    positions: Vec<f32>,
    normals: Vec<f32>,
    uvs: Vec<f32>,
    indices: Vec<u16>,
}

impl Geometry {
    /// A face: its corners counter-clockwise seen from outside, starting
    /// at the one uv (0, 1) maps to.
    fn face(&mut self, corners: [Vec3; 4], normal: Vec3) {
        let base = (self.positions.len() / 3) as u16;
        for (c, uv) in corners
            .iter()
            .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
        {
            self.positions.extend(c.to_array());
            self.normals.extend(normal.to_array());
            self.uvs.extend(uv);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i: u16| base + i));
    }

    /// An axis-aligned box from `lo` to `hi`, each face's uvs 0 to 1.
    fn cuboid(lo: Vec3, hi: Vec3) -> Geometry {
        let mut g = Geometry::default();
        for axis in 0..3 {
            for sign in [1.0f32, -1.0] {
                let mut n = Vec3::ZERO;
                n[axis] = sign;
                // Two tangents with u × v = n.
                let (u, v) = if axis == 1 {
                    (Vec3::X * sign, Vec3::NEG_Z)
                } else {
                    (Vec3::Y.cross(n), Vec3::Y)
                };
                let c = (lo + hi) * 0.5 + n * (hi - lo) * 0.5;
                let (hu, hv) = (
                    u * ((hi - lo) * u.abs()).length() * 0.5,
                    v * ((hi - lo) * v.abs()).length() * 0.5,
                );
                g.face([c - hu - hv, c + hu - hv, c + hu + hv, c - hu + hv], n);
            }
        }
        g
    }

    /// A `w` × `h` quad in the XY plane facing +Z, centred on the origin.
    fn quad(w: f32, h: f32) -> Geometry {
        let (x, y) = (w * 0.5, h * 0.5);
        let mut g = Geometry::default();
        g.face(
            [
                Vec3::new(-x, -y, 0.0),
                Vec3::new(x, -y, 0.0),
                Vec3::new(x, y, 0.0),
                Vec3::new(-x, y, 0.0),
            ],
            Vec3::Z,
        );
        g
    }
}

/// The 128 × 128 atlas of the `uv-transform` model (module docs).
fn atlas() -> RgbaImage {
    const N: u32 = 128;
    let cells = [[220, 40, 40], [40, 180, 60], [40, 80, 220], [230, 200, 40]];
    let mut pixels = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (cx, cy, lx, ly) = (x / 64, y / 64, x % 64, y % 64);
            let rgb = if lx < 3 || ly < 3 || lx > 60 || ly > 60 {
                [20, 20, 24]
            } else if lx < 22 && ly < 22 {
                [255, 255, 255]
            } else {
                cells[(cy * 2 + cx) as usize]
            };
            pixels.extend([rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    RgbaImage {
        width: N,
        height: N,
        pixels,
    }
}

/// A glTF material of `color` (linear rgb) and no texture.
fn plain(name: &str, color: [f32; 3]) -> Value {
    json!({
        "name": name,
        "pbrMetallicRoughness": {
            "baseColorFactor": [color[0], color[1], color[2], 1.0],
            "metallicFactor": 0.0, "roughnessFactor": 0.8,
        },
    })
}

fn uv_transform_glb() -> Vec<u8> {
    let mut g = Glb::new();
    g.uses("KHR_texture_transform", false);
    let tex = g.texture(&atlas());
    let quad = Geometry::quad(2.0, 2.0);
    let transforms = [
        (
            "tiled",
            json!({ "offset": [0.1, 0.0], "scale": [3.0, 2.0], "rotation": 0.35 }),
            -1.2,
        ),
        (
            "atlas",
            json!({ "offset": [0.5, 0.5], "scale": [0.5, 0.5] }),
            1.2,
        ),
    ];
    for (name, transform, x) in transforms {
        let material = g.push(
            "materials",
            json!({
                "name": name,
                "pbrMetallicRoughness": {
                    "baseColorTexture": {
                        "index": tex,
                        "extensions": { "KHR_texture_transform": transform },
                    },
                    "metallicFactor": 0.0, "roughnessFactor": 0.9,
                },
                // An untransformed slot beside the transformed one: the
                // cook carries the transform instead of baking it.
                "emissiveTexture": { "index": tex },
                "emissiveFactor": [0.0, 0.0, 0.0],
            }),
        );
        let prim = g.primitive(&quad, material);
        g.mesh_node(name, vec![prim], json!({ "translation": [x, 1.0, 0.0] }));
    }
    g.finish()
}

fn lights_glb() -> Vec<u8> {
    let mut g = Glb::new();
    g.uses("KHR_lights_punctual", false);
    let floor = g.push("materials", plain("floor", [0.5, 0.5, 0.5]));
    let block = g.push("materials", plain("block", [0.7, 0.7, 0.7]));
    let prims = vec![
        g.primitive(
            &Geometry::cuboid(Vec3::new(-6.0, -0.2, -4.0), Vec3::new(6.0, 0.0, 4.0)),
            floor,
        ),
        g.primitive(
            &Geometry::cuboid(Vec3::new(-0.4, 0.0, -0.4), Vec3::new(0.4, 0.8, 0.4)),
            block,
        ),
    ];
    g.mesh_node("floor", prims, json!({}));
    g.json["extensions"] = json!({ "KHR_lights_punctual": { "lights": [
        { "name": "warm", "type": "point", "color": [1.0, 0.55, 0.2], "intensity": 6.0 },
        { "name": "cool", "type": "spot", "color": [0.3, 0.6, 1.0], "intensity": 40.0, "range": 8.0,
          "spot": { "innerConeAngle": 0.25, "outerConeAngle": 0.45 } },
        { "name": "sun", "type": "directional", "color": [1.0, 1.0, 0.95], "intensity": 0.5 },
    ] } });
    let down = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let from_front = Quat::from_rotation_x(-1.0);
    let light = |i: usize| json!({ "KHR_lights_punctual": { "light": i } });
    g.node(json!({ "name": "warm", "translation": [-3.0, 1.2, 0.0], "extensions": light(0) }));
    g.node(json!({ "name": "cool", "translation": [3.0, 3.0, 0.0],
        "rotation": down.to_array(), "extensions": light(1) }));
    g.node(json!({ "name": "sun", "rotation": from_front.to_array(), "extensions": light(2) }));
    g.finish()
}

/// The instances of `gltf-instancing`.
const INSTANCES: usize = 7;

fn instancing_glb() -> Vec<u8> {
    let mut g = Glb::new();
    g.uses("EXT_mesh_gpu_instancing", true);
    let mat = g.push("materials", plain("crate", [0.65, 0.42, 0.22]));
    let prim = g.primitive(
        &Geometry::cuboid(Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.6, 0.3)),
        mat,
    );
    let (mut t, mut r, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..INSTANCES {
        let f = i as f32;
        t.extend([(f - 3.0) * 1.1, 0.0, 0.0]);
        r.extend(Quat::from_rotation_y(0.2 * f).to_array());
        s.extend([0.6 + 0.1 * f; 3]);
    }
    let attributes = json!({
        "TRANSLATION": g.floats(&t, "VEC3", 3, 0),
        "ROTATION": g.floats(&r, "VEC4", 4, 0),
        "SCALE": g.floats(&s, "VEC3", 3, 0),
    });
    g.mesh_node(
        "crates",
        vec![prim],
        json!({ "extensions": { "EXT_mesh_gpu_instancing": { "attributes": attributes } } }),
    );
    g.finish()
}

fn variants_glb() -> Vec<u8> {
    let mut g = Glb::new();
    g.uses("KHR_materials_variants", false);
    let body = g.push("materials", plain("body", [0.45, 0.45, 0.45]));
    let trim = g.push("materials", plain("trim", [0.3, 0.3, 0.3]));
    let red = g.push("materials", plain("red", [0.8, 0.05, 0.04]));
    let blue = g.push("materials", plain("blue", [0.05, 0.15, 0.8]));
    let gold = g.push("materials", plain("gold", [0.9, 0.65, 0.1]));
    g.json["extensions"] = json!({ "KHR_materials_variants": {
        "variants": [{ "name": "red" }, { "name": "blue" }],
    } });
    let mut body_prim = g.primitive(
        &Geometry::cuboid(Vec3::new(-0.8, 0.0, -0.5), Vec3::new(0.8, 0.6, 0.5)),
        body,
    );
    body_prim["extensions"] = json!({ "KHR_materials_variants": { "mappings": [
        { "material": red, "variants": [0] },
        { "material": blue, "variants": [1] },
    ] } });
    let mut trim_prim = g.primitive(
        &Geometry::cuboid(Vec3::new(-0.5, 0.6, -0.3), Vec3::new(0.5, 0.9, 0.3)),
        trim,
    );
    trim_prim["extensions"] = json!({ "KHR_materials_variants": { "mappings": [
        { "material": gold, "variants": [1] },
    ] } });
    g.mesh_node("sofa", vec![body_prim, trim_prim], json!({}));
    g.finish()
}

/// The project holding every glTF here as a model (`content/models/`
/// importing `assets/models/<name>.glb`), cooked once per process.
pub(super) fn cooked() -> Result<&'static PathBuf, String> {
    static ROOT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("og-tests-gltf-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |file: &str, bytes: &[u8]| {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(path, bytes).map_err(|e| format!("{file}: {e}"))
        };
        write(
            "og-project.json",
            concat!(r#"{"engine":""#, env!("CARGO_PKG_VERSION"), r#""}"#).as_bytes(),
        )?;
        write(
            "project.ts",
            b"import {defineProject} from '@origingame/engine/author';export default defineProject({name:'gltf',id:'gltf',entry:'src/main.ts'});",
        )?;
        write("src/main.ts", b"export default {};")?;
        for (name, bytes) in [
            ("uv-transform", uv_transform_glb()),
            ("lights", lights_glb()),
            ("instancing", instancing_glb()),
            ("variants", variants_glb()),
        ] {
            write(&format!("assets/models/{name}.glb"), &bytes)?;
            let import = format!(
                "import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/models/{name}.glb'}});"
            );
            write(&format!("content/models/{name}.ts"), import.as_bytes())?;
        }
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default())
            .map_err(|e| format!("cook: {e}"))?;
        if !report.ok() {
            return Err(format!("cook: {:?}", report.errors()));
        }
        Ok(root)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The cooked model `name` (`content/models/<name>.ts`).
pub(super) fn model(name: &str) -> Result<CookedModel, String> {
    let bundle = Bundle::open(&cooked()?.join("cooked")).map_err(|e| e.to_string())?;
    bundle
        .load_model(&format!("base/models/{name}"))
        .map_err(|e| e.to_string())
}

/// `model`'s textures, materials and meshes added to `scene` (none of its
/// instances): its parts, with each variant's materials.
pub(super) fn add_model(
    scene: &mut RenderScene,
    model: &CookedModel,
) -> Result<ModelParts, String> {
    let bundle = Bundle::open(&cooked()?.join("cooked")).map_err(|e| e.to_string())?;
    let textures: Vec<_> = model
        .textures
        .iter()
        .map(|t| bundle.load_texture(&t.id).and_then(|t| t.to_texture_data()))
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    Ok(model.add_to(scene, &textures))
}
