//! Zero-copy relative pointer primitives for `.ogb` table rows.
//!
//! Table rows in `.ogb` are fixed-size `bytemuck::Pod` structs so they can be
//! viewed in place. Variable-length strings and nested lists live in dedicated
//! sections addressed by these 8-byte `Pod` handles:
//! - [`StrRef`] addresses a UTF-8 slice in a string pool section (`"strings"`).
//! - [`OptStrRef`] distinguishes absent (`None`) from empty (`Some("")`).
//! - [`SliceRef`] addresses a contiguous `[first .. first + count]` range of
//!   rows in another typed table section.

use crate::{Blob, BlobError};
use std::collections::BTreeMap;

/// The conventional string pool section name for [`StrRef`] / [`OptStrRef`].
pub const STRINGS_SECTION: &str = "strings";

/// A UTF-8 string slice `(offset, len)` inside a blob's string pool section.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, bytemuck::Pod, bytemuck::Zeroable)]
pub struct StrRef {
    pub offset: u32,
    pub len: u32,
}

impl StrRef {
    pub const EMPTY: StrRef = StrRef { offset: 0, len: 0 };

    pub const fn new(offset: u32, len: u32) -> StrRef {
        StrRef { offset, len }
    }

    pub const fn is_empty(self) -> bool {
        self.len == 0
    }
}

/// An optional UTF-8 string reference. `offset == u32::MAX && len == 0` is
/// `None`; every other value is `Some(StrRef { offset, len })`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, bytemuck::Pod, bytemuck::Zeroable)]
pub struct OptStrRef {
    pub offset: u32,
    pub len: u32,
}

impl Default for OptStrRef {
    fn default() -> Self {
        Self::NONE
    }
}

impl OptStrRef {
    pub const NONE: OptStrRef = OptStrRef {
        offset: u32::MAX,
        len: 0,
    };

    pub const fn some(r: StrRef) -> OptStrRef {
        OptStrRef {
            offset: r.offset,
            len: r.len,
        }
    }

    pub const fn is_none(self) -> bool {
        self.offset == u32::MAX && self.len == 0
    }

    pub const fn is_some(self) -> bool {
        !self.is_none()
    }

    pub const fn as_str_ref(self) -> Option<StrRef> {
        if self.is_none() {
            None
        } else {
            Some(StrRef {
                offset: self.offset,
                len: self.len,
            })
        }
    }
}

/// A contiguous sub-slice `[first .. first + count]` of rows in another typed
/// table section of the same blob.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SliceRef {
    pub first: u32,
    pub count: u32,
}

impl SliceRef {
    pub const EMPTY: SliceRef = SliceRef { first: 0, count: 0 };

    pub const fn new(first: u32, count: u32) -> SliceRef {
        SliceRef { first, count }
    }

    pub const fn is_empty(self) -> bool {
        self.count == 0
    }

    pub const fn len(self) -> usize {
        self.count as usize
    }
}

/// Deterministic, deduplicating UTF-8 string pool builder for `.ogb` blobs.
/// Identical push sequences produce byte-identical pools.
#[derive(Clone, Debug, Default)]
pub struct StringPool {
    bytes: Vec<u8>,
    interned: BTreeMap<String, StrRef>,
}

impl StringPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Interns `s` and returns its [`StrRef`].
    pub fn push(&mut self, s: &str) -> StrRef {
        if s.is_empty() {
            return StrRef::EMPTY;
        }
        if let Some(&r) = self.interned.get(s) {
            return r;
        }
        let offset = u32::try_from(self.bytes.len()).expect("string pool exceeds 4 GiB");
        let len = u32::try_from(s.len()).expect("string exceeds 4 GiB");
        assert!(
            offset != u32::MAX,
            "string pool offset reached OptStrRef sentinel"
        );
        self.bytes.extend_from_slice(s.as_bytes());
        let r = StrRef { offset, len };
        self.interned.insert(s.to_owned(), r);
        r
    }

    /// Interns an optional string.
    pub fn push_opt(&mut self, s: Option<&str>) -> OptStrRef {
        match s {
            None => OptStrRef::NONE,
            Some(text) => OptStrRef::some(self.push(text)),
        }
    }

    /// Pushes a sequence of items into `rows` and returns the resulting [`SliceRef`].
    pub fn slice_push<T>(rows: &mut Vec<T>, iter: impl IntoIterator<Item = T>) -> SliceRef {
        let first = u32::try_from(rows.len()).expect("table exceeds 4G rows");
        rows.extend(iter);
        let count = u32::try_from(rows.len() - first as usize).expect("slice exceeds 4G rows");
        SliceRef { first, count }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

impl<'a> Blob<'a> {
    /// Resolves `r` as a UTF-8 string slice inside `section`.
    pub fn str_from(&self, section: &str, r: StrRef) -> Result<&'a str, BlobError> {
        if r.len == 0 {
            if r.offset == 0 {
                return Ok("");
            }
            let raw = self.raw(section)?;
            if r.offset as usize <= raw.len() {
                return Ok("");
            }
            return Err(BlobError::Malformed {
                path: self.path.clone(),
                reason: format!(
                    "section '{section}': string ref {}..{} runs past {} bytes",
                    r.offset,
                    r.offset,
                    raw.len()
                ),
            });
        }
        let raw = self.raw(section)?;
        let start = r.offset as usize;
        let end = start
            .checked_add(r.len as usize)
            .filter(|&e| e <= raw.len())
            .ok_or_else(|| BlobError::Malformed {
                path: self.path.clone(),
                reason: format!(
                    "section '{section}': string ref {}+{} runs past {} bytes",
                    r.offset,
                    r.len,
                    raw.len()
                ),
            })?;
        std::str::from_utf8(&raw[start..end]).map_err(|_| BlobError::Malformed {
            path: self.path.clone(),
            reason: format!(
                "section '{section}': string ref {}+{} is not valid UTF-8",
                r.offset, r.len
            ),
        })
    }

    /// Resolves `r` in the standard `"strings"` section.
    pub fn str_ref(&self, r: StrRef) -> Result<&'a str, BlobError> {
        self.str_from(STRINGS_SECTION, r)
    }

    /// Resolves `r` as an optional UTF-8 string inside `section`.
    pub fn opt_str_from(&self, section: &str, r: OptStrRef) -> Result<Option<&'a str>, BlobError> {
        match r.as_str_ref() {
            None => Ok(None),
            Some(s) => self.str_from(section, s).map(Some),
        }
    }

    /// Resolves `r` as an optional UTF-8 string in `"strings"`.
    pub fn opt_str_ref(&self, r: OptStrRef) -> Result<Option<&'a str>, BlobError> {
        self.opt_str_from(STRINGS_SECTION, r)
    }

    /// Resolves `r` as a bounds-checked sub-slice of `rows` loaded from `section`.
    pub fn slice_of<'b, T>(
        &self,
        section: &str,
        rows: &'b [T],
        r: SliceRef,
    ) -> Result<&'b [T], BlobError> {
        let start = r.first as usize;
        let end = start
            .checked_add(r.count as usize)
            .filter(|&e| e <= rows.len())
            .ok_or_else(|| BlobError::Malformed {
                path: self.path.clone(),
                reason: format!(
                    "section '{section}': slice ref {}+{} runs past {} rows",
                    r.first,
                    r.count,
                    rows.len()
                ),
            })?;
        Ok(&rows[start..end])
    }
}
