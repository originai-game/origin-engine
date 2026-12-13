//! `og export model <mesh> -o <out>`: write the mesh's placed parts in
//! the output file's format, keeping skins, morphs and their clips in GLB.

use std::path::Path;

use og_interop::gltf::write::glb;
use og_interop::gltf::write::plain::PlainGlb;
use og_interop::gltf::write::plain::glb_plain;
use og_interop::obj::write::obj;
use og_shape::mesh::Solid;
use og_shape_tools::Material;

use super::report::{object, string};
use super::source::{Local, Mesh, extension, load_mesh, scene};
use super::{Failure, Files, failed};
use crate::action::ProjectCtx;
use crate::commands::export::ExportModelReq;

fn bad_extension(out: &Path) -> Failure {
    Failure::Usage(format!(
        "{}: name the output .glb or .obj; for other formats, convert the GLB in an external tool",
        out.display()
    ))
}

/// Encode placed parts with the original mesh's materials.
pub(super) fn encode_parts(
    mesh: &Mesh,
    parts: &[(String, Solid)],
    out: &Path,
) -> Result<Vec<u8>, Failure> {
    let mut s = scene(&mesh.name, parts);
    for (part, p) in s.parts.iter_mut().zip(&mesh.imported.parts) {
        part.material = p.material.clone();
        part.clips = &p.clips;
    }
    encode_scene(&s, out)
}

pub(super) fn encode_scene(s: &og_shape_tools::Scene, out: &Path) -> Result<Vec<u8>, Failure> {
    match extension(out).as_str() {
        "glb" => glb(s).map_err(failed),
        "obj" => obj(s).map(String::into_bytes).map_err(failed),
        _ => Err(bad_extension(out)),
    }
}

/// Write a mesh and report the path, format, size and losses.
pub fn export(files: &dyn Files, mesh: &Mesh, out: &Path) -> Result<String, Failure> {
    let bytes = encode_parts(mesh, &mesh.placed()?, out)?;
    files.write(out, &bytes)?;
    let mut lost = Vec::new();
    if extension(out) != "glb" {
        for p in &mesh.imported.parts {
            lost.extend(obj_losses(&p.solid, &p.material, &p.clips));
        }
        lost.sort();
        lost.dedup();
    }
    Ok(written_lost(out, bytes.len(), &lost))
}

fn obj_losses(s: &Solid, m: &Material, clips: &[og_shape::mesh::SkinClip]) -> Vec<String> {
    let mut lost = Vec::new();
    if !clips.is_empty() {
        lost.push("animations".into());
    }
    if s.uvs.is_some() {
        lost.push("uvs".to_string());
    }
    if s.colors.is_some() {
        lost.push("colors".to_string());
    }
    if s.skin.is_some() {
        lost.push("skin".into());
    }
    if s.morphs.is_some() {
        lost.push("morphs".into());
    }
    if *m != Material::default() {
        lost.push("material".to_string());
    }
    lost
}

/// [`written`], with `not_written` when `lost` names anything.
fn written_lost(out: &Path, bytes: usize, lost: &[String]) -> String {
    let mut fields = vec![
        ("path", string(&out.display().to_string())),
        ("format", string(&extension(out))),
        ("bytes", bytes.to_string()),
    ];
    if !lost.is_empty() {
        fields.push((
            "not_written",
            super::report::array(&lost.iter().map(|x| string(x)).collect::<Vec<_>>()),
        ));
    }
    object(&fields)
}

/// `{"path", "format", "bytes"}` for a file written.
pub fn written(out: &Path, bytes: usize) -> String {
    object(&[
        ("path", string(&out.display().to_string())),
        ("format", string(&extension(out))),
        ("bytes", bytes.to_string()),
    ])
}

/// Write one processed solid, retaining the tangent frame of a baked normal map.
pub fn write_solid(
    files: &dyn Files,
    name: &str,
    solid: &Solid,
    material: &Material,
    clips: &[og_shape::mesh::SkinClip],
    tangents: bool,
    out: Option<&Path>,
) -> Result<String, Failure> {
    let Some(out) = out else {
        return Ok("null".into());
    };
    let bytes = if extension(out) == "glb" && solid.skin.is_none() && solid.morphs.is_none() {
        glb_plain(
            solid,
            &PlainGlb {
                name,
                material: Some(material),
                tangents,
                ..Default::default()
            },
        )
        .map_err(failed)?
    } else {
        let part = og_shape_tools::Part {
            material: material.clone(),
            clips,
            tangents,
            ..og_shape_tools::Part::new(name, solid)
        };
        encode_scene(
            &og_shape_tools::Scene {
                name: name.into(),
                parts: vec![part],
            },
            out,
        )?
    };
    files.write(out, &bytes)?;
    if extension(out) == "obj" {
        return Ok(written_lost(
            out,
            bytes.len(),
            &obj_losses(solid, material, clips),
        ));
    }
    Ok(written(out, bytes.len()))
}

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &ExportModelReq) -> Result<String, Failure> {
    let out = ctx.resolve_caller_path(&req.out);
    if !["glb", "obj"].contains(&extension(&out).as_str()) {
        return Err(bad_extension(&out));
    }
    let mesh = load_mesh(
        &Local,
        &ctx.resolve_caller_path(&req.input),
        &super::import(
            req.unit_mm,
            req.z_up,
            req.up.as_deref(),
            req.front.as_deref(),
        )?,
    )?;
    export(&Local, &mesh, &out)
}
