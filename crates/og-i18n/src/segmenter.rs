//! ICU's word-segmentation dictionaries, loaded at run time: Chinese and
//! Japanese (`cjdict`, about 2 MB) and Thai, Lao, Khmer and Burmese
//! (`thaidict`, `laodict`, `khmerdict`, `burmesedict`, about 1 MB
//! together), which UAX #14 and #29 leave to a dictionary because these
//! scripts are written without spaces. The engine links none of them: the
//! cook copies a dictionary out of ICU's compiled data ([`compiled`]) into
//! an output of a font pack (`<pack>#<dictionary>`, which its index lists)
//! for each shipped locale that needs it (docs/ui.md §3.4), and the runtime
//! installs it once it has landed ([`SegmenterRegistry::install_dictionary`]
//! or [`install`]).
//!
//! Dictionaries and segmenters are owned by an instance-scoped
//! [`SegmenterRegistry`] (`Arc<SegmenterRegistry>`) with owned `ZeroVec`
//! buffers — zero `Box::leak`. Dropping a registry releases all dictionary
//! and segmenter memory cleanly.

use icu_locale_core::LanguageIdentifier;
use icu_properties::props::Script;
use icu_provider::prelude::*;
use icu_segmenter::options::{
    LineBreakOptions, LineBreakStrictness, LineBreakWordOption, WordBreakInvariantOptions,
};
use icu_segmenter::provider::{
    DictionaryBreakData, SegmenterDictionaryAutoV2, SegmenterDictionaryExtendedV2,
};
use icu_segmenter::{LineSegmenter, LineSegmenterBorrowed, WordSegmenter, WordSegmenterBorrowed};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

/// ICU's dictionaries: (marker attribute, the languages that take it).
pub const DICTIONARIES: &[(&str, &[&str])] = &[
    ("cjdict", &["ja", "zh"]),
    ("thaidict", &["th"]),
    ("laodict", &["lo"]),
    ("khmerdict", &["km"]),
    ("burmesedict", &["my"]),
];

/// The dictionary a BCP 47 language tag's text is cut with, by its primary
/// subtag: `cjdict` for `ja` and `zh`, `thaidict` for `th` and so on.
pub fn dictionary_for(tag: &str) -> Option<&'static str> {
    let primary = tag
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    DICTIONARIES
        .iter()
        .find(|(_, langs)| langs.contains(&primary.as_str()))
        .map(|(attr, _)| *attr)
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct LineKey {
    strictness: Option<u8>,
    word_option: Option<u8>,
    content_locale: Option<String>,
}

impl LineKey {
    fn from_options(options: &LineBreakOptions<'_>) -> Self {
        let strictness = options.strictness.map(|s| match s {
            LineBreakStrictness::Loose => 0,
            LineBreakStrictness::Normal => 1,
            LineBreakStrictness::Strict => 2,
            LineBreakStrictness::Anywhere => 3,
            _ => 4,
        });
        let word_option = options.word_option.map(|w| match w {
            LineBreakWordOption::Normal => 0,
            LineBreakWordOption::BreakAll => 1,
            LineBreakWordOption::KeepAll => 2,
            _ => 3,
        });
        let content_locale = options
            .content_locale
            .map(|l: &LanguageIdentifier| l.to_string());
        Self {
            strictness,
            word_option,
            content_locale,
        }
    }
}

struct SegmenterInner {
    /// Owned dictionary payloads — dropped cleanly when the registry drops (zero `Box::leak`).
    dictionaries: BTreeMap<&'static str, DictionaryBreakData<'static>>,
    word: Option<Arc<WordSegmenter>>,
    lines: BTreeMap<LineKey, Arc<LineSegmenter>>,
    /// Per-language hyphenation automata (ISO 639-1 -> compiled `.hyph` bytes).
    hyphenators: BTreeMap<String, Arc<[u8]>>,
}

impl SegmenterInner {
    fn new() -> Self {
        Self {
            dictionaries: BTreeMap::new(),
            word: None,
            lines: BTreeMap::new(),
            hyphenators: BTreeMap::new(),
        }
    }

    fn mask(&self) -> u8 {
        let mut m = 0u8;
        for (bit, &(attr, _)) in DICTIONARIES.iter().enumerate() {
            if self.dictionaries.contains_key(attr) {
                m |= 1u8 << bit;
            }
        }
        m
    }
}

/// Engine-scoped owner of ICU segmentation dictionaries, cached word/line
/// segmenters, and hyphenation automata. Dropping it frees all dictionary RAM
/// with zero `Box::leak`.
pub struct SegmenterRegistry {
    inner: RwLock<SegmenterInner>,
}

impl std::fmt::Debug for SegmenterRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.inner.read().map(|i| i.dictionaries.len()).unwrap_or(0);
        f.debug_struct("SegmenterRegistry")
            .field("dictionaries", &count)
            .finish()
    }
}

impl Default for SegmenterRegistry {
    fn default() -> Self {
        Self {
            inner: RwLock::new(SegmenterInner::new()),
        }
    }
}

impl SegmenterRegistry {
    /// Creates a new isolated registry instance.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Process-default registry used by legacy free-function callers (`og-text`, `og-ui-next`).
    pub fn global() -> &'static Arc<Self> {
        static GLOBAL: OnceLock<Arc<SegmenterRegistry>> = OnceLock::new();
        GLOBAL.get_or_init(Self::new)
    }

    /// Installs segmentation dictionary `attribute` from cooked bytes into this registry.
    pub fn install_dictionary(&self, attribute: &str, bytes: &[u8]) -> Result<(), String> {
        let Some(&(attr, _)) = DICTIONARIES.iter().find(|(a, _)| *a == attribute) else {
            return Err(format!("'{attribute}' is not a segmentation dictionary"));
        };
        let mut inner = self.inner.write().map_err(|e| e.to_string())?;
        if inner.dictionaries.contains_key(attr) {
            return Ok(());
        }
        let data = decode_owned(bytes)?;
        inner.dictionaries.insert(attr, data);
        inner.word = None;
        inner.lines.clear();
        Ok(())
    }

    /// Whether segmentation dictionary `attribute` is installed in this registry.
    pub fn has_dictionary(&self, attribute: &str) -> bool {
        self.inner
            .read()
            .is_ok_and(|i| i.dictionaries.contains_key(attribute))
    }

    /// Number of installed segmentation dictionaries.
    pub fn dictionary_count(&self) -> usize {
        self.inner.read().map(|i| i.dictionaries.len()).unwrap_or(0)
    }

    /// Whether this registry has a word dictionary covering `script`.
    pub fn has_word_dictionary(&self, script: Script) -> bool {
        let attr = match script {
            Script::Han | Script::Hiragana => "cjdict",
            Script::Thai => "thaidict",
            Script::Lao => "laodict",
            Script::Khmer => "khmerdict",
            Script::Myanmar => "burmesedict",
            _ => return false,
        };
        self.has_dictionary(attr)
    }

    /// Returns a cached owned UAX #29 word segmenter built with this registry's dictionaries.
    pub fn word(&self) -> Arc<WordSegmenter> {
        if let Ok(inner) = self.inner.read()
            && let Some(w) = &inner.word
        {
            return Arc::clone(w);
        }
        let Ok(mut inner) = self.inner.write() else {
            return Arc::new(
                WordSegmenter::new_for_non_complex_scripts(WordBreakInvariantOptions::default())
                    .static_to_owned(),
            );
        };
        if let Some(w) = &inner.word {
            return Arc::clone(w);
        }
        let mut s =
            WordSegmenter::new_for_non_complex_scripts(WordBreakInvariantOptions::default())
                .static_to_owned();
        if !inner.dictionaries.is_empty() {
            let _ = s.load_dictionary_unstable(&OwnedProvider(&inner.dictionaries));
        }
        let arc = Arc::new(s);
        inner.word = Some(Arc::clone(&arc));
        arc
    }

    /// Returns a cached owned UAX #14 line segmenter built with this registry's dictionaries.
    pub fn line(&self, options: LineBreakOptions<'_>) -> Arc<LineSegmenter> {
        let key = LineKey::from_options(&options);
        if let Ok(inner) = self.inner.read()
            && let Some(l) = inner.lines.get(&key)
        {
            return Arc::clone(l);
        }
        let Ok(mut inner) = self.inner.write() else {
            return Arc::new(LineSegmenter::new_for_non_complex_scripts(options).static_to_owned());
        };
        if let Some(l) = inner.lines.get(&key) {
            return Arc::clone(l);
        }
        let mut s = LineSegmenter::new_for_non_complex_scripts(options).static_to_owned();
        if !inner.dictionaries.is_empty() {
            let _ = s.load_dictionary_unstable(&OwnedProvider(&inner.dictionaries));
        }
        let arc = Arc::new(s);
        inner.lines.insert(key, Arc::clone(&arc));
        arc
    }

    /// Installs a compiled `.hyph` hyphenation automaton for BCP 47 `tag`.
    pub fn install_hyphenation(&self, tag: &str, dictionary: Arc<[u8]>) {
        if let Ok(mut inner) = self.inner.write() {
            inner
                .hyphenators
                .insert(crate::hyphenation::dictionary_language(tag), dictionary);
        }
    }

    /// Whether a hyphenation dictionary is installed for `tag`.
    pub fn has_hyphenation(&self, tag: &str) -> bool {
        self.inner.read().is_ok_and(|i| {
            i.hyphenators
                .contains_key(&crate::hyphenation::dictionary_language(tag))
        })
    }

    /// Borrows the installed hyphenation bytes for `tag`, if any.
    pub fn hyphenation_data(&self, tag: &str) -> Option<Arc<[u8]>> {
        self.inner
            .read()
            .ok()?
            .hyphenators
            .get(&crate::hyphenation::dictionary_language(tag))
            .cloned()
    }

    /// Hyphenates `text` using this registry's installed hyphenation automaton.
    pub fn hyphenate(
        &self,
        text: &str,
        tag: &str,
        word: usize,
        before: Option<usize>,
        after: Option<usize>,
    ) -> String {
        let Some(data) = self.hyphenation_data(tag) else {
            return text.to_owned();
        };
        crate::hyphenation::hyphenate_with_data(&data, text, tag, word, before, after)
    }

    /// Releases all installed dictionaries, cached segmenters, and hyphenators.
    pub fn clear(&self) {
        if let Ok(mut inner) = self.inner.write() {
            inner.dictionaries.clear();
            inner.word = None;
            inner.lines.clear();
            inner.hyphenators.clear();
        }
    }

    fn build_word_owned(&self) -> (u8, WordSegmenter) {
        let mut s =
            WordSegmenter::new_for_non_complex_scripts(WordBreakInvariantOptions::default())
                .static_to_owned();
        let mask = if let Ok(inner) = self.inner.read() {
            if !inner.dictionaries.is_empty() {
                let _ = s.load_dictionary_unstable(&OwnedProvider(&inner.dictionaries));
            }
            inner.mask()
        } else {
            0
        };
        (mask, s)
    }

    fn build_line_owned(&self, options: LineBreakOptions<'_>) -> (u8, LineSegmenter) {
        let mut s = LineSegmenter::new_for_non_complex_scripts(options).static_to_owned();
        let mask = if let Ok(inner) = self.inner.read() {
            if !inner.dictionaries.is_empty() {
                let _ = s.load_dictionary_unstable(&OwnedProvider(&inner.dictionaries));
            }
            inner.mask()
        } else {
            0
        };
        (mask, s)
    }
}

/// A dictionary's bytes as the cook writes them: a tag byte, then for 0
/// (a `Char16Trie`) its u16 trie little-endian, and for 1 (a `ZeroTrie`)
/// the alphabet's inversion list (a u32 count and as many u32s) and the
/// trie's bytes.
fn encode(data: &DictionaryBreakData<'_>) -> Vec<u8> {
    match data {
        DictionaryBreakData::Char16Trie(t) => {
            let mut out = vec![0];
            out.extend(t.data.iter().flat_map(u16::to_le_bytes));
            out
        }
        DictionaryBreakData::ZeroTrie { alphabet, trie } => {
            let list = alphabet.get_inversion_list_vec();
            let mut out = vec![1];
            out.extend(u32::try_from(list.len()).unwrap_or(0).to_le_bytes());
            out.extend(list.iter().flat_map(|v| v.to_le_bytes()));
            out.extend_from_slice(trie.as_bytes());
            out
        }
    }
}

/// Decodes dictionary bytes into a fully owned `DictionaryBreakData<'static>`
/// with zero `Box::leak`.
fn decode_owned(bytes: &[u8]) -> Result<DictionaryBreakData<'static>, String> {
    let bad = || "a segmentation dictionary is cut short or malformed".to_string();
    match bytes.split_first() {
        Some((0, data)) => {
            let (chunks, rem) = data.as_chunks::<2>();
            if !rem.is_empty() {
                return Err(bad());
            }
            let vals: Vec<u16> = chunks.iter().copied().map(u16::from_le_bytes).collect();
            let zv = zerovec::ZeroVec::alloc_from_slice(&vals);
            Ok(DictionaryBreakData::Char16Trie(
                icu_collections::char16trie::Char16Trie::new(zv),
            ))
        }
        Some((1, rest)) => {
            let n = rest
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .ok_or_else(bad)? as usize;
            let end = n
                .checked_mul(4)
                .and_then(|l| l.checked_add(4))
                .ok_or_else(bad)?;
            let list: Vec<u32> = rest
                .get(4..end)
                .ok_or_else(bad)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes(*c))
                .collect();
            let alphabet =
                icu_collections::codepointinvlist::CodePointInversionList::try_from_u32_inversion_list_slice(&list)
                    .map_err(|_| bad())?;
            let trie_vec = zerovec::ZeroVec::alloc_from_slice(&rest[end..]);
            Ok(DictionaryBreakData::ZeroTrie {
                alphabet,
                trie: zerotrie::ZeroTrieSimpleAscii::from_store(trie_vec),
            })
        }
        _ => Err(bad()),
    }
}

/// The bytes of ICU's compiled dictionary `attribute` (one of
/// [`DICTIONARIES`]), for the cook to ship. Only the cook calls it, so
/// only the cook links the compiled dictionaries.
pub fn compiled(attribute: &str) -> Option<Vec<u8>> {
    let attr = DataMarkerAttributes::try_from_str(attribute).ok()?;
    let request = DataRequest {
        id: DataIdentifierBorrowed::for_marker_attributes(attr),
        metadata: {
            let mut m = DataRequestMetadata::default();
            m.silent = true;
            m
        },
    };
    let baked = icu_segmenter::provider::Baked;
    if attribute == "cjdict" {
        let r: DataResponse<SegmenterDictionaryAutoV2> = baked.load(request).ok()?;
        Some(encode(r.payload.get()))
    } else {
        let r: DataResponse<SegmenterDictionaryExtendedV2> = baked.load(request).ok()?;
        Some(encode(r.payload.get()))
    }
}

/// Installs dictionary `attribute` into [`SegmenterRegistry::global`].
pub fn install(attribute: &str, bytes: &[u8]) -> Result<(), String> {
    SegmenterRegistry::global().install_dictionary(attribute, bytes)
}

/// Whether dictionary `attribute` is installed in [`SegmenterRegistry::global`].
pub fn installed(attribute: &str) -> bool {
    SegmenterRegistry::global().has_dictionary(attribute)
}

/// Owned dictionary data provider for ICU segmenters (zero `Box::leak`).
struct OwnedProvider<'a>(&'a BTreeMap<&'static str, DictionaryBreakData<'static>>);

impl OwnedProvider<'_> {
    fn get(&self, req: DataRequest<'_>) -> Result<DictionaryBreakData<'static>, DataError> {
        self.0
            .get(req.id.marker_attributes.as_str())
            .cloned()
            .ok_or(DataErrorKind::IdentifierNotFound.into_error())
    }
}

impl DataProvider<SegmenterDictionaryAutoV2> for OwnedProvider<'_> {
    fn load(&self, req: DataRequest) -> Result<DataResponse<SegmenterDictionaryAutoV2>, DataError> {
        Ok(DataResponse {
            metadata: Default::default(),
            payload: DataPayload::from_owned(self.get(req)?),
        })
    }
}

impl DataProvider<SegmenterDictionaryExtendedV2> for OwnedProvider<'_> {
    fn load(
        &self,
        req: DataRequest,
    ) -> Result<DataResponse<SegmenterDictionaryExtendedV2>, DataError> {
        Ok(DataResponse {
            metadata: Default::default(),
            payload: DataPayload::from_owned(self.get(req)?),
        })
    }
}

/// The word segmenter (UAX #29) with the dictionaries installed in
/// [`SegmenterRegistry::global`], backed by bounded static slots (zero `Box::leak`).
pub fn word() -> WordSegmenterBorrowed<'static> {
    static SLOTS: [OnceLock<WordSegmenter>; 32] = [const { OnceLock::new() }; 32];
    let reg = SegmenterRegistry::global();
    let mask = reg.inner.read().map(|i| i.mask()).unwrap_or(0);
    if mask == 0 {
        return WordSegmenter::new_for_non_complex_scripts(WordBreakInvariantOptions::default());
    }
    SLOTS[mask as usize]
        .get_or_init(|| reg.build_word_owned().1)
        .as_borrowed()
}

/// The line segmenter (UAX #14) for `options` with the dictionaries installed in
/// [`SegmenterRegistry::global`], backed by bounded static slots (zero `Box::leak`).
pub fn line(options: LineBreakOptions<'_>) -> LineSegmenterBorrowed<'static> {
    static SLOTS: [OnceLock<(u8, LineKey, LineSegmenter)>; 64] = [const { OnceLock::new() }; 64];
    let reg = SegmenterRegistry::global();
    let mask = reg.inner.read().map(|i| i.mask()).unwrap_or(0);
    if mask == 0 {
        return LineSegmenter::new_for_non_complex_scripts(options);
    }
    let key = LineKey::from_options(&options);
    for slot in &SLOTS {
        if let Some((m, k, seg)) = slot.get() {
            if *m == mask && *k == key {
                return seg.as_borrowed();
            }
        } else {
            let (_, built) = reg.build_line_owned(options);
            let _ = slot.set((mask, key.clone(), built));
            if let Some((m, k, seg)) = slot.get()
                && *m == mask
                && *k == key
            {
                return seg.as_borrowed();
            }
        }
    }
    LineSegmenter::new_for_non_complex_scripts(options)
}

/// Whether the installed dictionaries cut `script`'s words (Parley applies
/// UAX #29's WB999 to the runs of a script none covers).
pub fn has_word_dictionary(script: Script) -> bool {
    SegmenterRegistry::global().has_word_dictionary(script)
}
