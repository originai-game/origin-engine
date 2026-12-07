//! The web fallback's AV1 decoder (G3-2): og-video's rav1d as a WASI
//! reactor with a C ABI the decoder Worker calls
//! (`packages/engine/src/web/video-decoder.ts`). One thread: a page that is
//! not cross-origin isolated has no shared memory for more.
//!
//! The Worker allocates a unit in the module's memory (`og_av1_alloc`),
//! decodes it (`og_av1_decode`), and copies the picture out of
//! `og_av1_picture` (packed I420: Y, then U and V at half size, BT.709
//! limited range), which it wraps in a `VideoFrame` the browser converts
//! and copies to the stream texture on the GPU.

use og_video::decode::{Decoder, Planes};
use std::sync::Arc;

struct SlotEntry<T> {
    generation: u16,
    value: Option<T>,
}

/// Generational free-list slot table with packed `u32` handles:
/// `((generation as u32) << 16) | ((index as u32) + 1)`.
/// Handle `0` is always invalid; closed slots recycle without unbounded `Vec`
/// growth and reject stale handles from earlier generations.
struct SlotTable<T> {
    slots: Vec<SlotEntry<T>>,
    free: Vec<u16>,
}

impl<T> SlotTable<T> {
    const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    fn insert(&mut self, value: T) -> u32 {
        if let Some(idx) = self.free.pop() {
            let entry = &mut self.slots[idx as usize];
            entry.value = Some(value);
            return ((entry.generation as u32) << 16) | (u32::from(idx) + 1);
        }
        let Ok(idx) = u16::try_from(self.slots.len()) else {
            return 0;
        };
        if idx == u16::MAX {
            // Index + 1 must fit in the low 16 bits (1..=65535).
            return 0;
        }
        self.slots.push(SlotEntry {
            generation: 0,
            value: Some(value),
        });
        u32::from(idx) + 1
    }

    fn decode(h: u32) -> Option<(usize, u16)> {
        let low = h & 0xFFFF;
        let idx = (low as usize).checked_sub(1)?;
        let generation = (h >> 16) as u16;
        Some((idx, generation))
    }

    fn get_mut(&mut self, h: u32) -> Option<&mut T> {
        let (idx, generation) = Self::decode(h)?;
        let entry = self.slots.get_mut(idx)?;
        if entry.generation != generation {
            return None;
        }
        entry.value.as_mut()
    }

    fn remove(&mut self, h: u32) -> bool {
        let Some((idx, generation)) = Self::decode(h) else {
            return false;
        };
        let Some(entry) = self.slots.get_mut(idx) else {
            return false;
        };
        if entry.generation != generation || entry.value.is_none() {
            return false;
        }
        entry.value = None;
        entry.generation = entry.generation.wrapping_add(1);
        self.free.push(idx as u16);
        true
    }
}

/// The module's decoders, by generational handle.
struct State {
    decoders: SlotTable<(Decoder, Option<Arc<Planes>>)>,
}

static mut STATE: State = State {
    decoders: SlotTable::new(),
};

#[allow(static_mut_refs)]
fn state() -> &'static mut State {
    // SAFETY: the module runs on one thread (the decoder Worker) and no
    // export re-enters another.
    unsafe { &mut STATE }
}

fn slot(h: u32) -> Option<&'static mut (Decoder, Option<Arc<Planes>>)> {
    state().decoders.get_mut(h)
}

/// `len` bytes for a unit, freed with [`og_av1_free`].
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_alloc(len: usize) -> *mut u8 {
    let mut v = vec![0u8; len].into_boxed_slice();
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Frees what [`og_av1_alloc`] answered.
///
/// # Safety
/// `ptr` and `len` are an allocation of [`og_av1_alloc`], freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_av1_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: the caller's contract.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

/// A new decoder's handle, 0 when rav1d refuses or slots are exhausted.
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_open() -> u32 {
    match Decoder::new(1) {
        Ok(d) => state().decoders.insert((d, None)),
        Err(_) => 0,
    }
}

/// Closes a decoder and returns its slot to the free list.
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_close(h: u32) {
    state().decoders.remove(h);
}

/// Forgets the frames a decoder holds (before a key frame elsewhere).
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_flush(h: u32) {
    if let Some((d, out)) = slot(h) {
        d.flush();
        *out = None;
    }
}

/// Decodes one temporal unit: 1 when it shows a picture (read it with
/// [`og_av1_picture`]), 0 when it shows none, -1 on an error.
///
/// # Safety
/// `ptr` and `len` are bytes of this module's memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_av1_decode(h: u32, ptr: *const u8, len: usize) -> i32 {
    let Some((d, out)) = slot(h) else { return -1 };
    if ptr.is_null() && len > 0 {
        return -1;
    }
    let unit = if len == 0 {
        &[]
    } else {
        // SAFETY: the caller's contract (`ptr` is non-null and `len > 0`).
        unsafe { std::slice::from_raw_parts(ptr, len) }
    };
    match d.decode_planes(unit) {
        Ok(Some(p)) => {
            *out = Some(p);
            1
        }
        Ok(None) => 0,
        Err(_) => -1,
    }
}

/// The last picture's packed I420 bytes (null before one).
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_picture(h: u32) -> *const u8 {
    slot(h)
        .and_then(|(_, p)| p.as_ref())
        .map_or(std::ptr::null(), |p| p.i420.as_ptr())
}

/// The last picture's width.
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_width(h: u32) -> u32 {
    slot(h).and_then(|(_, p)| p.as_ref()).map_or(0, |p| p.width)
}

/// The last picture's height.
#[unsafe(no_mangle)]
pub extern "C" fn og_av1_height(h: u32) -> u32 {
    slot(h)
        .and_then(|(_, p)| p.as_ref())
        .map_or(0, |p| p.height)
}

#[cfg(test)]
mod tests {
    use super::SlotTable;

    #[test]
    fn slot_table_reuses_closed_slots_without_unbounded_growth() {
        let mut table = SlotTable::new();
        let mut prev = 0u32;
        for i in 0..1024u32 {
            let h = table.insert(i);
            assert_ne!(h, 0);
            assert_ne!(h, prev, "reused slot must advance generation");
            assert_eq!(table.get_mut(h), Some(&mut { i }));
            assert!(table.remove(h));
            assert!(!table.remove(h), "double close must be ignored");
            assert_eq!(table.get_mut(h), None);
            prev = h;
        }
        assert_eq!(
            table.slots.len(),
            1,
            "repeated open/close cycles must recycle slot 0"
        );
    }

    #[test]
    fn slot_table_rejects_stale_and_zero_handles() {
        let mut table = SlotTable::new();
        assert_eq!(table.get_mut(0), None);
        assert!(!table.remove(0));

        let h1 = table.insert(10u32);
        let h2 = table.insert(20u32);
        assert!(table.remove(h1));

        let h3 = table.insert(30u32);
        assert_eq!(h3 & 0xFFFF, h1 & 0xFFFF, "must reuse freed index");
        assert_ne!(h3 >> 16, h1 >> 16, "must bump generation on reuse");
        assert_eq!(table.get_mut(h1), None, "stale handle must never alias h3");
        assert!(!table.remove(h1), "stale close must never remove h3");
        assert_eq!(table.get_mut(h3), Some(&mut 30u32));
        assert_eq!(table.get_mut(h2), Some(&mut 20u32));
    }
}
