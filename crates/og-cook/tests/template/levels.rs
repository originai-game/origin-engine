//! What a simplified level shows of the surface it stands for.

use super::*;
use glam::{Vec2, Vec3};
use og_cook::runtime::{CookedModel, CookedPrimitive};
use og_render_data::PhysicalExtensions;

/// How a level is shaded against LOD 0: of its area that still faces the way
/// LOD 0 shows there (within 60 degrees: past that the shape is what
/// changed), the shares whose shading normal (the vertices', with the
/// level's normal map over it) is more than each of `angles` (degrees) off.
pub(super) fn shading_off<const N: usize>(
    bundle: &Bundle,
    model: &CookedModel,
    p: &CookedPrimitive,
    lod: usize,
    angles: [f32; N],
) -> [f32; N] {
    let maps = |level: usize| {
        let material = &model.materials[p.lods[level].material.unwrap_or(p.material)];
        material.normal_texture.map(|t| {
            let map = bundle.load_texture(&model.textures[t].id).unwrap();
            (map.to_texture_data().unwrap(), material.normal_scale)
        })
    };
    let (near, far) = (maps(0), maps(lod));
    let shown = |map: &Option<(og_render_data::TextureData, f32)>, t: [u32; 3], w: Vec3| {
        let v = t.map(|i| p.vertices[i as usize]);
        let mix = |f: &dyn Fn(usize) -> Vec3| f(0) * w.x + f(1) * w.y + f(2) * w.z;
        let n = mix(&|k| Vec3::from(v[k].normal)).normalize_or_zero();
        let Some((map, scale)) = map else { return n };
        if p.vertices[0].tangent == [0.0; 4] {
            return n;
        }
        let uv = mix(&|k| Vec2::from(v[k].uv).extend(0.0));
        let at = |x: f32, side: u32| ((x.rem_euclid(1.0) * side as f32) as u32).min(side - 1);
        let texel = 4 * (at(uv.y, map.height) * map.width + at(uv.x, map.width)) as usize;
        let c = |k: usize| f32::from(map.rgba[texel + k]) / 127.5 - 1.0;
        let tangent = mix(&|k| Vec3::from_slice(&v[k].tangent[..3]));
        let x = (tangent - n * n.dot(tangent)).normalize_or_zero();
        let y = n.cross(x) * v[0].tangent[3];
        (x * c(0) * scale + y * c(1) * scale + n * c(2)).normalize_or_zero()
    };
    let triangles = |level: usize| {
        let l = p.lods[level];
        p.indices[l.first..l.first + l.count].as_chunks::<3>().0
    };
    let corners = |t: &[u32; 3]| t.map(|i| Vec3::from(p.vertices[i as usize].position));
    let full = triangles(0);
    let surface = og_bake::bvh::Bvh::new(full.iter().map(corners).collect());
    let reach = p.lods[lod].error * 1.25 + 1e-3;
    let (mut off, mut area) = ([0.0; N], 0.0);
    for t in triangles(lod) {
        let [a, b, c] = corners(t);
        let cross = (b - a).cross(c - a);
        let Some(face) = cross.try_normalize() else {
            continue;
        };
        for w in [
            Vec3::splat(1.0 / 3.0),
            Vec3::new(0.8, 0.1, 0.1),
            Vec3::new(0.1, 0.8, 0.1),
            Vec3::new(0.1, 0.1, 0.8),
        ] {
            let at = a * w.x + b * w.y + c * w.z;
            let Some(hit) = surface.closest(at + face * reach, -face, reach * 2.0) else {
                continue;
            };
            if hit.back {
                continue;
            }
            let w0 = Vec3::new(1.0 - hit.u - hit.v, hit.u, hit.v);
            let near = shown(&near, full[hit.triangle as usize], w0);
            if face.dot(near) < 0.5 {
                continue;
            }
            let turn = shown(&far, *t, w).dot(near).clamp(-1.0, 1.0).acos();
            area += cross.length();
            for (off, angle) in off.iter_mut().zip(angles) {
                if turn.to_degrees() > angle {
                    *off += cross.length();
                }
            }
        }
    }
    off.map(|o| o / area.max(f32::MIN_POSITIVE))
}

/// A wall of blocks with eased edges, as masonry lays them: flat faces, each
/// shading round to its neighbours across a narrow bevel. With `charts` each
/// face has its own place in the texture, so none shares a vertex.
fn wall(root: &Path, charts: bool) {
    let (mut points, mut normals, mut faces) = (vec![], vec![], vec![]);
    for block in 0..96 {
        let (column, row) = (block % 12, block / 12);
        // No two stand out alike, so no two faces are one plane.
        let out = 0.02 * ((block * 7) % 11) as f32 / 10.0;
        let centre = Vec3::new(column as f32 * 0.62, row as f32 * 0.32, out);
        let half = Vec3::new(0.3, 0.15, 0.2);
        let first = points.len();
        // Each corner once per axis: on that axis's face, in from the others.
        for corner in 0..8 {
            for axis in 0..3 {
                let s =
                    Vec3::from([0, 1, 2].map(|a| if corner >> a & 1 == 0 { -1.0 } else { 1.0 }));
                let mut at = half - 0.02;
                at[axis] = half[axis];
                let mut n = Vec3::ZERO;
                n[axis] = s[axis];
                points.push(centre + at * s);
                normals.push(n);
            }
        }
        let v = |corner: usize, axis: usize| first + corner * 3 + axis;
        let mut face = |mut q: Vec<usize>| {
            let [a, b, c] = [q[0], q[1], q[2]].map(|i| points[i]);
            if (b - a).cross(c - a).dot(a + b + c - centre * 3.0) < 0.0 {
                q.reverse();
            }
            faces.push(q);
        };
        for axis in 0..3 {
            let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in [0, 1 << axis] {
                face(
                    [0, 1 << b, 1 << b | 1 << c, 1 << c]
                        .map(|k| v(side | k, axis))
                        .to_vec(),
                );
            }
            // The bevels along `axis`, between the faces of the other two.
            for k in [0, 1 << b, 1 << c, 1 << b | 1 << c] {
                let end = k | 1 << axis;
                face(vec![v(k, b), v(end, b), v(end, c), v(k, c)]);
            }
        }
        for corner in 0..8 {
            face([0, 1, 2].map(|axis| v(corner, axis)).to_vec());
        }
    }
    let mut places = vec![Vec2::ZERO; points.len()];
    if charts {
        let (p, n) = (std::mem::take(&mut points), std::mem::take(&mut normals));
        places.clear();
        for (chart, q) in faces.iter_mut().enumerate() {
            for (i, at) in q
                .iter_mut()
                .zip([[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5]])
            {
                points.push(p[*i]);
                normals.push(n[*i]);
                places.push(Vec2::new(chart as f32, 0.0) + Vec2::from(at));
                *i = points.len() - 1;
            }
        }
    }
    let indices: Vec<u32> = faces
        .iter()
        .flat_map(|q| (2..q.len()).flat_map(|k| [q[0], q[k - 1], q[k]]))
        .map(|i| i as u32)
        .collect();
    let (lo, hi) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    let count = points.len();
    let mut bytes: Vec<u8> = vec![];
    let mut views = vec![];
    let streams: [&[u8]; 4] = [
        bytemuck::cast_slice(&indices),
        bytemuck::cast_slice(&points),
        bytemuck::cast_slice(&normals),
        bytemuck::cast_slice(&places),
    ];
    for s in streams {
        views.push(
            serde_json::json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": s.len()}),
        );
        bytes.extend(s);
    }
    let mut attributes = serde_json::json!({"POSITION": 1, "NORMAL": 2});
    if charts {
        attributes["TEXCOORD_0"] = 3.into();
    }
    let gltf = serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"uri": "wall.bin", "byteLength": bytes.len()}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5125, "type": "SCALAR", "count": indices.len()},
            {"bufferView": 1, "componentType": 5126, "type": "VEC3", "count": count,
                "min": lo.to_array(), "max": hi.to_array()},
            {"bufferView": 2, "componentType": 5126, "type": "VEC3", "count": count},
            {"bufferView": 3, "componentType": 5126, "type": "VEC2", "count": count},
        ],
        "materials": [{}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": 0, "material": 0}]}],
        "nodes": [{"mesh": 0}], "scenes": [{"nodes": [0]}], "scene": 0,
    });
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("assets/wall.bin"), bytes).unwrap();
    std::fs::write(root.join("assets/wall.gltf"), gltf.to_string()).unwrap();
}

/// The full mesh of a model clusters do not draw leaves out the vertices of
/// its coarser levels, and draws and collides as before.
fn full_mesh_holds_what_draws_from_it(model: &mut CookedModel) {
    let whole = model.full_mesh(0);
    assert_eq!(whole.vertices, model.primitives[0].vertices);
    let physical = model.materials[0].physical;
    model.materials[0].physical.present |= PhysicalExtensions::<usize>::IOR;
    model.materials[0].physical.ior = 1.45;
    let lone = model.full_mesh(0);
    model.materials[0].physical = physical;
    assert_eq!(lone.indices, whole.indices);
    assert_eq!(lone.vertices, whole.vertices[..lone.vertices.len()]);
    let used: std::collections::BTreeSet<_> = whole.indices.iter().collect();
    assert_eq!(lone.vertices.len(), used.len());
    assert!(lone.vertices.len() < whole.vertices.len());
}

/// Simplifying a wall of eased blocks takes the bevels away; the faces left
/// must not keep the normals that turned round them, nor stand in the way
/// of it for the seams of the charts they are drawn from.
#[test]
fn a_walls_levels_shade_the_way_the_full_mesh_does() {
    for charts in [false, true] {
        let root = crate::temp::TempDir::new("wall-levels");
        crate::init_project(&root);
        wall(&root, charts);
        crate::declare_import(&root, "wall", "model", "assets/wall.gltf");
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let mut model = bundle.load_model("base/wall").unwrap();
        full_mesh_holds_what_draws_from_it(&mut model);
        let wall = &model.primitives[0];
        assert!(wall.lods.len() > 2, "{} levels", wall.lods.len());
        for lod in 1..wall.lods.len() {
            let [off] = shading_off(&bundle, &model, wall, lod, [60.0]);
            assert!(
                off < 0.1,
                "charts {charts}, level {lod}: {off} of the area is shaded over 60 degrees off"
            );
        }
    }
}

/// A broad leaf told of no thickness lets its veins through as it does the
/// rest of it, and seen against the light is one flat colour.
#[test]
fn a_broad_leafs_veins_let_less_light_through() {
    let root = crate::temp::TempDir::new("leaf-veins");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/tree.ts"),
        "import {file} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{items:[
            {name:'tree',input:{kind:'plant',desc:{levels:1,variants:1,leaves:{count:6}}}}]}});",
    )
    .unwrap();
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let model = bundle.load_model("base/tree").unwrap();
    let leaf = model.materials.iter().find(|m| m.leaf()).expect("a leaf");
    assert!(leaf.surface.leaf_depth);
    let map = leaf.metallic_roughness_texture.expect("its thickness");
    let map = bundle.load_texture(&model.textures[map].id).unwrap();
    let texels = map.to_texture_data().unwrap().rgba;
    let depth = || texels.as_chunks::<4>().0.iter().map(|t| t[0]);
    assert!(depth().max() > depth().min().map(|d| 4 * d.max(10)));
}

/// A plant with days of its own for its flowers carries them apart from its
/// leaves. Ways this could fail: both stand where no day is told, its crown
/// shades twice for being filled twice, its petals fall as leaves do, or a
/// far level or the card has none.
#[test]
fn a_plant_that_flowers_before_its_leaves_carries_both() {
    let root = crate::temp::TempDir::new("blossom");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    let tree = |bloom: u32| {
        format!(
            "{{name:'tree{bloom}',input:{{kind:'plant',desc:{{variants:1,leaves:{{season:1,seasonShift:-4,litter:0.5}},flowers:{{count:4,cluster:3,stalk:0.03,size:0.02,bloom:{bloom},early:12}}}}}}}}"
        )
    };
    for bloom in [0, 14] {
        std::fs::write(
            root.join(format!("content/tree{bloom}.ts")),
            format!(
                "import {{file}} from '@origingame/engine/author';export default file.model({{kind:'geometry',desc:{{items:[{}]}}}});",
                tree(bloom)
            ),
        )
        .unwrap();
    }
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let [plain, blooms] = [0, 14].map(|b| bundle.load_model(&format!("base/tree{b}")).unwrap());
    let parts = |m: &og_bundle::runtime::CookedModel| -> Vec<_> {
        (0..m.primitives.len())
            .filter_map(|i| m.mesh_foliage(i).filter(|f| f.leaves))
            .collect()
    };
    assert!(
        parts(&plain)
            .iter()
            .all(|f| f.season.bloom == 0.0 && !f.season.after_flowers)
    );
    let parts = parts(&blooms);
    let flowers = parts
        .iter()
        .find(|f| f.season.bloom > 0.0)
        .expect("its flowers");
    let leaves = parts
        .iter()
        .find(|f| f.season.bloom == 0.0)
        .expect("its leaves");
    assert!(leaves.season.absent(None) && !flowers.season.absent(None));
    let s = &flowers.season;
    assert_eq!((s.bloom, s.shift, s.litter.amount), (14.0, -16.0, 0.5));
    assert!((s.litter.size[0] - 0.02).abs() < 1e-6, "{:?}", s.litter);
    // One crown, filled as its leaves fill it.
    assert_eq!(flowers.extinction, leaves.extinction);
    assert_eq!(flowers.crown, leaves.crown);
}
