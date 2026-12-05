//! The GPU pools' allocator: element ranges of a growing buffer (the
//! particle, trail, point and counter slabs, the ribbons' rings).

/// Ranges of a buffer, first fit; a freed range joins its neighbours, and
/// the end shrinks back when the last range is freed.
#[derive(Default)]
pub(crate) struct Ranges {
    free: Vec<(u32, u32)>,
    /// One past the last element in use: the buffer's needed length.
    pub(crate) end: u32,
}

impl Ranges {
    /// The first element of `len` free ones (0 for none).
    pub(crate) fn alloc(&mut self, len: u32) -> u32 {
        if len == 0 {
            return 0;
        }
        if let Some(i) = self.free.iter().position(|f| f.1 >= len) {
            let (base, l) = self.free[i];
            if l == len {
                self.free.remove(i);
            } else {
                self.free[i] = (base + len, l - len);
            }
            return base;
        }
        let base = self.end;
        self.end += len;
        base
    }

    /// Frees the `len` elements from `base`.
    pub(crate) fn release(&mut self, base: u32, len: u32) {
        if len == 0 {
            return;
        }
        let mut i = self.free.partition_point(|f| f.0 < base);
        self.free.insert(i, (base, len));
        if i + 1 < self.free.len() && base + self.free[i].1 == self.free[i + 1].0 {
            self.free[i].1 += self.free[i + 1].1;
            self.free.remove(i + 1);
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == self.free[i].0 {
            self.free[i - 1].1 += self.free[i].1;
            self.free.remove(i);
            i -= 1;
        }
        if i + 1 == self.free.len() && self.free[i].0 + self.free[i].1 == self.end {
            self.end = self.free[i].0;
            self.free.pop();
        }
    }

    /// Frees every range.
    pub(crate) fn clear(&mut self) {
        self.free.clear();
        self.end = 0;
    }
}
