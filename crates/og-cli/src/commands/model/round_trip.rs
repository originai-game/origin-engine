//! `og inspect model <source> --round-trip <export.glb>` measures the
//! file on disk, not another export. Digests identify the two entry files,
//! not their paths or transitive dependencies. Part matching is by name:
//! a rename or merge can remove a name without removing its geometry.

use std::collections::BTreeMap;
use std::path::Path;

use og_shape_tools::{Import, Scene};
use serde_json::{Value, json};

use super::source::{Local, Source, extension, file_bytes, load_uvs, mesh_bytes};
use super::{Failure, Files, Input, measure, preview};

fn digest(bytes: &[u8]) -> String {
    format!("fnv1a64:{:016x}", og_core::hash::hash_bytes(bytes))
}

pub(super) fn read(path: &Path, import: &Import, uvs: bool) -> Result<(Source, String), Failure> {
    let bytes = Local.read(path)?;
    let id = digest(&bytes);
    let source = if extension(path) == "ts" {
        // The cook reads a checked project declaration, not standalone text.
        load_uvs(&Local, &Input::Path(path.into()), import, uvs)?
    } else {
        file_bytes(&Local, path, bytes, import, uvs)?
    };
    Ok((source, id))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    digest: String,
    bounds_metres: Value,
    triangles: usize,
    vertices: usize,
    part_count: usize,
    parts_with_uvs: usize,
    parts: BTreeMap<String, Value>,
}

fn summary(scene: &Scene, file_digest: String) -> Summary {
    let (lo, hi, triangles, vertices) = measure::geometry(scene);
    // (x,y,z) -> (x,z,-y): reversing the third axis swaps its extrema.
    let min = [lo[0], lo[2], -hi[1]].map(|v| v * 0.001);
    let max = [hi[0], hi[2], -lo[1]].map(|v| v * 0.001);
    let parts: BTreeMap<_, _> = scene
        .parts
        .iter()
        .map(|p| {
            let m = &p.material;
            let maps = m
                .maps()
                .into_iter()
                .map(|(kind, texture)| (kind, digest(&texture.bytes)))
                .collect::<BTreeMap<_, _>>();
            (
                p.name.clone(),
                json!({
                    "triangles": p.solid.triangles.len(),
                    "vertices": p.solid.positions.len(),
                    "uvs": p.solid.uvs.is_some(),
                    "material": m.name,
                    "colourSrgb": measure::colour(m),
                    "metalness": m.metalness,
                    "roughness": m.roughness.unwrap_or(1.0),
                    "maps": maps,
                }),
            )
        })
        .collect();
    Summary {
        digest: file_digest,
        bounds_metres: json!({"min": min, "max": max}),
        triangles,
        vertices,
        part_count: scene.parts.len(),
        parts_with_uvs: scene.parts.iter().filter(|p| p.solid.uvs.is_some()).count(),
        parts,
    }
}

pub(super) fn compare(scene: &Scene, source_digest: String, path: &Path) -> Result<Value, Failure> {
    let bytes = Local.read(path)?;
    // The general importer also accepts glTF JSON and OBJ regardless of extension.
    if !bytes.starts_with(b"glTF") {
        return Err(Failure::Failed(format!(
            "{}: expected a binary GLB",
            path.display()
        )));
    }
    let output_digest = digest(&bytes);
    let mut mesh = mesh_bytes(&Local, path, bytes, &Import::default())?;
    let skipped = std::mem::take(&mut mesh.imported.skipped);
    let output = preview::with_scene(&Source::Mesh(mesh), None, &[], |scene| {
        Ok(summary(scene, output_digest))
    })?;
    let source = summary(scene, source_digest);
    let before = &source.parts;
    let after = &output.parts;
    let removed: Vec<_> = before.keys().filter(|k| !after.contains_key(*k)).collect();
    let added: Vec<_> = after.keys().filter(|k| !before.contains_key(*k)).collect();
    let changed: Vec<_> = before
        .iter()
        .filter_map(|(name, part)| (after.get(name)? != part).then_some(name))
        .collect();
    let evidence = crate::commands::evidence::receipt(
        "test",
        "inspect.model.roundTrip",
        (&source.digest, &output.digest),
        (&source, &output, &skipped),
        if skipped.is_empty() {
            "complete"
        } else {
            "partial"
        },
    );
    Ok(json!({
        "evidence":evidence,
        "source": source, "output": output,
        "missingPartNames": removed, "addedPartNames": added,
        "changedPartSummaries": changed, "skippedOnImport": skipped,
    }))
}
