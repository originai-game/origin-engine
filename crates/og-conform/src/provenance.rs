//! Stage 4 non-publish `AssetProvenance` sidecar (`.og/cook/provenance.ogb`).
//!
//! Records opaque generator tags, source BLAKE3, brief BLAKE3, and cook area
//! revision for traceability during development; automatically stripped on publish.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Non-publish provenance record for one conformed asset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetProvenance {
    pub asset_id: String,
    pub source_blake3: String,
    pub brief_blake3: Option<String>,
    /// Opaque tag passed through by an external caller; the engine never parses
    /// or validates platform or model names.
    pub generator_tag: Option<String>,
    pub normalized_by_cook_area: String,
}

/// Deterministic ordered collection of provenance records persisted to
/// `.og/cook/provenance.ogb` (never shipped in publish bundles).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceStore {
    pub records: BTreeMap<String, AssetProvenance>,
}

impl ProvenanceStore {
    pub fn record(&mut self, entry: AssetProvenance) {
        self.records.insert(entry.asset_id.clone(), entry);
    }

    pub fn get(&self, asset_id: &str) -> Option<&AssetProvenance> {
        self.records.get(asset_id)
    }

    pub fn remove(&mut self, asset_id: &str) -> Option<AssetProvenance> {
        self.records.remove(asset_id)
    }

    /// Encodes all provenance records into a deterministic binary byte stream.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"OGPV\x01\x00\x00\x00");
        out.extend_from_slice(&(self.records.len() as u32).to_le_bytes());
        for rec in self.records.values() {
            write_str(&mut out, &rec.asset_id);
            write_str(&mut out, &rec.source_blake3);
            write_opt_str(&mut out, rec.brief_blake3.as_deref());
            write_opt_str(&mut out, rec.generator_tag.as_deref());
            write_str(&mut out, &rec.normalized_by_cook_area);
        }
        out
    }

    /// Decodes provenance records from [`Self::to_bytes`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || &bytes[..8] != b"OGPV\x01\x00\x00\x00" {
            return Err("invalid provenance header".into());
        }
        let count = u32::from_le_bytes(bytes[8..12].try_into().expect("4 bytes")) as usize;
        let mut cursor = 12usize;
        let mut records = BTreeMap::new();
        for _ in 0..count {
            let asset_id = read_str(bytes, &mut cursor)?;
            let source_blake3 = read_str(bytes, &mut cursor)?;
            let brief_blake3 = read_opt_str(bytes, &mut cursor)?;
            let generator_tag = read_opt_str(bytes, &mut cursor)?;
            let normalized_by_cook_area = read_str(bytes, &mut cursor)?;
            records.insert(
                asset_id.clone(),
                AssetProvenance {
                    asset_id,
                    source_blake3,
                    brief_blake3,
                    generator_tag,
                    normalized_by_cook_area,
                },
            );
        }
        Ok(Self { records })
    }
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn write_opt_str(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        Some(v) => {
            out.push(1);
            write_str(out, v);
        }
        None => out.push(0),
    }
}

fn read_str(bytes: &[u8], cursor: &mut usize) -> Result<String, String> {
    let len_bytes = bytes
        .get(*cursor..*cursor + 4)
        .ok_or_else(|| "truncated string length".to_string())?;
    let len = u32::from_le_bytes(len_bytes.try_into().expect("4 bytes")) as usize;
    *cursor += 4;
    let slice = bytes
        .get(*cursor..*cursor + len)
        .ok_or_else(|| "truncated string payload".to_string())?;
    *cursor += len;
    std::str::from_utf8(slice)
        .map(str::to_string)
        .map_err(|_| "invalid UTF-8 in provenance".into())
}

fn read_opt_str(bytes: &[u8], cursor: &mut usize) -> Result<Option<String>, String> {
    let flag = *bytes
        .get(*cursor)
        .ok_or_else(|| "truncated optional flag".to_string())?;
    *cursor += 1;
    match flag {
        0 => Ok(None),
        1 => read_str(bytes, cursor).map(Some),
        _ => Err("invalid optional flag in provenance".into()),
    }
}
