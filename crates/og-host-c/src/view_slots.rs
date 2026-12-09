//! Safe `u32` view-slot table for `og-host-c`.
//!
//! Raw 64-bit native pointers cannot safely round-trip through IEEE-754 `f64`
//! (`2^53 - 1` limit) on ARM64 TBI or x86-64 LA57 systems. Instead, every live
//! borrowed column slice is registered in [`ViewSlotTable`] under a 1-based
//! `u32` slot ID (always exact in both `u32` and `f64`), and resolved natively
//! via [`og_c_view_slice`] or [`og_c_column`].

use std::cell::RefCell;
use std::collections::HashMap;

/// C-ABI descriptor returned by [`og_c_view_slice`].
/// A null `ptr` indicates an invalid or invalidated slot.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CViewSlice {
    pub ptr: *mut u8,
    pub len: u32,
    pub writable: u8,
}

impl CViewSlice {
    pub const EMPTY: Self = Self {
        ptr: std::ptr::null_mut(),
        len: 0,
        writable: 0,
    };
}

#[derive(Clone, Copy, Debug)]
struct ViewSlot {
    ptr: *mut u8,
    len: usize,
    writable: bool,
}

#[derive(Default)]
pub(crate) struct ViewSlotTable {
    slots: Vec<Option<ViewSlot>>,
    by_key: HashMap<(usize, usize, bool), u32>,
}

impl ViewSlotTable {
    pub(crate) fn alloc(
        &mut self,
        ptr: *mut u8,
        len: usize,
        writable: bool,
    ) -> Result<u32, String> {
        if u32::try_from(len).is_err() {
            return Err("column length exceeds uint32".into());
        }
        let key = (ptr as usize, len, writable);
        if let Some(&slot_id) = self.by_key.get(&key) {
            return Ok(slot_id);
        }
        let slot = ViewSlot { ptr, len, writable };
        self.slots.push(Some(slot));
        let slot_id =
            u32::try_from(self.slots.len()).map_err(|_| "view slot table exhausted".to_string())?;
        self.by_key.insert(key, slot_id);
        Ok(slot_id)
    }

    pub(crate) fn get(&self, slot_id: u32) -> Option<CViewSlice> {
        let idx = usize::try_from(slot_id).ok()?.checked_sub(1)?;
        let slot = (*self.slots.get(idx)?)?;
        Some(CViewSlice {
            ptr: slot.ptr,
            len: slot.len as u32,
            writable: u8::from(slot.writable),
        })
    }

    pub(crate) fn invalidate_all(&mut self) {
        self.slots.clear();
        self.by_key.clear();
    }
}

thread_local! {
    static VIEW_SLOTS: RefCell<ViewSlotTable> = RefCell::new(ViewSlotTable::default());
}

/// Registers a live engine-borrowed column slice and returns its 1-based `u32` slot ID.
pub(crate) fn register_slot(ptr: *mut u8, len: usize, writable: bool) -> Result<u32, String> {
    VIEW_SLOTS.with(|t| t.borrow_mut().alloc(ptr, len, writable))
}

/// Invalidates every live column slot on structural movement.
pub(crate) fn invalidate_all_slots() {
    VIEW_SLOTS.with(|t| t.borrow_mut().invalidate_all());
}

/// Resolves a live 1-based `u32` view slot to its native pointer, byte length, and writability.
/// Returns `CViewSlice::EMPTY` (`ptr == null`) if the slot is unknown or invalidated.
#[unsafe(no_mangle)]
pub extern "C" fn og_c_view_slice(slot_id: u32) -> CViewSlice {
    VIEW_SLOTS.with(|t| t.borrow().get(slot_id).unwrap_or(CViewSlice::EMPTY))
}

/// Explicitly invalidates all live view slots on the calling thread.
#[unsafe(no_mangle)]
pub extern "C" fn og_c_view_invalidate_all() {
    invalidate_all_slots();
}

/// Resolves a `MemoryColumn` slot handle (passed as `f64` from Hermes/JS) and verifies
/// its byte length, returning the native pointer without ever truncating 64-bit addresses
/// through IEEE-754 `f64`.
#[unsafe(no_mangle)]
pub extern "C" fn og_c_column(slot_id: f64, length: u32) -> *mut u8 {
    if !slot_id.is_finite()
        || slot_id < 1.0
        || slot_id.fract() != 0.0
        || slot_id > f64::from(u32::MAX)
    {
        return std::ptr::null_mut();
    }
    let slice = og_c_view_slice(slot_id as u32);
    if !slice.ptr.is_null() && slice.len == length {
        slice.ptr
    } else {
        std::ptr::null_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_64bit_pointer_above_53_bits_roundtrips_via_u32_slot() {
        og_c_view_invalidate_all();
        // Simulated ARM64 TBI / x86-64 LA57 pointer with bit 55 set (> 2^53 - 1).
        let high_addr: usize = 0x0080_0000_0000_1234;
        let ptr = high_addr as *mut u8;
        let slot_id = register_slot(ptr, 256, true).expect("high 64-bit pointer must succeed");
        assert_eq!(slot_id, 1);

        let slice = og_c_view_slice(slot_id);
        assert_eq!(slice.ptr as usize, high_addr);
        assert_eq!(slice.len, 256);
        assert_eq!(slice.writable, 1);

        // Hermes/JS passes slot_id via f64; resolves to exact 64-bit pointer without truncation.
        assert_eq!(og_c_column(f64::from(slot_id), 256) as usize, high_addr);
        // Mismatched length is rejected.
        assert!(og_c_column(f64::from(slot_id), 128).is_null());

        // Invalidation clears all live slots.
        og_c_view_invalidate_all();
        assert!(og_c_view_slice(slot_id).ptr.is_null());
        assert!(og_c_column(f64::from(slot_id), 256).is_null());
    }

    #[test]
    fn steady_state_alloc_deduplicates_without_growing() {
        let mut table = ViewSlotTable::default();
        let ptr = 0x1000usize as *mut u8;
        let first = table.alloc(ptr, 128, true).unwrap();
        for _ in 0..10_000 {
            let id = table.alloc(ptr, 128, true).unwrap();
            assert_eq!(id, first);
        }
        assert_eq!(table.slots.len(), 1);
        // Different writability gets a distinct slot.
        let ro = table.alloc(ptr, 128, false).unwrap();
        assert_ne!(ro, first);
        assert_eq!(table.slots.len(), 2);
        table.invalidate_all();
        assert_eq!(table.slots.len(), 0);
        assert_eq!(table.alloc(ptr, 128, true).unwrap(), 1);
    }
}
