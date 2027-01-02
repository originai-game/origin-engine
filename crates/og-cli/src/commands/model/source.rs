//! Import a GLB, glTF or FBX mesh, resolving external buffers and images
//! beside it through the same [`Files`].

use std::path::{Path, PathBuf};

use og_interop::import;
use og_shape::mesh::Solid;
use og_shape_tools::{Import, Imported, Material, Part, Scene, apply_transform, join};

use super::{Failure, failed};

/// File access for a command. The command line reads and writes plain
/// files ([`Local`]); the MCP server confines both to its workspace.
pub trait Files {
    /// The bytes of a file.
    fn read(&self, path: &Path) -> Result<Vec<u8>, Failure>;
    /// Writes a file, replacing it.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure>;
}

/// Plain files, paths as given (or confined to the active MCP workspace root
/// when running inside [`with_confined_root`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Local;

/// Hash the bytes actually read by both importers, including external images and buffers.
#[derive(Default)]
pub(super) struct Evidence(std::cell::RefCell<std::collections::BTreeMap<PathBuf, String>>);

impl Evidence {
    pub fn report(self, input: &Path) -> serde_json::Value {
        let mut hashes = self.0.into_inner();
        let model = hashes.remove(input);
        let dir = input.parent().unwrap_or(Path::new(""));
        let dependencies: Vec<_> = hashes
            .into_iter()
            .map(|(path, sha)| {
                // An environment map can live outside the model directory. Keep host paths private.
                let uri = path
                    .strip_prefix(dir)
                    .map(Path::as_os_str)
                    .unwrap_or_else(|_| path.file_name().unwrap_or_default());
                serde_json::json!({"uri":uri.to_string_lossy(),"sha256":sha})
            })
            .collect();
        serde_json::json!({"engineVersion": crate::project::own_version(), "hostBuild":og_build_id::ENGINE, "modelSha256":model, "dependencies":dependencies})
    }
}

impl Files for Evidence {
    fn read(&self, path: &Path) -> Result<Vec<u8>, Failure> {
        let bytes = Local.read(path)?;
        let sha = og_cook::cook::materials::hash(&bytes);
        if self
            .0
            .borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| sha.clone())
            != &sha
        {
            return Err(failed(format!("{} changed during import", path.display())));
        }
        Ok(bytes)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure> {
        Local.write(path, bytes)
    }
}

thread_local! {
    static CONFINED_ROOT: std::cell::RefCell<Option<ConfinedFiles>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with all [`Local`] model file reads and writes confined beneath `root`.
pub(crate) fn with_confined_root<T>(root: &Path, f: impl FnOnce() -> T) -> T {
    struct Guard(Option<ConfinedFiles>);
    impl Drop for Guard {
        fn drop(&mut self) {
            CONFINED_ROOT.with(|cell| *cell.borrow_mut() = self.0.take());
        }
    }
    let confined = ConfinedFiles::new(root).ok();
    let prev = CONFINED_ROOT.with(|cell| {
        cell.borrow_mut()
            .replace(confined.unwrap_or_else(|| ConfinedFiles {
                root: root.to_path_buf(),
            }))
    });
    let _guard = Guard(prev);
    f()
}

impl Files for Local {
    fn read(&self, path: &Path) -> Result<Vec<u8>, Failure> {
        CONFINED_ROOT.with(|cell| {
            if let Some(ref c) = *cell.borrow() {
                return c.read(path);
            }
            std::fs::read(path).map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))
        })
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure> {
        CONFINED_ROOT.with(|cell| {
            if let Some(ref c) = *cell.borrow() {
                return c.write(path, bytes);
            }
            std::fs::write(path, bytes)
                .map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))
        })
    }
}

/// Workspace-confined files: every read and write must resolve beneath `root`.
#[derive(Clone, Debug)]
pub struct ConfinedFiles {
    root: PathBuf,
}

impl ConfinedFiles {
    pub fn new(root: &Path) -> Result<Self, Failure> {
        let root = std::fs::canonicalize(root)
            .map_err(|e| Failure::Failed(format!("{}: {e}", root.display())))?;
        Ok(Self { root })
    }

    fn resolve_existing(&self, path: &Path) -> Result<PathBuf, Failure> {
        let candidate = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        };
        let canon = std::fs::canonicalize(&candidate)
            .map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))?;
        if !canon.starts_with(&self.root) {
            return Err(Failure::Failed(format!(
                "{}: path escapes workspace root",
                path.display()
            )));
        }
        Ok(canon)
    }

    fn resolve_output(&self, path: &Path) -> Result<PathBuf, Failure> {
        let candidate = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        };
        let parent = candidate.parent().ok_or_else(|| {
            Failure::Failed(format!("{}: output path has no parent", path.display()))
        })?;
        let name = candidate.file_name().ok_or_else(|| {
            Failure::Failed(format!("{}: output path has no file name", path.display()))
        })?;
        let canon_parent = std::fs::canonicalize(parent)
            .map_err(|e| Failure::Failed(format!("{}: {e}", parent.display())))?;
        if !canon_parent.starts_with(&self.root) {
            return Err(Failure::Failed(format!(
                "{}: output path escapes workspace root",
                path.display()
            )));
        }
        Ok(canon_parent.join(name))
    }
}

impl Files for ConfinedFiles {
    fn read(&self, path: &Path) -> Result<Vec<u8>, Failure> {
        let target = self.resolve_existing(path)?;
        std::fs::read(&target).map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure> {
        let target = self.resolve_output(path)?;
        std::fs::write(&target, bytes)
            .map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))
    }
}

fn is_confined_relative_uri(uri: &str) -> bool {
    if uri.is_empty() || uri.contains('\0') || uri.contains('\\') || uri.starts_with('/') {
        return false;
    }
    let has_drive = uri.as_bytes().get(1) == Some(&b':') && uri.as_bytes()[0].is_ascii_alphabetic();
    if has_drive || uri.contains("://") {
        return false;
    }
    !uri.split('/').any(|s| s == "..")
}

/// The extensions read as meshes.
pub const MESH_EXTENSIONS: [&str; 3] = ["glb", "gltf", "fbx"];

/// A path's extension, lower case ("" if none).
pub fn extension(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// Whether a path names a mesh file, by its extension.
pub fn is_mesh(p: &Path) -> bool {
    MESH_EXTENSIONS.contains(&extension(p).as_str())
}

/// An imported mesh file.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    /// The file's stem: the name outputs get.
    pub name: String,
    /// The format, by the file's extension (`glb`, `gltf`, `fbx`).
    pub format: String,
    /// What the importer read.
    pub imported: Imported,
}

/// Reads an input that must be a mesh file.
pub fn load_mesh(files: &dyn Files, input: &Path, d: &Import) -> Result<Mesh, Failure> {
    mesh_bytes(files, input, read_mesh(files, input)?, d)
}

/// A mesh file as glTF: other formats are converted as the cook does.
pub(super) fn read_mesh(files: &dyn Files, input: &Path) -> Result<Vec<u8>, Failure> {
    if !is_mesh(input) {
        return Err(Failure::Usage(format!(
            "this tool takes a mesh file ({})",
            MESH_EXTENSIONS.join(", ")
        )));
    }
    let bytes = files.read(input)?;
    let made = og_cook::cook::foreign::to_glb(&bytes, input, None, &resolver(files, input));
    Ok(made.map_err(failed)?.map_or(bytes, |m| m.glb))
}

/// Both importers resolve resources under the same model directory.
pub(super) fn resolver<'a>(
    files: &'a dyn Files,
    path: &Path,
) -> impl Fn(&str) -> Result<Vec<u8>, String> + use<'a> {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    move |uri: &str| {
        if !is_confined_relative_uri(uri) {
            return Err(format!("{uri}: external URI escapes model directory"));
        }
        files.read(&dir.join(uri)).map_err(|e| e.to_string())
    }
}

pub(super) fn edit(
    files: &dyn Files,
    input: &Path,
    out: &Path,
    edit: og_cook::cook::asset::Edit,
) -> Result<String, Failure> {
    use og_cook::cook::asset;
    if extension(out) != "glb" {
        return Err(Failure::Usage("--out must be a GLB".into()));
    }
    let (bytes, notes) =
        asset::process(&read_mesh(files, input)?, &resolver(files, input), edit).map_err(failed)?;
    let mut report = asset::inspect(&bytes, &resolver(files, out)).map_err(failed)?;
    files.write(out, &bytes)?;
    report["output"] = serde_json::json!(out);
    report["bytes"] = serde_json::json!(bytes.len());
    report["notes"] = serde_json::json!(notes);
    Ok(report.to_string())
}

/// [`load_mesh`] with its bytes read, also used for cooked model exports.
pub(crate) fn mesh_bytes(
    files: &dyn Files,
    path: &Path,
    bytes: Vec<u8>,
    d: &Import,
) -> Result<Mesh, Failure> {
    let imported = import(&bytes, d, &resolver(files, path))
        .map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("mesh")
        .to_string();
    Ok(Mesh {
        name,
        format: extension(path),
        imported,
    })
}

impl Mesh {
    /// Every part placed by its transform, named; a skinned part as it is
    /// (its bones place it, in its bind pose).
    pub fn placed(&self) -> Result<Vec<(String, Solid)>, Failure> {
        self.imported
            .parts
            .iter()
            .map(|p| {
                let s = if p.solid.skin.is_some() {
                    p.solid.clone()
                } else {
                    apply_transform(p).map_err(failed)?
                };
                Ok((p.name.clone(), s))
            })
            .collect()
    }

    /// Every part placed and joined into one solid (`og_shape_tools::join`).
    pub fn joined(&self) -> Result<Solid, Failure> {
        if self.imported.parts.is_empty() {
            return Err(Failure::Failed(format!(
                "{}: no meshes in the file",
                self.name
            )));
        }
        join(&self.imported.parts).map_err(failed)
    }

    /// [`Mesh::joined`], giving up the parts' solids
    /// (`og_shape_tools::join_owned`): for a command that goes on with the
    /// joined solid alone. Their names, materials and transforms stay;
    /// [`Mesh::clips`] is asked before this.
    pub fn take_joined(&mut self) -> Result<Solid, Failure> {
        if self.imported.parts.is_empty() {
            return Err(Failure::Failed(format!(
                "{}: no meshes in the file",
                self.name
            )));
        }
        og_shape_tools::join_owned(&mut self.imported.parts).map_err(failed)
    }

    /// The file's clips on the joined solid's skeleton
    /// (`og_shape_tools::join_clips`); empty for a file without any.
    pub fn clips(&self) -> Result<Vec<og_shape::mesh::SkinClip>, Failure> {
        og_shape_tools::join_clips(&self.imported.parts).map_err(failed)
    }

    /// The parts' materials, each with the names of the parts that have it,
    /// names aside, in the order of their first parts.
    pub fn materials(&self) -> Vec<(Material, Vec<&str>)> {
        let mut out: Vec<(Material, Vec<&str>)> = Vec::new();
        for p in &self.imported.parts {
            let same = |m: &Material| {
                *m == Material {
                    name: m.name.clone(),
                    ..p.material.clone()
                }
            };
            match out.iter_mut().find(|(m, _)| same(m)) {
                Some((_, parts)) => parts.push(&p.name),
                None => out.push((p.material.clone(), vec![&p.name])),
            }
        }
        out
    }

    /// The material the joined solid is written with, the glTF factors
    /// its file left unset (glTF's defaults), and what could not be kept.
    /// Parts whose materials agree (names aside) give theirs; parts that
    /// differ give three.js's default material with the base-colour map
    /// every textured part shares, if they share one (a plain GLB has one
    /// material), and the third value says so.
    pub fn material(&self) -> (Material, Vec<String>, Vec<String>) {
        let parts = &self.imported.parts;
        let Some(first) = parts.first() else {
            return Default::default();
        };
        let bare = |m: &Material| Material {
            name: String::new(),
            ..m.clone()
        };
        if parts
            .iter()
            .all(|p| bare(&p.material) == bare(&first.material))
        {
            return (first.material.clone(), first.defaults.clone(), Vec::new());
        }
        let mut maps = parts.iter().filter_map(|p| p.material.map.as_ref());
        let shared = maps.next().filter(|m| maps.all(|x| x == *m)).cloned();
        let dropped = vec![format!(
            "the parts have different materials, and one is written: three.js's default{}",
            if shared.is_some() {
                " with the base-colour map they share"
            } else {
                ""
            }
        )];
        let m = Material {
            map: shared,
            ..Default::default()
        };
        (m, Vec::new(), dropped)
    }

    /// Whether any part is skinned.
    pub fn skinned(&self) -> bool {
        self.imported.parts.iter().any(|p| p.solid.skin.is_some())
    }
}

/// An export scene of named solids, all hanging on the root.
pub fn scene<'a>(name: &str, parts: &'a [(String, Solid)]) -> Scene<'a> {
    Scene {
        name: name.to_string(),
        parts: parts.iter().map(|(n, s)| Part::new(n, s)).collect(),
    }
}
