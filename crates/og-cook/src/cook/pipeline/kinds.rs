//! The kinds of source each system's module declares, and the one table
//! the pipeline reaches them through: the scan classifies a file by a
//! kind's extensions, planning calls its `plan`, and each output it plans
//! carries a [`Job`] that cooks it.
//!
//! Adding a system is its module (its kinds, plans and jobs) and its line
//! in [`SYSTEMS`].

use super::*;

/// What a system's module declares about one kind of source it cooks.
pub(crate) struct KindDef {
    /// Its name in reports and messages.
    pub(crate) name: &'static str,
    /// The file extensions it claims (lower case, without the dot).
    pub(crate) extensions: &'static [&'static str],
    /// Its cook reads only a source's bytes and the options, never where
    /// the source is: its action hashes the extension, not the path.
    pub(crate) by_content: bool,
    /// A streaming group may hold it.
    pub(crate) streams: bool,
    /// Plans a source's outputs, each with its stamp and job.
    pub(in crate::cook) plan: PlanFn,
}

/// A kind's planner: the outputs of a source, each with its stamp and work.
pub(in crate::cook) type PlanFn =
    for<'a> fn(&Cx<'a>, &mut PlanState, &'a Source, [u8; 8], &mut Vec<Out<'a>>);

/// A kind is its declaration: two are the same kind when they are the same
/// static.
impl PartialEq for KindDef {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for KindDef {}

impl fmt::Debug for KindDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// What cooking an output reads beside its own work.
pub(crate) struct Exec<'a> {
    pub(crate) options: &'a CookOptions,
    pub(crate) schemas: &'a BTreeMap<String, Schema>,
    pub(crate) known: &'a BTreeSet<String>,
    pub(crate) prefab_texts: &'a BTreeMap<String, std::sync::Arc<scene::Document>>,
    pub(crate) budgets: &'a stats::Budgets,
}

/// A planned output's work, cooked by the system that planned it: the
/// blob and the cook's notes.
pub(crate) trait Job: Send + Sync {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError>;

    /// Explicit shared action-cache key (no implicit `Action::Project` default).
    fn action(&self) -> ActionKey;

    /// The outputs only its cook can name, each as its plan would have
    /// planned it had it known (a model's LOD surfaces, which its cook
    /// charts): asked once it has cooked, and cooked in a round of their
    /// own (`plan::derive`). None for an output whose plan named them all.
    fn derived<'a>(&self, _: &Exec) -> Result<Vec<Out<'a>>, CookError>
    where
        Self: 'a,
    {
        Ok(Vec::new())
    }

    /// How much work its cook is beside the others', for the order and
    /// the threads `execute` gives it: a texture's encode
    /// (`texture::encode_cost`), 0 for work that is short or of no known
    /// size. Never changes what is cooked.
    fn cost(&self, _: &CookOptions) -> u64 {
        0
    }
}

/// Explicit shared action-cache key (replaces legacy `Action::Project` default).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ActionKey {
    /// Pure single-input content-addressed action (textures, audio, fonts, standalone models).
    Content { blake3: [u8; 32], is_texture: bool },
    /// Explicit multi-input content-addressed set (`(role_hash, content_blake3)`),
    /// sorted by role hash so cross-project and unrelated-file edits hit shared cache.
    InputSet {
        entries: Vec<(u64, [u8; 32])>,
        is_texture: bool,
    },
    /// Output is never shared in the global action cache.
    Never,
}

impl ActionKey {
    /// Content-addressed key for a single byte payload.
    pub(crate) fn content(bytes: &[u8], is_texture: bool) -> Self {
        Self::Content {
            blake3: *blake3::hash(bytes).as_bytes(),
            is_texture,
        }
    }

    /// Content-addressed key for an explicit set of `(role_name, bytes)` inputs.
    pub(crate) fn input_set(parts: &[(&str, &[u8])], is_texture: bool) -> Self {
        let mut entries: Vec<(u64, [u8; 32])> = parts
            .iter()
            .map(|(role, data)| {
                let mut h = og_core::hash::StableHasher::new();
                h.write_str(role);
                (h.finish(), *blake3::hash(data).as_bytes())
            })
            .collect();
        entries.sort_unstable();
        Self::InputSet {
            entries,
            is_texture,
        }
    }

    /// Convenience key for a source-scoped job whose full semantic inputs are
    /// covered by its source bytes + output stamp.
    pub(crate) fn source(s: &Source, is_texture: bool) -> Self {
        Self::input_set(
            &[("source", &s.bytes), ("rel", s.rel.as_bytes())],
            is_texture,
        )
    }

    #[inline]
    pub(crate) fn is_texture(&self) -> bool {
        match self {
            Self::Content { is_texture, .. } | Self::InputSet { is_texture, .. } => *is_texture,
            Self::Never => false,
        }
    }
}

/// Every system's kinds, one line a system.
pub(crate) static SYSTEMS: &[&[&KindDef]] = &[
    animgraph::KINDS,
    behaviour::KINDS,
    story::KINDS,
    strings::KINDS,
    table::KINDS,
    field::KINDS,
    navmesh::KINDS,
    terrain::KINDS,
    district::KINDS,
    lightmap::KINDS,
    environment::KINDS,
    timeline::KINDS,
    icons::KINDS,
    font_pack::KINDS,
    look::KINDS,
    effect::KINDS,
    effect_texture::KINDS,
    vfx::KINDS,
    shader_check::KINDS,
    anim::KINDS,
    tilemap::KINDS,
    rig2d::KINDS,
    flipbook::KINDS,
    ui_packs::KINDS,
    ui_layouts::KINDS,
    video::KINDS,
    texture_array::KINDS,
    font::KINDS,
    scene::KINDS,
    audio::KINDS,
    sfx::KINDS,
    texture::KINDS,
    model::KINDS,
];

pub(in crate::cook) fn kinds() -> impl Iterator<Item = &'static KindDef> {
    SYSTEMS.iter().flat_map(|s| s.iter().copied())
}

/// The registered kind that claims a file extension.
pub(crate) fn by_extension(ext: &str) -> Option<Kind> {
    kinds().find(|k| k.extensions.contains(&ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scan takes the first kind that claims a file: two kinds claiming
    /// one extension would leave the later one unreachable.
    #[test]
    fn no_two_kinds_claim_one_extension() {
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for k in kinds() {
            for claim in k.extensions {
                if let Some(other) = seen.insert(claim, k.name) {
                    panic!("{claim:?} is claimed by {other} and {}", k.name);
                }
            }
        }
        assert!(seen.contains_key("glb"));
        assert_eq!(by_extension("glb").map(|k| k.name), Some(seen["glb"]));
    }
}
