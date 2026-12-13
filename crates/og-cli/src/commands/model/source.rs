//! What a command reads: a model program or a mesh file.
//!
//! Entry: [`load`]. An [`Input`] is a path or a program's text. A path
//! whose extension is `glb`, `gltf`, `obj` or `fbx` is a mesh, imported by
//! `og_interop::import` (glTF's external buffers and images and OBJ's
//! material libraries are read beside it, through the same [`Files`]);
//! any other path is a program (`{"name", "ops"}`) replayed by
//! `og_shape::model::program::run_files`, with the fonts its `text` profiles
//! and the images its materials' `map`s name read through the same
//! [`Files`], relative to the program. [`load_uvs`] asks the program for
//! UVs first (`--uvs`, MCP `uvs`).

use std::path::{Path, PathBuf};

use og_interop::import;
use og_shape::mesh::Solid;
use og_shape::model::Model;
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

/// What to read. The zero value is no input, and an error.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Input {
    /// Nothing given.
    #[default]
    None,
    /// A program (`.json`) or a mesh file (`.glb`, `.gltf`).
    Path(PathBuf),
}

/// The extensions read as meshes.
pub const MESH_EXTENSIONS: [&str; 2] = ["glb", "gltf"];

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
    /// The format, by the file's extension (`glb`, `gltf`, `obj`, `fbx`).
    pub format: String,
    /// What the importer read.
    pub imported: Imported,
}

/// A program or a mesh, read.
#[derive(Clone, Debug)]
pub enum Source {
    /// A replayed program.
    Program(Model),
    /// An imported mesh.
    Mesh(Mesh),
}

/// Reads an input. `d` says how to read an OBJ file's units and axes.
pub fn load(files: &dyn Files, input: &Input, d: &Import) -> Result<Source, Failure> {
    load_uvs(files, input, d, false)
}

/// [`load`]; with `uvs`, a program is replayed as if it began with the
/// `uvs` operation (every part it makes gets UVs). A mesh with `uvs` is a
/// usage error: its UVs are its own, or `unwrap`'s.
pub fn load_uvs(
    files: &dyn Files,
    input: &Input,
    d: &Import,
    uvs: bool,
) -> Result<Source, Failure> {
    match input {
        Input::None => Err(Failure::Usage(
            "no input: give a program or a mesh file".into(),
        )),
        Input::Path(p) if extension(p) == "ts" => match program_of(files, p)? {
            Some((mut program, read)) => {
                if uvs {
                    let mut value: serde_json::Value =
                        serde_json::from_str(&program.text).map_err(failed)?;
                    value["ops"]
                        .as_array_mut()
                        .expect("checked program operations")
                        .insert(0, serde_json::json!({"op":"uvs"}));
                    program.text = value.to_string();
                }
                let w = program
                    .glb(&read)
                    .map_err(|e| Failure::Failed(format!("{}: {e}", p.display())))?;
                mesh_bytes(files, p, w.glb, d).map(Source::Mesh)
            }
            None => Err(Failure::Usage(format!(
                "{}: expected a checked program-model declaration",
                p.display()
            ))),
        },
        Input::Path(p) => file_bytes(files, p, files.read(p)?, d, uvs),
    }
}

/// A standalone program or mesh from the exact bytes inspected.
pub(super) fn file_bytes(
    files: &dyn Files,
    p: &Path,
    bytes: Vec<u8>,
    d: &Import,
    uvs: bool,
) -> Result<Source, Failure> {
    if is_mesh(p) {
        if uvs {
            return Err(Failure::Usage(
                "uvs asks a program's parts for UVs; a mesh keeps its own, or `unwrap` makes them"
                    .into(),
            ));
        }
        return mesh_bytes(files, p, bytes, d).map(Source::Mesh);
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| Failure::Failed(format!("{}: not UTF-8 text", p.display())))?;
    let dir = p.parent().unwrap_or(Path::new(""));
    program(files, &text, &p.display().to_string(), dir, uvs).map(Source::Program)
}

/// Reads an input that must be a mesh file.
pub fn load_mesh(files: &dyn Files, input: &Input, d: &Import) -> Result<Mesh, Failure> {
    match input {
        Input::Path(p) if is_mesh(p) => mesh_file(files, p, d),
        Input::None => Err(Failure::Usage("no input: give a mesh file".into())),
        _ => Err(Failure::Usage(format!(
            "this tool takes a mesh file ({}), not a program",
            MESH_EXTENSIONS.join(", ")
        ))),
    }
}

/// Replays a program, reading the fonts its `text` profiles and the
/// images its materials' `map`s name as paths relative to `dir` (the
/// program file's directory; for a program given as text, the current
/// directory or the server's workspace root).
fn program(
    files: &dyn Files,
    text: &str,
    what: &str,
    dir: &Path,
    uvs: bool,
) -> Result<Model, Failure> {
    use og_shape::model::program as p;
    let fail = |e: og_shape::model::ModelError| Failure::Failed(format!("{what}: {e}"));
    let read = |kind: &str, names: Vec<String>| -> Result<p::Fonts, Failure> {
        let mut out = p::Fonts::new();
        for name in names {
            let bytes = files
                .read(&dir.join(&name))
                .map_err(|e| Failure::Failed(format!("{what}: {kind} {name:?}: {e}")))?;
            out.insert(name, bytes);
        }
        Ok(out)
    };
    let fonts = read("font", p::fonts_named(text).map_err(fail)?)?;
    let textures = read("texture", p::textures_named(text).map_err(fail)?)?;
    let asked;
    let text = if uvs {
        let mut v: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| Failure::Failed(format!("{what}: not JSON: {e}")))?;
        if let Some(ops) = v.get_mut("ops").and_then(serde_json::Value::as_array_mut) {
            ops.insert(0, serde_json::json!({"op": "uvs"}));
        }
        asked = v.to_string();
        asked.as_str()
    } else {
        text
    };
    p::run_files(text, &fonts, &textures).map_err(fail)
}

/// A reader of files beside a source, by their path relative to it.
pub type Beside<'a> = Box<dyn Fn(&str) -> Result<Vec<u8>, String> + 'a>;

/// Standalone kernel JSON or a checked TS program model, with its image reader.
pub fn program_of<'a>(
    files: &'a dyn Files,
    path: &Path,
) -> Result<Option<(og_cook::cook::model_program::Program, Beside<'a>)>, Failure> {
    use og_cook::cook::model_program as mp;
    let rel = path.to_string_lossy();
    if extension(path) == "ts" {
        let path = std::path::absolute(path).map_err(failed)?;
        let root = path
            .ancestors()
            .skip(1)
            .find(|p| p.join("og-project.json").is_file())
            .ok_or_else(|| {
                Failure::Usage("a model declaration belongs to an og-project.json project".into())
            })?;
        let file = path
            .strip_prefix(root)
            .map_err(failed)?
            .to_string_lossy()
            .replace('\\', "/");
        let (program, maps) = mp::read(root, &file).map_err(failed)?;
        let read: Beside<'a> = Box::new(move |file| {
            maps.iter()
                .find(|(p, _)| p == file)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| format!("{file}: not a captured model input"))
        });
        return Ok(Some((program, read)));
    }
    if !mp::is_program(&rel) {
        return Ok(None);
    }
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let read: Beside<'a> = Box::new(move |f: &str| {
        if !is_confined_relative_uri(f) {
            return Err(format!("{f}: external path escapes model directory"));
        }
        files.read(&dir.join(f)).map_err(|e| e.to_string())
    });
    let p = mp::parse(&rel, &files.read(path)?, &read)
        .map_err(|e| Failure::Failed(format!("{}: {e}", path.display())))?;
    Ok(Some((p, read)))
}

fn mesh_file(files: &dyn Files, path: &Path, d: &Import) -> Result<Mesh, Failure> {
    mesh_bytes(files, path, files.read(path)?, d)
}

/// [`mesh_file`] with its bytes read, also used for cooked model exports.
pub(crate) fn mesh_bytes(
    files: &dyn Files,
    path: &Path,
    bytes: Vec<u8>,
    d: &Import,
) -> Result<Mesh, Failure> {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let resolve = |uri: &str| -> Result<Vec<u8>, String> {
        if !is_confined_relative_uri(uri) {
            return Err(format!("{uri}: external URI escapes model directory"));
        }
        files.read(&dir.join(uri)).map_err(|e| e.to_string())
    };
    let imported = import(&bytes, d, &resolve)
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
