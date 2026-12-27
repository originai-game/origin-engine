//! Append the two eye joints to the source palette. All old clips and
//! their accessors stay in place, including animation on the mesh node.
use super::*;

fn skin(mut img: RgbaImage, marks: Marks) -> RgbaImage {
    // Replace the painted eye with skin sampled above and below its lids.
    for eye in [0, 4] {
        let [a, b, c, d] =
            std::array::from_fn(|i| DVec2::from(graft::uv(marks[eye + i].extend(0.))) * 768.);
        let centre = (c + d) * 0.5;
        let width = (a.x - centre.x).abs().max((b.x - centre.x).abs()) + 12.;
        let height = (d.y - c.y) * 0.5 + 12.;
        // A single dark liner texel stretched across the lid leaves a stripe
        // when blinking. Sample a band on the skin side of each margin.
        let source = img.clone();
        let sample = |x: i32, y: i32| {
            let mut sum = [0u32; 4];
            for k in -8..=8 {
                let p = source.get_pixel((x + k).clamp(0, 767) as u32, y.clamp(0, 767) as u32);
                for (v, c) in sum.iter_mut().zip(p.0) {
                    *v += u32::from(c);
                }
            }
            sum.map(|v| v as f64 / 17.)
        };
        for x in 0..768 {
            let dx = (x as f64 - centre.x) / width;
            if dx.abs() >= 1. {
                continue;
            }
            let dy = height * (1. - dx * dx).sqrt();
            let y0 = (centre.y - dy).clamp(0., 767.) as u32;
            let y1 = (centre.y + dy).clamp(0., 767.) as u32;
            let lo = sample(x as i32, y0 as i32 - 2);
            let hi = sample(x as i32, y1 as i32 + 2);
            for y in y0..y1 {
                let t = (y - y0) as f64 / (y1 - y0) as f64;
                let fold = 1. - 0.27 * (1. - dx * dx) * (-((t - 0.27) / 0.085).powi(2)).exp();
                img.put_pixel(
                    x,
                    y,
                    Rgba(std::array::from_fn(|i| {
                        let light = if i == 3 { 1. } else { fold };
                        ((lo[i] * (1. - t) + hi[i] * t) * light) as u8
                    })),
                );
            }
        }
    }
    img
}

fn material(
    out: &mut plain::Out,
    name: &str,
    front: &RgbaImage,
    iris: [u8; 3],
) -> Result<usize, String> {
    let mut extra = json!({});
    let mut pbr = json!({"metallicFactor":0,"roughnessFactor":0.65});
    let map = match name {
        "face" => {
            extra = json!({"subsurface":0.7});
            Some(front.clone())
        }
        "eyes" => {
            extra = json!({"irisRadius":0.165,"irisDepth":0.35});
            pbr["roughnessFactor"] = json!(0.235);
            Some(RgbaImage::from_fn(512, 512, |x, y| {
                let d = DVec2::new(x as f64 - 255.5, y as f64 - 255.5);
                let r = d.length() / 512.;
                let angle = d.y.atan2(d.x);
                let ray = (angle * 113. + r * 37.).sin() * 0.12 + (angle * 75.).sin() * 0.14;
                let rgb = if r < 0.045 {
                    [14, 10, 8]
                } else if r < graft::IRIS_RADIUS {
                    let k = (1. + ray) * (1. - ((r - 0.126) * 27.).max(0.));
                    iris.map(|v| (f64::from(v) * k) as u8)
                } else {
                    [180, 172, 164]
                };
                Rgba([rgb[0], rgb[1], rgb[2], 255])
            }))
        }
        "tongue" | "lining" => Some(RgbaImage::from_fn(128, 128, |x, y| {
            let u = x as f64 / 127.;
            let v = y as f64 / 127.;
            let (c, k) = if name == "tongue" {
                (
                    [191., 86., 85.],
                    (0.11 + 0.89 * u.powf(1.65))
                        * (0.55 + 0.45 * (v * std::f64::consts::PI).sin())
                        * (1. - 0.2 * (-((v - 0.5) / 0.028).powi(2)).exp()),
                )
            } else {
                (
                    [153., 56., 52.],
                    (0.47 + 0.53 * u.sqrt()) * (0.79 + 0.21 * ((v - 0.5) * 14.).cos()),
                )
            };
            let [r, g, b] = c.map(|x| (x * k) as u8);
            Rgba([r, g, b, 255])
        })),
        "upper" | "lower" => {
            // The lips shelter molars from direct light even when a scene
            // uses shadowless fill. Attenuate enamel along the dental arch.
            pbr["roughnessFactor"] = json!(0.74);
            let enamel = if name == "upper" {
                [197., 184., 167.]
            } else {
                [145., 128., 113.]
            };
            Some(RgbaImage::from_fn(128, 4, |x, _| {
                let depth = x as f64 / 127.;
                let shade = 0.15 + 0.85 * (-(depth / 0.46).powi(2)).exp();
                let [r, g, b] = enamel.map(|c| (c * shade) as u8);
                Rgba([r, g, b, 255])
            }))
        }
        _ => {
            pbr["baseColorFactor"] = match name {
                "gums" => json!([0.08, 0.017, 0.016, 1]),
                _ => json!([0.015, 0.009, 0.007, 1]),
            };
            None
        }
    };
    if let Some(img) = map {
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        let view = out.view(&png.into_inner());
        let image = append(
            out,
            "images",
            json!({"bufferView":view,"mimeType":"image/png"}),
        );
        pbr["baseColorTexture"] = json!({"index":append(out,"textures",json!({"source":image}))});
    }
    let mat = json!({"name":format!("face.{name}"),"pbrMetallicRoughness":pbr,"extras":{"ogMaterial":extra}});
    Ok(append(out, "materials", mat))
}

pub(super) fn assemble(
    src: &GltfSource,
    h: &Head,
    patch: &graft::Patch,
    front: RgbaImage,
    marks: Marks,
    iris: [u8; 3],
) -> Result<Vec<u8>, String> {
    let front = skin(front, marks);
    let mut doc = src.json.clone();
    let mut buffers = src.buffers.iter().map(|b| b.0.clone()).collect();
    let out = &mut plain::Out {
        json: &mut doc,
        buffers: &mut buffers,
        extra: vec![],
    };
    let node = src.doc.nodes().nth(h.node).ok_or("no head mesh")?;
    let (skin_id, mut inverse, mut joints) = if let Some(s) = node.skin() {
        let joints: Vec<_> = s.joints().map(|n| n.index()).collect();
        let inv = s
            .reader(|b| Some(&src.buffers[b.index()].0))
            .read_inverse_bind_matrices()
            .map_or_else(
                || vec![Mat4::IDENTITY; joints.len()],
                |r| r.map(|v| Mat4::from_cols_array_2d(&v)).collect(),
            );
        (s.index(), inv, joints)
    } else {
        let head = append(out, "nodes", json!({"name":"Head"}));
        child(out, h.node, head)?;
        (
            append(out, "skins", json!({})),
            vec![Mat4::IDENTITY],
            vec![head],
        )
    };
    let head = h.surface.bones[0] as usize;
    if inverse.len() != joints.len() {
        return Err("invalid inverse binds".into());
    }
    for (name, p) in ["LeftEye", "RightEye"].into_iter().zip(patch.eyes) {
        let c = (h.origin + p * h.scale).as_vec3();
        let local = inverse[head] * Mat4::from_translation(c);
        let eye = append(
            out,
            "nodes",
            json!({"name":name,"matrix":local.to_cols_array()}),
        );
        child(out, joints[head], eye)?;
        joints.push(eye);
        inverse.push(Mat4::from_translation(-c));
    }
    let inv: Vec<_> = inverse.iter().flat_map(|m| m.to_cols_array()).collect();
    let ib = out.accessor(&json!({"type":"MAT4"}), &inv, 16, 5126, false, None);
    out.json["skins"][skin_id]["inverseBindMatrices"] = json!(ib);
    out.json["skins"][skin_id]["joints"] = json!(joints);
    let src_mat = out.json["meshes"][h.mesh]["primitives"][h.primitive]["material"].clone();
    let mut primitives = vec![];
    for p in &patch.parts {
        let mat = if p.name == "outer" {
            src_mat.clone()
        } else {
            json!(material(out, p.name, &front, iris)?)
        };
        let mesh = &p.mesh;
        let mut vec3 = |v: &[[f32; 3]], pos: bool, offset: DVec3| {
            let data: Vec<_> = v
                .iter()
                .flat_map(|&a| {
                    let v = Vec3::from(a).as_dvec3();
                    (if pos { v * h.scale + offset } else { v })
                        .as_vec3()
                        .to_array()
                })
                .collect();
            out.accessor(&json!({"type":"VEC3"}), &data, 3, 5126, pos, None)
        };
        let position = vec3(&mesh.positions, true, h.origin);
        let normal = vec3(&mesh.normals, false, DVec3::ZERO);
        let targets:Vec<_>=p.expressions.iter().map(|e|json!({"POSITION":vec3(&e.positions,true,DVec3::ZERO),"NORMAL":vec3(&e.normals,false,DVec3::ZERO)})).collect();
        let uv = out.accessor(
            &json!({"type":"VEC2"}),
            mesh.uvs.as_flattened(),
            2,
            5126,
            false,
            None,
        );
        let joints = out.accessor(
            &json!({"type":"VEC4"}),
            &p.joints
                .as_flattened()
                .iter()
                .map(|&i| f32::from(i))
                .collect::<Vec<_>>(),
            4,
            5123,
            false,
            None,
        );
        let weights = out.accessor(
            &json!({"type":"VEC4"}),
            p.weights.as_flattened(),
            4,
            5126,
            false,
            None,
        );
        let indices = out.accessor(
            &json!({}),
            &mesh.indices.iter().map(|&i| i as f32).collect::<Vec<_>>(),
            1,
            5125,
            false,
            None,
        );
        primitives.push(json!({"material":mat,"indices":indices,"targets":targets,"attributes":{"POSITION":position,"NORMAL":normal,"TEXCOORD_0":uv,"JOINTS_0":joints,"WEIGHTS_0":weights}}));
    }
    let mesh = json!({"name":"HeadSurface","primitives":primitives,"weights":vec![0.;patch.names.len()],"extras":{"targetNames":patch.names}});
    let list = out.json["meshes"][h.mesh]["primitives"]
        .as_array_mut()
        .ok_or("no primitives")?;
    list.remove(h.primitive);
    let face_mesh = if list.is_empty() {
        out.json["meshes"][h.mesh] = mesh;
        out.json["nodes"][h.node]["skin"] = json!(skin_id);
        h.mesh
    } else {
        let id = append(out, "meshes", mesh);
        let face = append(
            out,
            "nodes",
            json!({"name":"Fitted","mesh":id,"skin":skin_id}),
        );
        child(out, h.node, face)?;
        id
    };
    // Blendshapes defaults to mesh zero. Keep every node and animation index intact.
    if face_mesh != 0 {
        out.json["meshes"]
            .as_array_mut()
            .ok_or("missing meshes")?
            .swap(0, face_mesh);
        for node in out.json["nodes"].as_array_mut().ok_or("missing nodes")? {
            match node["mesh"].as_u64() {
                Some(0) => node["mesh"] = json!(face_mesh),
                Some(i) if i == face_mesh as u64 => node["mesh"] = json!(0),
                _ => {}
            }
        }
    }
    out.extra_buffer();
    super::super::pack(doc, buffers)
}

fn child(out: &mut plain::Out, parent: usize, index: usize) -> Result<(), String> {
    out.json["nodes"][parent]
        .as_object_mut()
        .ok_or("missing joint")?
        .entry("children")
        .or_insert(json!([]))
        .as_array_mut()
        .ok_or("invalid children")?
        .push(json!(index));
    Ok(())
}
