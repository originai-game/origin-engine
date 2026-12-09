//! Surface response matrix: maps `(surface_tag, event_kind)` to VFX, audio,
//! decal, and AI noise loudness without hardcoding game assets in the engine.

use og_core::Result;
use og_core::bytes::{ByteReader, ByteWriter};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceResponse {
    pub vfx: String,
    pub sound: String,
    pub decal: String,
    pub loudness: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceMatrix {
    /// `(surface_tag, event_kind)` -> response
    entries: BTreeMap<(u32, u32), SurfaceResponse>,
}

impl SurfaceMatrix {
    pub fn define(&mut self, surface_tag: u32, event_kind: u32, response: SurfaceResponse) {
        self.entries.insert((surface_tag, event_kind), response);
    }

    /// Resolves `(surface_tag, event_kind)`, falling back to `(0, event_kind)` default if set.
    pub fn resolve(&self, surface_tag: u32, event_kind: u32) -> Option<&SurfaceResponse> {
        self.entries
            .get(&(surface_tag, event_kind))
            .or_else(|| self.entries.get(&(0, event_kind)))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        w.u32(self.entries.len() as u32);
        for (&(surface_tag, event_kind), r) in &self.entries {
            w.u32(surface_tag);
            w.u32(event_kind);
            w.str(&r.vfx);
            w.str(&r.sound);
            w.str(&r.decal);
            w.f32(r.loudness);
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        let mut entries = BTreeMap::new();
        for _ in 0..r.u32()? {
            let surface_tag = r.u32()?;
            let event_kind = r.u32()?;
            let vfx = r.string()?;
            let sound = r.string()?;
            let decal = r.string()?;
            let loudness = r.f32()?;
            entries.insert(
                (surface_tag, event_kind),
                SurfaceResponse {
                    vfx,
                    sound,
                    decal,
                    loudness,
                },
            );
        }
        Ok(Self { entries })
    }
}
