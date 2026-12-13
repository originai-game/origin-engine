//! `og export model <mesh> -o <out>`: write the mesh's placed parts in
//! the output file's format, keeping skins in GLB.
//!
//! [`encode_solid_clips`] writes the one solid the mesh tools make: GLB as
//! `og_interop::gltf::write::plain::glb_plain` (one node, one mesh, with the solid's UVs and
//! the texture given), or OBJ.
//!
//! A mesh file exported as GLB keeps each part's UVs and base-colour
//! texture.

use std::path::Path;

use og_interop::gltf::write::glb;
use og_interop::gltf::write::plain::PlainGlb;
use og_interop::gltf::write::plain::glb_plain;
use og_interop::obj::write::obj;
use og_shape::mesh::Solid;
use og_shape_tools::Material;

use super::args::{Args, IMPORT_OPTIONS};
use super::report::{object, string};
use super::source::{Local, Mesh, extension, load_mesh, scene};
use super::{Failure, Files, failed};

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
            lost.extend(not_written(&p.solid, Some(&p.material), out));
        }
        lost.sort();
        lost.dedup();
    }
    Ok(written_lost(out, bytes.len(), &lost))
}

/// What a solid carries that writing it to `out` leaves out: OBJ holds positions only.
pub fn not_written(s: &Solid, m: Option<&Material>, out: &Path) -> Vec<String> {
    let mut lost = Vec::new();
    if extension(out) == "glb" {
        return lost;
    }
    if s.uvs.is_some() {
        lost.push("uvs".to_string());
    }
    if s.colors.is_some() {
        lost.push("colors".to_string());
    }
    if m.is_some_and(|m| *m != Material::default()) {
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

/// One solid in the format `out`'s extension names: a plain GLB (with
/// the solid's UVs and colours, and `material` if given) or OBJ; a
/// skinned solid's GLB with `clips` as animations of its bones (a file's
/// own, carried through the tools).
pub fn encode_solid_clips(
    name: &str,
    s: &Solid,
    material: Option<&Material>,
    clips: &[og_shape::mesh::SkinClip],
    out: &Path,
) -> Result<Vec<u8>, Failure> {
    let parts = [(name.to_string(), s.clone())];
    match extension(out).as_str() {
        // A skinned solid goes out as a scene of one part: a mesh node,
        // its bones as nodes and a skin
        // (a plain GLB is one node and carries none).
        "glb" if s.skin.is_some() || s.morphs.is_some() => {
            let mut part = og_shape_tools::Part::new(name, s);
            if let Some(m) = material {
                part.material = m.clone();
            }
            og_interop::gltf::write::glb_skin_clips(
                &og_shape_tools::Scene {
                    name: name.to_string(),
                    parts: vec![part],
                },
                &[(name, clips)],
            )
            .map_err(failed)
        }
        "glb" => glb_plain(
            s,
            &PlainGlb {
                name,
                material,
                ..Default::default()
            },
        )
        .map_err(failed),
        "obj" => obj(&scene(name, &parts))
            .map(String::into_bytes)
            .map_err(failed),
        _ => Err(bad_extension(out)),
    }
}

/// Writes one solid to `out` if given; reports the file (with
/// `not_written` for what an OBJ leaves out) or null.
pub fn write_solid(
    files: &dyn Files,
    name: &str,
    s: &Solid,
    material: Option<&Material>,
    out: Option<&Path>,
) -> Result<String, Failure> {
    write_solid_clips(files, name, s, material, &[], out)
}

/// [`write_solid`], with a skinned solid's clips in its GLB.
pub fn write_solid_clips(
    files: &dyn Files,
    name: &str,
    s: &Solid,
    material: Option<&Material>,
    clips: &[og_shape::mesh::SkinClip],
    out: Option<&Path>,
) -> Result<String, Failure> {
    match out {
        None => Ok("null".into()),
        Some(out) => {
            let bytes = encode_solid_clips(name, s, material, clips, out)?;
            files.write(out, &bytes)?;
            Ok(written_lost(
                out,
                bytes.len(),
                &not_written(s, material, out),
            ))
        }
    }
}

/// [`write_solid`] as a GLB with `TANGENT` (the frame a baked normal
/// map was baked in): plain, or with its skin, morph targets and clips;
/// OBJ as [`write_solid`].
pub fn write_solid_tangents(
    files: &dyn Files,
    name: &str,
    s: &Solid,
    material: &Material,
    clips: &[og_shape::mesh::SkinClip],
    out: Option<&Path>,
) -> Result<String, Failure> {
    let Some(out) = out else {
        return Ok("null".into());
    };
    if extension(out) != "glb" {
        return write_solid(files, name, s, Some(material), Some(out));
    }
    if s.skin.is_some() || s.morphs.is_some() {
        // With bones or morph targets: a scene of one part, as
        // [`encode_solid_clips`] writes it, with `TANGENT`.
        let mut part = og_shape_tools::Part::new(name, s);
        part.material = material.clone();
        part.tangents = true;
        let bytes = og_interop::gltf::write::glb_skin_clips(
            &og_shape_tools::Scene {
                name: name.to_string(),
                parts: vec![part],
            },
            &[(name, clips)],
        )
        .map_err(failed)?;
        files.write(out, &bytes)?;
        return Ok(written_lost(
            out,
            bytes.len(),
            &not_written(s, Some(material), out),
        ));
    }
    let bytes = glb_plain(
        s,
        &PlainGlb {
            name,
            material: Some(material),
            tangents: true,
            ..Default::default()
        },
    )
    .map_err(failed)?;
    files.write(out, &bytes)?;
    Ok(written_lost(
        out,
        bytes.len(),
        &not_written(s, Some(material), out),
    ))
}

/// The command line.
pub fn run(a: &Args) -> Result<String, Failure> {
    let mut known = vec!["-o", "--out"];
    known.extend(IMPORT_OPTIONS);
    a.only(&known)?;
    let out = a.out()?;
    if !["glb", "obj"].contains(&extension(&out).as_str()) {
        return Err(bad_extension(&out));
    }
    let mesh = load_mesh(&Local, &a.input()?, &a.import()?)?;
    export(&Local, &mesh, &out)
}
