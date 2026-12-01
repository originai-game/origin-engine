use super::*;

impl<'a> Shared<'a> {
    pub(super) fn proxy(&self, n: usize) -> Result<Arc<Proxy>, String> {
        self.proxies[n]
            .get_or_init(|| {
                self.build(n)
                    .map(Arc::new)
                    .map_err(|e| format!("hlod node {n}: {e}"))
            })
            .clone()
    }

    fn flat(&self, s: &'a Source) -> Result<Arc<Flat>, String> {
        let cell = self
            .flats
            .lock()
            .expect("no poisoning")
            .entry(s.rel.as_str())
            .or_default()
            .clone();
        cell.get_or_init(|| {
            flatten(s.gltf.as_ref().ok_or("not a model")?)
                .map(Arc::new)
                .map_err(|e| format!("{}: {e}", s.rel))
        })
        .clone()
    }

    fn image(&self, s: &'a Source, image: usize, srgb: bool) -> Result<Arc<Mips>, String> {
        let mut images = self.images.lock().expect("no poisoning");
        if let Some(m) = images.get(&(s.rel.as_str(), image, srgb)) {
            return Ok(m.clone());
        }
        let g = s.gltf.as_ref().ok_or("not a model")?;
        let bytes = g
            .images
            .get(image)
            .ok_or_else(|| format!("{}: image {image} is not in the model", s.rel))?;
        let img =
            bounded(texture::decode(bytes).map_err(|e| format!("{}: image {image}: {e}", s.rel))?);
        let mips = Arc::new(Mips::new(texels(img.width, img.height, &img.rgba, srgb)));
        images.insert((s.rel.as_str(), image, srgb), mips.clone());
        Ok(mips)
    }

    /// The error node `n` is built within.
    pub(super) fn budget(&self, n: usize) -> f32 {
        self.settings.error * (1u64 << self.nodes[n].level.min(40)) as f32
    }

    fn build(&self, n: usize) -> Result<Proxy, String> {
        let node = &self.nodes[n];
        let budget = self.budget(n);
        // What the proxy stands in for: its children's proxies and its own
        // members' models.
        let mut meshes: Vec<Mesh> = Vec::new();
        let mut surfaces: Vec<Surface> = Vec::new();
        let mut images: Vec<Arc<Mips>> = Vec::new();
        let mut inherited = 0.0f32;
        let mut source_triangles = 0;
        // The children's proxies, then the roots of the cells it is over,
        // each at its cell.
        let below: Vec<(Arc<Proxy>, Mat4)> = node
            .children
            .iter()
            .map(|&c| Ok((self.proxy(c)?, Mat4::IDENTITY)))
            .chain(node.cells.iter().map(|&c| {
                let cell = &self.cells[c];
                Ok((self.subs[cell.sub].proxy(cell.root)?, cell.matrix))
            }))
            .collect::<Result<_, String>>()?;
        for (p, placement) in &below {
            inherited = inherited.max(p.geometry);
            source_triangles += p.source_triangles;
            let at = images.len();
            images.push(Arc::new(Mips::new(texels(
                p.width, p.height, &p.base, true,
            ))));
            images.push(Arc::new(Mips::new(texels(
                p.width, p.height, &p.surface, false,
            ))));
            images.push(Arc::new(Mips::new(texels(
                p.width, p.height, &p.normal, false,
            ))));
            let emits = p.emissive_scale > 0.0;
            if emits {
                images.push(Arc::new(Mips::new(texels(
                    p.width,
                    p.height,
                    &p.emissive,
                    true,
                ))));
            }
            surfaces.push(Surface {
                metallic: 1.0,
                metallic_roughness_map: Some(at + 1),
                base_map: Some(at),
                normal_map: Some(at + 2),
                emissive: Vec3::splat(p.emissive_scale),
                emissive_map: emits.then_some(at + 3),
                ..Default::default()
            });
            let child = Mesh {
                positions: p.positions.clone(),
                normals: p.normals.clone(),
                tangents: p.tangents.clone(),
                uvs: p.uvs.clone(),
                indices: p.indices.clone(),
                material: surfaces.len() - 1,
                ..Default::default()
            };
            meshes.push(if *placement == Mat4::IDENTITY {
                child
            } else {
                placed(&child, *placement)
            });
        }
        let own = node.first + node.count - node.own..node.first + node.count;
        let mut image_at: BTreeMap<(&str, usize, bool), usize> = BTreeMap::new();
        for m in &self.members[own] {
            let flat = self.flat(m.source)?;
            source_triangles += flat.triangles;
            let base = surfaces.len();
            for s in &flat.surfaces {
                let mut map = |image: Option<usize>, srgb: bool| -> Result<Option<usize>, String> {
                    let Some(image) = image else { return Ok(None) };
                    let key = (m.source.rel.as_str(), image, srgb);
                    if let Some(&at) = image_at.get(&key) {
                        return Ok(Some(at));
                    }
                    images.push(self.image(m.source, image, srgb)?);
                    image_at.insert(key, images.len() - 1);
                    Ok(Some(images.len() - 1))
                };
                surfaces.push(Surface {
                    base_map: map(s.base_map, true)?,
                    metallic_roughness_map: map(s.metallic_roughness_map, false)?,
                    emissive_map: map(s.emissive_map, true)?,
                    normal_map: map(s.normal_map, false)?,
                    ..s.clone()
                });
            }
            for fm in &flat.meshes {
                meshes.push(Mesh {
                    material: base + fm.material,
                    ..placed(fm, m.matrix)
                });
            }
        }

        // One mesh, welded by position: the proxy is charted and painted
        // anew, so no seam of its sources' uvs or normals is kept.
        let mut pos: Vec<[f32; 3]> = Vec::new();
        let mut all: Vec<u32> = Vec::new();
        for m in &meshes {
            let base = pos.len() as u32;
            pos.extend(m.positions.iter().map(|p| p.to_array()));
            all.extend(
                m.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .filter(|t| t.iter().all(|&i| m.positions[i as usize].is_finite()))
                    .flat_map(|t| t.map(|i| i + base)),
            );
        }
        if all.is_empty() {
            return Err("its members have no triangles".into());
        }
        let (count, remap) = meshopt::generate_vertex_remap(&pos, Some(&all));
        let mut welded = vec![[0.0f32; 3]; count];
        for (old, &new) in remap.iter().enumerate() {
            if new != u32::MAX {
                welded[new as usize] = pos[old];
            }
        }
        let full: Vec<u32> = all
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| remap[i as usize]))
            .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            .flatten()
            .collect();
        if full.is_empty() {
            return Err("its members' triangles are all degenerate".into());
        }
        drop((pos, all));

        // Simplified within what is left of the budget after the children's.
        let within = (budget - inherited).max(budget * 0.25);
        // First without the parts lying flush on a larger one (a window's
        // frame on its wall, a door, a sign), within half of it: no edge
        // collapse removes a part, and each would be charted on its own.
        // What they showed is painted on the surface behind them.
        let outer = without_flush(&welded, &full, within * 0.5);

        // The simplifier's limit is its own measure (a part it prunes as
        // smaller than the limit can stand farther off what is left than
        // that), so the result is measured and the limit lowered until the
        // proxy stands within the node's error. Members all smaller than
        // the limit would be pruned to nothing, a hole where they stood:
        // lowered for that too, and past the last try they are kept as
        // they are (few triangles, or they would not be so small).
        let (simplified, measured) = {
            let adapter = meshopt::VertexDataAdapter::new(bytemuck::cast_slice(&welded), 12, 0)
                .map_err(|e| e.to_string())?;
            let options = meshopt::SimplifyOptions::ErrorAbsolute | meshopt::SimplifyOptions::Prune;
            let mut limit = within;
            let mut best: Option<(Vec<u32>, f32)> = None;
            for _ in 0..8 {
                let s = meshopt::simplify(&outer, &adapter, 0, limit, options, None);
                limit *= 0.6;
                if s.len() < 3 {
                    continue;
                }
                let e = removed_error(&welded, &full, &s);
                let fits = e <= within;
                if fits || best.as_ref().is_none_or(|b| e < b.1) {
                    best = Some((s, e));
                }
                if fits {
                    break;
                }
            }
            let (mut s, mut e) =
                best.unwrap_or_else(|| (outer.clone(), removed_error(&welded, &full, &outer)));
            if s.len() / 3 > MAX_TRIANGLES {
                let sloppy = meshopt::simplify_sloppy(&s, &adapter, MAX_TRIANGLES * 3, 1.0, None);
                if sloppy.len() >= 3 {
                    e = removed_error(&welded, &full, &sloppy);
                    s = sloppy;
                }
            }
            (s, e)
        };
        let geometry = inherited + measured;

        // The kept vertices, with normals split at creases.
        let (positions, normals, indices) = creased(&welded, &simplified);
        drop((welded, full, outer, simplified));

        // Charted at one texel per error, coarser when the page would pass
        // the largest side.
        let cap = self.settings.texels;
        let unwrap_mesh = og_bake::UnwrapMesh {
            positions: positions.iter().map(|p| p.to_array()).collect(),
            normals: normals.iter().map(|n| n.to_array()).collect(),
            indices: indices.clone(),
        };
        let mut density = 1.0 / budget;
        let mut atlas = None;
        for _ in 0..8 {
            let a = og_bake::unwrap(
                std::slice::from_ref(&unwrap_mesh),
                &og_bake::PackSettings {
                    texels_per_unit: density,
                    max_size: cap,
                    padding: 2,
                    ..Default::default()
                },
            )
            .map_err(|e| format!("charting: {e}"))?;
            if a.pages <= 1 && a.width <= cap && a.height <= cap {
                atlas = Some(a);
                break;
            }
            let over = if a.pages > 1 {
                (a.pages as f32).sqrt()
            } else {
                a.width.max(a.height) as f32 / cap as f32
            };
            density /= over.max(1.0) * 1.1;
        }
        let atlas = atlas.ok_or_else(|| {
            format!("its charts do not fit a {cap} texel page at any density tried")
        })?;
        let texel = 1.0 / density;
        let charted = &atlas.meshes[0];
        let (width, height) = (
            atlas.width.max(1).next_multiple_of(4),
            atlas.height.max(1).next_multiple_of(4),
        );
        // Given MikkTSpace tangents on the page, the frame its normal page
        // is drawn in and the renderer reads it in (the model cook keeps
        // them).
        let size = Vec2::new(width as f32, height as f32);
        let mut corners: Vec<model::FVertex> = charted
            .indices
            .iter()
            .map(|&i| {
                let v = &charted.vertices[i as usize];
                model::FVertex {
                    p: positions[v.xref as usize].to_array(),
                    n: normals[v.xref as usize].to_array(),
                    uv: (Vec2::from(v.uv) / size).to_array(),
                    c: [1.0; 4],
                    t: [0.0; 4],
                    key: [0; 2],
                }
            })
            .collect();
        if !mikktspace::generate_tangents(&mut model::Tangents { v: &mut corners }) {
            return Err("its page has no MikkTSpace tangent frame".into());
        }
        let flat: Vec<u32> = (0..corners.len() as u32).collect();
        let (vertices, indices) = model::weld(&corners, &flat, &mut flat.clone());
        let positions: Vec<Vec3> = vertices.iter().map(|v| Vec3::from(v.p)).collect();
        let normals: Vec<Vec3> = vertices.iter().map(|v| Vec3::from(v.n)).collect();
        let tangents: Vec<Vec4> = vertices.iter().map(|v| Vec4::from(v.t)).collect();
        let uvs: Vec<Vec2> = vertices.iter().map(|v| Vec2::from(v.uv)).collect();
        let page_uvs: Vec<Vec2> = uvs.iter().map(|&uv| uv * size).collect();

        // Painted from what it stands in for.
        let refs: Vec<&Mips> = images.iter().map(Arc::as_ref).collect();
        let pages = transfer(
            Detailed {
                meshes: &meshes,
                surfaces: &surfaces,
                images: &refs,
            },
            Target {
                positions: &positions,
                normals: &normals,
                tangents: &tangents,
                uvs: &page_uvs,
                indices: &indices,
            },
            &TransferSettings {
                width,
                height,
                reach: measured.max(texel * 0.5) * 1.25 + 1e-3,
                samples: SAMPLES,
                texel,
            },
        );
        let emissive_scale = if node.emissive {
            pages
                .emissive
                .iter()
                .flat_map(|t| &t[..3])
                .fold(0.0f32, |a, &b| a.max(b))
        } else {
            0.0
        };
        let scale = 1.0 / emissive_scale.max(1e-6);
        Ok(Proxy {
            uvs,
            positions,
            normals,
            tangents,
            indices,
            width,
            height,
            base: pages
                .base
                .iter()
                .flat_map(|t| {
                    [
                        byte(linear_to_srgb(t[0])),
                        byte(linear_to_srgb(t[1])),
                        byte(linear_to_srgb(t[2])),
                        255,
                    ]
                })
                .collect(),
            surface: pages
                .surface
                .iter()
                .flat_map(|t| [255, byte(t[0]), byte(t[1]), 255])
                .collect(),
            normal: pages
                .normal
                .iter()
                .flat_map(|t| [byte(t[0]), byte(t[1]), byte(t[2]), 255])
                .collect(),
            emissive: pages
                .emissive
                .iter()
                .flat_map(|t| {
                    [
                        byte(linear_to_srgb(t[0] * scale)),
                        byte(linear_to_srgb(t[1] * scale)),
                        byte(linear_to_srgb(t[2] * scale)),
                        255,
                    ]
                })
                .collect(),
            emissive_scale,
            geometry,
            texel,
            source_triangles,
        })
    }

    /// Node `n`'s proxy as a glTF binary: one mesh about the node's centre,
    /// one material over its pages.
    pub(super) fn glb(&self, n: usize, p: &Proxy) -> Result<Vec<u8>, String> {
        let center = self.nodes[n].center;
        let local: Vec<[f32; 3]> = p
            .positions
            .iter()
            .map(|&v| (v - center).to_array())
            .collect();
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &local {
            lo = lo.min(Vec3::from(*v));
            hi = hi.max(Vec3::from(*v));
        }
        let normals: Vec<[f32; 3]> = p.normals.iter().map(|n| n.to_array()).collect();
        let tangents: Vec<[f32; 4]> = p.tangents.iter().map(|t| t.to_array()).collect();
        let uvs: Vec<[f32; 2]> = p.uvs.iter().map(|u| u.to_array()).collect();
        let mut bin = Bin::default();
        let count = local.len();
        let position = bin.add(
            bytemuck::cast_slice(&local),
            Some(34962),
            serde_json::json!({
                "componentType": 5126, "count": count, "type": "VEC3",
                "min": lo.to_array(), "max": hi.to_array()
            }),
        );
        let normal = bin.add(
            bytemuck::cast_slice(&normals),
            Some(34962),
            serde_json::json!({ "componentType": 5126, "count": count, "type": "VEC3" }),
        );
        let tangent = bin.add(
            bytemuck::cast_slice(&tangents),
            Some(34962),
            serde_json::json!({ "componentType": 5126, "count": count, "type": "VEC4" }),
        );
        let uv = bin.add(
            bytemuck::cast_slice(&uvs),
            Some(34962),
            serde_json::json!({ "componentType": 5126, "count": count, "type": "VEC2" }),
        );
        let index = bin.add(
            bytemuck::cast_slice(&p.indices),
            Some(34963),
            serde_json::json!({ "componentType": 5125, "count": p.indices.len(), "type": "SCALAR" }),
        );
        let mut images = Vec::new();
        let mut png = |rgba: &[u8]| -> Result<(), String> {
            use image::ImageEncoder;
            let mut out = Vec::new();
            image::codecs::png::PngEncoder::new(&mut out)
                .write_image(rgba, p.width, p.height, image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("its page: {e}"))?;
            let view = bin.view(&out);
            images.push(serde_json::json!({ "bufferView": view, "mimeType": "image/png" }));
            Ok(())
        };
        png(&p.base)?;
        png(&p.surface)?;
        png(&p.normal)?;
        let mut material = serde_json::json!({
            "name": "hlod",
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 },
                "metallicRoughnessTexture": { "index": 1 }
            },
            "normalTexture": { "index": 2 }
        });
        let mut json = serde_json::json!({
            "asset": { "version": "2.0", "generator": "og-cook hlod" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": "hlod", "mesh": 0, "translation": center.to_array() }],
            "meshes": [{ "primitives": [{
                "attributes": {
                    "POSITION": position, "NORMAL": normal, "TANGENT": tangent, "TEXCOORD_0": uv
                },
                "indices": index,
                "material": 0
            }] }],
        });
        if self.nodes[n].emissive {
            png(&p.emissive)?;
            material["emissiveTexture"] = serde_json::json!({ "index": 3 });
            material["emissiveFactor"] = serde_json::json!([1.0, 1.0, 1.0]);
            material["extensions"] = serde_json::json!({
                "KHR_materials_emissive_strength": { "emissiveStrength": p.emissive_scale }
            });
            json["extensionsUsed"] = serde_json::json!(["KHR_materials_emissive_strength"]);
        }
        json["textures"] = (0..images.len())
            .map(|i| serde_json::json!({ "source": i }))
            .collect::<Vec<_>>()
            .into();
        json["images"] = images.into();
        json["materials"] = serde_json::json!([material]);
        bin.finish(json)
    }
}
