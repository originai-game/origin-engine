//! Per-project stat-to-content index. A clean cook needs no source byte reads.
//! A cook that does read a source reads the file itself: the index keeps its
//! hash by its stat, never a copy of it.
//!
//! A stat proves a file unchanged only when it is older than the clock it is
//! compared under. File times advance in ticks (4 ms on ext4, 2 s on FAT), so
//! a file rewritten twice in one tick, with the same length, keeps its stat.
//! As git does for a racily clean index entry, a stat taken in the tick of the
//! file's last change is racy: it is never trusted alone, and the file, a
//! source or a cooked output, is compared by content until a later cook sees it
//! settled.
use super::{BeforeCode, CookOptions, Report, cache};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stat {
    size: u64,
    modified: SystemTime,
    /// The inode change time, or `modified` where the platform has none.
    changed: SystemTime,
    identity: String,
}

impl Stat {
    /// Whether a rewrite at or after `clock` could leave this stat as it is.
    fn racy(&self, clock: SystemTime) -> bool {
        self.modified.max(self.changed) >= clock
    }
}

fn stat(path: &Path) -> std::io::Result<Stat> {
    let m = std::fs::metadata(path)?;
    let modified = m.modified()?;
    #[cfg(unix)]
    let (changed, identity) = {
        use std::os::unix::fs::MetadataExt;
        let changed = SystemTime::UNIX_EPOCH
            + std::time::Duration::new(m.ctime().try_into().unwrap_or(0), m.ctime_nsec() as u32);
        (changed, format!("{}:{}", m.dev(), m.ino()))
    };
    #[cfg(windows)]
    let (changed, identity) = {
        use std::os::windows::fs::MetadataExt;
        // 100 ns ticks since 1601; 11_644_473_600 s separate it from 1970.
        let changed = m
            .change_time()
            .and_then(|ticks| ticks.checked_sub(116_444_736_000_000_000))
            .map_or(modified, |ticks| {
                SystemTime::UNIX_EPOCH + std::time::Duration::from_nanos(ticks.saturating_mul(100))
            });
        (
            changed,
            format!("{:?}:{:?}", m.volume_serial_number(), m.file_index()),
        )
    };
    #[cfg(not(any(unix, windows)))]
    let (changed, identity) = (modified, format!("{:?}", m.created()));
    Ok(Stat {
        size: m.len(),
        modified,
        changed,
        identity,
    })
}

/// The project filesystem's clock: the time it gives a file written now. The
/// system clock does not compare with file times, which lag it by up to a tick.
fn clock(root: &Path) -> Option<SystemTime> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let probe = root.join(format!(
        ".og/cook-clock.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(probe.parent()?).ok()?;
    std::fs::write(&probe, b"").ok()?;
    let time = std::fs::metadata(&probe).and_then(|m| m.modified()).ok();
    let _ = std::fs::remove_file(&probe);
    time
}

fn hash(path: &Path) -> std::io::Result<String> {
    Ok(blake3::hash(&std::fs::read(path)?).to_hex().to_string())
}

/// The content hash of each file whose stat is racy under `clock`.
fn racy(
    files: &BTreeMap<PathBuf, Stat>,
    clock: SystemTime,
) -> std::io::Result<BTreeMap<PathBuf, String>> {
    files
        .iter()
        .filter(|(_, stat)| stat.racy(clock))
        .map(|(path, _)| Ok((path.clone(), hash(path)?)))
        .collect()
}

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    stat: Stat,
    hash: String,
}

/// The topology check depends on a model's bytes (including external
/// buffers), its displayed path and this engine build. Rig, material and
/// project-level checks still run with the current project every time.
#[derive(Serialize, Deserialize)]
struct MeshCheck {
    engine: String,
    source: u64,
    warning: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    mesh_checks: BTreeMap<PathBuf, MeshCheck>,
    options: String,
    video_tools: Option<String>,
    headers: BTreeMap<String, Option<u64>>,
    inputs: BTreeMap<PathBuf, Stat>,
    outputs: BTreeMap<PathBuf, Stat>,
    entries: BTreeMap<PathBuf, Entry>,
    /// The content hash of each input and output whose saved stat was racy.
    /// No serde default: an index from before this field trusted every stat,
    /// and is dropped.
    racy: BTreeMap<PathBuf, String>,
    report: Option<Report>,
    /// What the checkpointed cook held before it read the project's code.
    #[serde(default)]
    before_code: Option<BeforeCode>,
    /// The files outside the project the checkpointed cook read (a style
    /// pack's, a built-in document's), each settled before the cook began.
    #[serde(default)]
    external: BTreeMap<PathBuf, Stat>,
}

pub(crate) struct Index {
    path: PathBuf,
    root: PathBuf,
    saved: Mutex<Saved>,
    /// The filesystem's time before any input was read. Without it (`.og/`
    /// cannot be written) or the inputs, nothing is indexed.
    clock: Option<SystemTime>,
    inputs: Option<BTreeMap<PathBuf, Stat>>,
    /// The racy inputs' content hashes, taken before the cook reads them: a
    /// rewrite the stat cannot show then differs from the hash that is saved.
    /// A racy output's hash is taken as the index is saved.
    racy: BTreeMap<PathBuf, String>,
    options: String,
    /// The game's code the bundle holds ([`super::graph::CodeGraph::files`]).
    code: Vec<PathBuf>,
    /// A CLI scan resolves imports against this package and writes author types.
    engine: Option<PathBuf>,
    /// The files outside the project this cook read ([`Index::note_external`]).
    external: Mutex<External>,
}

/// What a cook knows of the files outside the project it reads.
enum External {
    /// It read none of them anew (code alone changed): the checkpoint's
    /// stand, as it checked them.
    Kept,
    /// It read these, settled before its clock.
    Read(BTreeMap<PathBuf, Stat>),
    /// One changed after its clock, so no stat proves what it read.
    Unsettled,
}

fn tree(dir: &Path, out: &mut BTreeMap<PathBuf, Stat>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let path = e.path();
        if e.file_type()?.is_dir() {
            tree(&path, out)?;
        } else if path.is_file() {
            out.insert(path.clone(), stat(&path)?);
        } else {
            return Err(std::io::Error::other("untracked asset directory link"));
        }
    }
    Ok(())
}

/// The cook's inputs: the project's assets and project.ts, the game's
/// code its bundle holds (`code`, the graph's files), and what is read
/// from outside the project.
fn inputs(
    root: &Path,
    code: &[PathBuf],
    engine: Option<&Path>,
) -> std::io::Result<BTreeMap<PathBuf, Stat>> {
    let mut files = BTreeMap::new();
    for path in crate::cook::source_project::files(root)? {
        files.insert(path.clone(), stat(&path)?);
    }
    for path in code {
        files.insert(path.clone(), stat(path)?);
    }
    if let Some(engine) = engine {
        // New files can change resolution even when the old targets still exist.
        let package = engine.join("package.json");
        files.insert(package.clone(), stat(&package)?);
        tree(&engine.join("src"), &mut files)?;
    }
    // The model is an input too, even though its verified cache is outside
    // the project. Resolve the current pin before reusing a cooked checkpoint.
    if super::motion::uses_motion(root) {
        let path = super::motion::model_path().map_err(std::io::Error::other)?;
        files.insert(path.clone(), stat(&path)?);
    }
    Ok(files)
}

fn outputs(root: &Path, scanned: bool) -> std::io::Result<BTreeMap<PathBuf, Stat>> {
    let mut files = BTreeMap::new();
    tree(&root.join("cooked"), &mut files)?;
    if scanned {
        tree(&root.join(".og/types"), &mut files)?;
    }
    for file in [
        ".og/publish-assets.json",
        super::assets::SIDECAR,
        super::assets::PUBLISH_MANIFEST,
    ] {
        let path = root.join(file);
        files.insert(path.clone(), stat(&path)?);
    }
    for file in [
        super::delivery::BUILD_MANIFEST,
        super::delivery::REPORT,
        super::look::REPORT,
        super::report::CONFORM_LOG,
    ] {
        let path = root.join(file);
        if path.exists() {
            files.insert(path.clone(), stat(&path)?);
        }
    }
    Ok(files)
}

// Video planning also depends on which web renditions this ffmpeg can make.
fn video_tools(report: &Report) -> Option<String> {
    use super::video::{self, Rendition};
    report
        .assets
        .iter()
        .any(|a| a.kind == video::VIDEO.name)
        .then(|| {
            format!(
                "{:?} {:?} {:?} {:?}",
                video::ffmpeg_bin(),
                video::ffprobe_bin(),
                video::av1_encoder(),
                [Rendition::Hevc, Rendition::H264].map(|r| video::has_encoder(r.encoder()))
            )
        })
}

fn headers(report: &Report) -> BTreeMap<String, Option<u64>> {
    report
        .assets
        .iter()
        .flat_map(|a| &a.outputs)
        .map(|o| (o.ty.clone(), super::format::expected_header(&o.ty)))
        .collect()
}

impl Index {
    pub fn open(root: &Path, options: &CookOptions) -> Self {
        Self::open_with_engine(root, options, None)
    }

    pub fn open_with_engine(root: &Path, options: &CookOptions, engine: Option<&Path>) -> Self {
        let path = root.join(".og/cook-index");
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let code = options.code.files.clone();
        // The project walk also sees unreachable files. A change in which
        // files the bundle reaches must invalidate even if no stat changed.
        let options = cache::key(
            &crate::format::Area::ALL,
            "index-entry-font-demand",
            &[format!(
                "{} {engine:?} {options:?} {:?} {} {:?} {:?}",
                og_core::build_identity::engine(),
                super::texture::encoder_name(&options.texture),
                // Internal mesh algorithms move the per-output stamps
                // without changing a user option. Do not bypass their
                // comparison through the unchanged-project fast path.
                options.mesh.describe(),
                super::look::styles_dir(),
                super::look::fonts_dir(),
            )
            .as_bytes()],
        );
        // The stats, then the clock, then the racy inputs' content: every read
        // of the cook comes after the clock, so a change the clock cannot
        // order against a stat is one the hash or the cook has already seen.
        let opened = inputs(root, &code, engine).ok().and_then(|inputs| {
            let clock = clock(root)?;
            let racy = racy(&inputs, clock).ok()?;
            Some((clock, inputs, racy))
        });
        let (clock, inputs, racy) = match opened {
            Some((clock, inputs, racy)) => (Some(clock), Some(inputs), racy),
            None => (None, None, BTreeMap::new()),
        };
        Self {
            path,
            root: root.to_owned(),
            saved: Mutex::new(saved),
            clock,
            inputs,
            racy,
            options,
            code,
            engine: engine.map(Path::to_owned),
            external: Mutex::new(External::Kept),
        }
    }

    /// The files outside the project this cook reads: a later cook is up
    /// to date only while they are as they were. One written after the
    /// clock may have changed after it was read, so the cook is not
    /// checkpointed.
    pub fn note_external(&self, paths: &[PathBuf]) {
        let stats: Option<BTreeMap<_, _>> = self.clock.and_then(|clock| {
            paths
                .iter()
                .filter(|p| {
                    !p.starts_with(&self.root)
                        || !self
                            .inputs
                            .as_ref()
                            .is_some_and(|files| files.contains_key(*p))
                })
                .map(|p| Some((p.clone(), stat(p).ok().filter(|s| !s.racy(clock))?)))
                .collect()
        });
        let mut external = self.external.lock().expect("index lock");
        match (&mut *external, stats) {
            (External::Kept, Some(stats)) => *external = External::Read(stats),
            (External::Read(read), Some(stats)) => read.extend(stats),
            _ => *external = External::Unsettled,
        }
    }

    /// The checkpointed cook's report, when nothing it read or wrote has
    /// changed since.
    pub fn unchanged(&self) -> Option<Report> {
        self.checkpoint(|_| false)
    }

    /// The checkpointed cook's report and what it held before it read the
    /// project's code, when code is all that has changed since: the asset
    /// tree and author bootstrap are as they were, and so is what was written.
    pub fn only_code_changed(&self) -> Option<(Report, BeforeCode)> {
        let report = self.checkpoint(|path| {
            self.code.iter().any(|code| code == path)
                && path.starts_with(self.root.join("src"))
                && !path.starts_with(self.root.join("src/schema"))
        })?;
        let before = self.saved.lock().expect("index lock").before_code.clone()?;
        Some((report, before))
    }

    /// The checkpointed cook's report as a cook that did nothing answers
    /// it, when the options and what was written are as they were, and so
    /// is every input but those `code` names.
    fn checkpoint(&self, code: impl Fn(&Path) -> bool) -> Option<Report> {
        let mut saved = self.saved.lock().expect("index lock");
        let now = self.inputs.as_ref()?;
        if saved.options != self.options
            || !now
                .iter()
                .filter(|(path, _)| !code(path))
                .eq(saved.inputs.iter().filter(|(path, _)| !code(path)))
            || outputs(&self.root, self.engine.is_some()).ok()? != saved.outputs
            || saved
                .external
                .iter()
                .any(|(path, was)| stat(path).ok().as_ref() != Some(was))
        {
            return None;
        }
        let mut report = saved.report.clone()?;
        if headers(&report) != saved.headers || video_tools(&report) != saved.video_tools {
            return None;
        }
        // An equal racy stat proves nothing; the content decides.
        for (path, was) in &saved.racy {
            // Code that may differ is read again, whatever its stat says.
            if saved.inputs.contains_key(path) && code(path) {
                continue;
            }
            let now = match self.racy.get(path) {
                Some(now) => now.clone(),
                None => hash(path).ok()?,
            };
            if &now != was {
                return None;
            }
        }
        // What has settled since is trusted on its stat from here on.
        let clock = self.clock?;
        let Saved {
            racy,
            inputs,
            outputs,
            ..
        } = &mut *saved;
        let before = racy.len();
        racy.retain(|path, _| {
            inputs
                .get(path)
                .or_else(|| outputs.get(path))
                .is_some_and(|stat| stat.racy(clock))
        });
        if racy.len() != before
            && let Ok(bytes) = serde_json::to_vec(&*saved)
        {
            let _ = cache::atomic_write(&self.path, &bytes);
        }
        report.removed.clear();
        for asset in &mut report.assets {
            asset.notes.retain(|n| {
                !n.contains("shared texture cache hit") && !n.contains("shared cook cache hit")
            });
            if asset.outputs.iter().any(|o| o.ty == "og.Fracture")
                && !asset.notes.iter().any(|n| n.contains("reused prefracture"))
            {
                asset
                    .notes
                    .push("fracture: inputs unchanged, reused prefracture".into());
            }
            for output in &mut asset.outputs {
                output.cooked = false;
                output.written = false;
                output.ms = 0.0;
                output.start_ms = 0.0;
                output.worker = 0;
            }
        }
        Some(report)
    }

    pub fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        let before = stat(path)?;
        let bytes = std::fs::read(path)?;
        // An entry already there under this stat keeps its hash: a stat that
        // is remembered is proof the bytes are the ones it was taken from.
        // The lock is held for the lookup alone: files are read and hashed
        // from many threads at once.
        let known = self
            .saved
            .lock()
            .expect("index lock")
            .entries
            .get(path)
            .is_some_and(|entry| entry.stat == before);
        // A racy stat is not remembered, so an entry's stat is always proof.
        if !known && self.clock.is_some_and(|clock| !before.racy(clock)) && stat(path)? == before {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            self.saved
                .lock()
                .expect("index lock")
                .entries
                .insert(path.to_owned(), Entry { stat: before, hash });
        }
        Ok(bytes)
    }

    pub fn content_key(&self) -> Option<String> {
        // The files outside the project this cook read (style packs,
        // built-in documents) key it too; an unsettled one keys nothing.
        let external = match &*self.external.lock().expect("index lock") {
            External::Read(read) => read.clone(),
            External::Kept => self.saved.lock().expect("index lock").external.clone(),
            External::Unsettled => return None,
        };
        let mut content = Vec::new();
        // Only engine files actually read by the cook (in `external`),
        // not every candidate watched by the import resolver, key actions.
        let project = self.inputs.as_ref()?.iter().filter(|(path, _)| {
            path.starts_with(&self.root)
                || self
                    .engine
                    .as_ref()
                    .is_none_or(|engine| !path.starts_with(engine))
        });
        for (path, expected) in project.chain(&external) {
            let known = self
                .saved
                .lock()
                .expect("index lock")
                .entries
                .get(path)
                .filter(|entry| &entry.stat == expected)
                .map(|entry| entry.hash.clone());
            let hash = match known {
                Some(hash) => hash,
                None => blake3::hash(&self.read(path).ok()?).to_hex().to_string(),
            };
            // An input outside the project (the engine's UI manifest, the
            // motion model, a style pack's file) by its whole path.
            let name = path.strip_prefix(&self.root).unwrap_or(path);
            content.push((name.to_string_lossy().into_owned(), hash));
        }
        Some(cache::key(
            &[],
            "project-inputs",
            &[&serde_json::to_vec(&content).ok()?],
        ))
    }

    /// Cache both a clean bill of health and a concrete diagnostic. Never
    /// keep an inspection error or hold the index lock during inspection.
    /// The source hash includes the glTF's external files (stage::source_hash).
    pub(super) fn mesh_warning(
        &self,
        file: &Path,
        source: u64,
        inspect: impl FnOnce() -> Result<Option<String>, String>,
    ) -> Result<Option<String>, String> {
        let engine = og_core::build_identity::engine();
        if let Some(check) = self.saved.lock().expect("index lock").mesh_checks.get(file)
            && check.engine == engine
            && check.source == source
        {
            return Ok(check.warning.clone());
        }
        let warning = inspect()?;
        self.saved.lock().expect("index lock").mesh_checks.insert(
            file.to_owned(),
            MeshCheck {
                engine: engine.to_owned(),
                source,
                warning: warning.clone(),
            },
        );
        Ok(warning)
    }

    /// Checkpoint only if the inputs stayed stable throughout the cook.
    pub fn save(&self, report: &Report, before_code: BeforeCode) {
        let mut saved = self.saved.lock().expect("index lock");
        saved.report = None;
        saved.before_code = None;
        // The clock comes before the outputs' stats here: nothing reads an
        // output again, so a rewrite between the two must show in the stat.
        if report.ok()
            && let Some(before) = &self.inputs
            && inputs(&self.root, &self.code, self.engine.as_deref())
                .ok()
                .as_ref()
                == Some(before)
            && let Some(clock) = clock(&self.root)
            && let Ok(outputs) = outputs(&self.root, self.engine.is_some())
            && let Ok(mut racy) = racy(&outputs, clock)
            && let Some(external) = match &*self.external.lock().expect("index lock") {
                External::Kept => Some(saved.external.clone()),
                External::Read(read) => Some(read.clone()),
                External::Unsettled => None,
            }
        {
            racy.extend(self.racy.clone());
            saved.external = external;
            saved.options.clone_from(&self.options);
            saved.video_tools = video_tools(report);
            saved.headers = headers(report);
            saved
                .mesh_checks
                .retain(|file, _| before.contains_key(&self.root.join(file)));
            saved.inputs.clone_from(before);
            saved.racy = racy;
            saved.outputs = outputs;
            saved.report = Some(report.clone());
            saved.before_code = Some(before_code);
        }
        self.persist(&saved);
    }

    /// A preview can memoize a model's inspection, but it has not
    /// validated a whole-project checkpoint.
    pub fn save_preview(&self) {
        let mut saved = self.saved.lock().expect("index lock");
        saved.report = None;
        saved.before_code = None;
        self.persist(&saved);
    }

    fn persist(&self, saved: &Saved) {
        if let Ok(bytes) = serde_json::to_vec(saved) {
            let _ = cache::atomic_write(&self.path, &bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_checks_reuse_success_only_for_the_same_file_and_source() {
        let root = PathBuf::from("absent-project");
        let idx = Index::open(&root, &CookOptions::default());
        let path = Path::new("assets/railing.gltf");
        let check = |hash, value| idx.mesh_warning(path, hash, || value);
        assert_eq!(check(1, Ok(None)), Ok(None));
        assert_eq!(check(1, Err("repeated".into())), Ok(None));
        assert!(check(2, Err("not available".into())).is_err());
        let note = Some("mesh: 3 duplicateTriangles".to_owned());
        assert_eq!(check(2, Ok(note.clone())), Ok(note.clone()));
        assert_eq!(check(2, Ok(None)), Ok(note));
        let other = Path::new("assets/replacement.gltf");
        assert_eq!(idx.mesh_warning(other, 2, || Ok(None)), Ok(None));
        idx.saved
            .lock()
            .unwrap()
            .mesh_checks
            .get_mut(path)
            .unwrap()
            .engine = "other build".into();
        assert_eq!(check(2, Ok(None)), Ok(None));
    }
}
