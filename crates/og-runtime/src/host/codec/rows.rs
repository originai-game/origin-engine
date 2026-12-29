//! Reading a row by key or slot: from JSON, from packed bytes, or from a column.

use super::*;

/// A field of a record named for a [`Rec`] read: by its name (`"width"`,
/// looked up on each read) or by a [`Slot`] resolved once against the
/// layout the read [`Row`]s have.
pub trait Key {
    /// The field's name (what the JSON is indexed by).
    fn name(&self) -> &str;
    /// The field's index and packed offset in `layout`.
    fn index_in(&self, layout: &Layout) -> Option<(usize, usize)>;
}

impl Key for str {
    fn name(&self) -> &str {
        self
    }
    fn index_in(&self, layout: &Layout) -> Option<(usize, usize)> {
        layout.index_of(self)
    }
}

/// A field name resolved once against one layout: its index and packed
/// offset (`None`: the layout has no such field, and every read of it
/// answers `None` as the JSON would). Per-frame extraction resolves the
/// fields it reads once per layout and reads each [`Row`] by offset, where
/// a binary search over the names for every read was about 5 % of a 2D
/// frame. A slot read
/// from a row of another layout reads that layout's bytes at the offset:
/// keep a layout's slots beside it.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub key: &'static str,
    pub(super) at: Option<(usize, usize)>,
}

impl Slot {
    pub fn of(layout: &Layout, key: &'static str) -> Slot {
        Slot {
            key,
            at: layout.index_of(key),
        }
    }
}

impl Key for Slot {
    fn name(&self) -> &str {
        self.key
    }
    fn index_in(&self, _: &Layout) -> Option<(usize, usize)> {
        self.at
    }
}

/// A record read field by field, as its JSON would answer: implemented by
/// the decoded [`Value`] and by [`Row`], the packed bytes read in place
/// (per-frame extraction reads a few fields of every sprite or row, where
/// decoding each record's whole JSON map was most of the cost).
pub trait Rec {
    /// `value[key].as_f64()`.
    fn num<K: Key + ?Sized>(&self, key: &K) -> Option<f64>;
    /// `value[key].as_i64()`.
    fn int<K: Key + ?Sized>(&self, key: &K) -> Option<i64>;
    /// `value[key].as_u64()`.
    fn uint<K: Key + ?Sized>(&self, key: &K) -> Option<u64>;
    /// `value[key]` as a flag: a bool as itself, a number as `!= 0`, else `None`.
    fn flag<K: Key + ?Sized>(&self, key: &K) -> Option<bool>;
    /// `value[key][lane].as_f64()` (a vector's `x`, a colour's `r`).
    fn lane<K: Key + ?Sized>(&self, key: &K, lane: &str) -> Option<f64>;
    /// `value[key].as_str()`.
    fn text<K: Key + ?Sized>(&self, key: &K) -> Option<std::borrow::Cow<'_, str>>;
}

impl Rec for Value {
    fn num<K: Key + ?Sized>(&self, key: &K) -> Option<f64> {
        self[key.name()].as_f64()
    }
    fn int<K: Key + ?Sized>(&self, key: &K) -> Option<i64> {
        self[key.name()].as_i64()
    }
    fn uint<K: Key + ?Sized>(&self, key: &K) -> Option<u64> {
        self[key.name()].as_u64()
    }
    fn flag<K: Key + ?Sized>(&self, key: &K) -> Option<bool> {
        match &self[key.name()] {
            Value::Bool(b) => Some(*b),
            Value::Number(n) => Some(n.as_f64().is_some_and(|x| x != 0.0)),
            _ => None,
        }
    }
    fn lane<K: Key + ?Sized>(&self, key: &K, lane: &str) -> Option<f64> {
        self[key.name()][lane].as_f64()
    }
    fn text<K: Key + ?Sized>(&self, key: &K) -> Option<std::borrow::Cow<'_, str>> {
        self[key.name()].as_str().map(std::borrow::Cow::Borrowed)
    }
}

/// A record's packed bytes read in place through its layout: each read
/// answers what the same read of [`Layout::decode`]'s JSON would (a
/// non-finite float is JSON's null; an enum is its variant's name).
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub layout: &'a Layout,
    pub bytes: &'a [u8],
}

/// A finite f64 as a JSON number answers it (`json!` makes NaN and the
/// infinities null).
pub(super) fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

impl<'a> Row<'a> {
    pub fn new(layout: &'a Layout, bytes: &'a [u8]) -> Row<'a> {
        Row { layout, bytes }
    }

    /// A field as an integer when its JSON is one (an enum index past its
    /// variants is the number itself).
    #[inline]
    pub(super) fn integer(f: &FieldLayout, b: &[u8]) -> Option<i128> {
        let u32_at = || u32::from_le_bytes(b[..4].try_into().expect("4 bytes"));
        match f.kind {
            Kind::U32 => Some(i128::from(u32_at())),
            Kind::I32 => Some(i128::from(u32_at() as i32)),
            Kind::Enum => {
                let i = u32_at() as usize;
                (i >= f.variants.len()).then_some(i as i128)
            }
            Kind::Entity | Kind::Geometry | Kind::Material | Kind::Asset | Kind::Sound => Some(
                i128::from(u64::from_le_bytes(b[..8].try_into().expect("8 bytes"))),
            ),
            _ => None,
        }
    }

    /// A float field as its JSON number answers it.
    #[inline]
    pub(super) fn float(f: &FieldLayout, b: &[u8]) -> Option<f64> {
        match f.kind {
            Kind::F32 => finite(f64::from(f32_at(b, 0))),
            Kind::F64 => finite(f64::from_le_bytes(b[..8].try_into().expect("8 bytes"))),
            // An integer field holds a u64 or an i32: converted from that
            // width, the same number as from the i128 without its library
            // call (four handle reads of every sprite).
            _ => Row::integer(f, b).map(|i| {
                if i < 0 {
                    i as i64 as f64
                } else {
                    i as u64 as f64
                }
            }),
        }
    }
}

/// A row whose fields are read in place as packed bytes: [`Row`] (one
/// packed record) and [`ColRow`] (a row of an archetype's columns). Their
/// [`Rec`] reads are the same code.
pub trait Packed {
    /// The field `key` names and its bytes; `None` for a list, whose JSON
    /// is an array that none of [`Rec`]'s reads answers.
    fn field<K: Key + ?Sized>(&self, key: &K) -> Option<(&FieldLayout, &[u8])>;
}

impl<'a> Row<'a> {
    /// [`Packed::field`], borrowed from the row's layout and bytes.
    #[inline]
    pub(super) fn cell<K: Key + ?Sized>(self, key: &K) -> Option<(&'a FieldLayout, &'a [u8])> {
        let (i, at) = key.index_in(self.layout)?;
        let f = self.layout.fields.get(i)?;
        if f.ty.is_list() {
            return None;
        }
        self.bytes.get(at..at + f.ty.size()).map(|b| (f, b))
    }

    /// Reads a `Kind::F32` list field directly into `out` without JSON decoding.
    pub(crate) fn list_f32<K: Key + ?Sized>(&self, key: &K, out: &mut Vec<f32>) -> bool {
        out.clear();
        let Some((i, at)) = key.index_in(self.layout) else {
            return false;
        };
        let Some(f) = self.layout.fields.get(i) else {
            return false;
        };
        if !f.ty.is_list() || f.kind != Kind::F32 {
            return false;
        }
        let Some(slice) = self.bytes.get(at..at + f.ty.size()) else {
            return false;
        };
        for elem in og_core::list_elements(f.ty, slice) {
            out.push(f32_at(elem, 0));
        }
        true
    }

    /// A list of u32's elements; empty for any other field.
    pub(crate) fn uints<K: Key + ?Sized>(&self, key: &K) -> Vec<u32> {
        let field = key
            .index_in(self.layout)
            .and_then(|(i, at)| Some((self.layout.fields.get(i)?, at)))
            .filter(|(f, _)| f.ty.is_list() && f.kind == Kind::U32);
        let Some((ty, slice)) =
            field.and_then(|(f, at)| Some((f.ty, self.bytes.get(at..at + f.ty.size())?)))
        else {
            return Vec::new();
        };
        og_core::list_elements(ty, slice)
            .filter_map(|e| Some(u32::from_le_bytes(e.get(..4)?.try_into().ok()?)))
            .collect()
    }
}

impl Packed for Row<'_> {
    #[inline]
    fn field<K: Key + ?Sized>(&self, key: &K) -> Option<(&FieldLayout, &[u8])> {
        self.cell(key)
    }
}

/// Mutable in-place writer over a single record's packed bytes, matching
/// [`Layout::encode`]'s exact binary representation without JSON allocation.
pub struct RowMut<'a> {
    pub layout: &'a Layout,
    pub bytes: &'a mut [u8],
}

impl<'a> RowMut<'a> {
    pub fn new(layout: &'a Layout, bytes: &'a mut [u8]) -> RowMut<'a> {
        RowMut { layout, bytes }
    }

    #[inline]
    fn cell_mut<K: Key + ?Sized>(&mut self, key: &K) -> Option<(&'a FieldLayout, &mut [u8])> {
        let (i, at) = key.index_in(self.layout)?;
        let f = self.layout.fields.get(i)?;
        if f.ty.is_list() {
            return None;
        }
        self.bytes.get_mut(at..at + f.ty.size()).map(|b| (f, b))
    }

    #[inline]
    pub fn set_u32<K: Key + ?Sized>(&mut self, key: &K, v: u32) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        // An enum holds its variant's index.
        if !matches!(f.kind, Kind::U32 | Kind::Enum) {
            return false;
        }
        b[..4].copy_from_slice(&v.to_le_bytes());
        true
    }

    #[inline]
    pub fn set_f32<K: Key + ?Sized>(&mut self, key: &K, v: f32) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if f.kind != Kind::F32 {
            return false;
        }
        b[..4].copy_from_slice(&v.to_le_bytes());
        true
    }

    #[inline]
    pub fn set_f64<K: Key + ?Sized>(&mut self, key: &K, v: f64) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if f.kind != Kind::F64 {
            return false;
        }
        b[..8].copy_from_slice(&v.to_le_bytes());
        true
    }

    #[inline]
    pub fn set_bool<K: Key + ?Sized>(&mut self, key: &K, v: bool) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if f.kind != Kind::Bool {
            return false;
        }
        b[0] = u8::from(v);
        true
    }

    #[inline]
    pub fn set_u64<K: Key + ?Sized>(&mut self, key: &K, v: u64) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if !f.kind.is_handle() {
            return false;
        }
        b[..8].copy_from_slice(&v.to_le_bytes());
        true
    }

    /// Sets a list of handles; false past its capacity.
    pub(crate) fn set_handles<K: Key + ?Sized>(&mut self, key: &K, v: &[u64]) -> bool {
        let field = key
            .index_in(self.layout)
            .and_then(|(i, at)| Some((self.layout.fields.get(i)?, at)))
            .filter(|(f, _)| f.ty.is_list() && f.kind.is_handle());
        let Some((f, at)) = field else {
            return false;
        };
        let lanes: Vec<[u8; 8]> = v.iter().map(|h| h.to_le_bytes()).collect();
        let lanes: Vec<&[u8]> = lanes.iter().map(|l| &l[..]).collect();
        let Ok(packed) = og_core::pack_list(f.ty, &lanes) else {
            return false;
        };
        match self.bytes.get_mut(at..at + packed.len()) {
            Some(b) => b.copy_from_slice(&packed),
            None => return false,
        }
        true
    }

    #[inline]
    pub fn set_vec2<K: Key + ?Sized>(&mut self, key: &K, v: [f32; 2]) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if f.kind != Kind::Vector2 {
            return false;
        }
        b[0..4].copy_from_slice(&v[0].to_le_bytes());
        b[4..8].copy_from_slice(&v[1].to_le_bytes());
        true
    }

    #[inline]
    pub fn set_vec3<K: Key + ?Sized>(&mut self, key: &K, v: [f32; 3]) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if !matches!(f.kind, Kind::Vector3 | Kind::Color) {
            return false;
        }
        b[0..4].copy_from_slice(&v[0].to_le_bytes());
        b[4..8].copy_from_slice(&v[1].to_le_bytes());
        b[8..12].copy_from_slice(&v[2].to_le_bytes());
        true
    }

    #[inline]
    pub fn set_num<K: Key + ?Sized>(&mut self, key: &K, v: f64) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        match f.kind {
            Kind::F32 => b[..4].copy_from_slice(&(v as f32).to_le_bytes()),
            Kind::F64 => b[..8].copy_from_slice(&v.to_le_bytes()),
            Kind::I32 => b[..4].copy_from_slice(&(v as i32).to_le_bytes()),
            Kind::U32 => b[..4].copy_from_slice(&(v as u32).to_le_bytes()),
            k if k.is_handle() => b[..8].copy_from_slice(&(v as u64).to_le_bytes()),
            _ => return false,
        }
        true
    }

    #[inline]
    pub fn set_quat<K: Key + ?Sized>(&mut self, key: &K, v: [f32; 4]) -> bool {
        let Some((f, b)) = self.cell_mut(key) else {
            return false;
        };
        if f.kind != Kind::Quaternion {
            return false;
        }
        b[0..4].copy_from_slice(&v[0].to_le_bytes());
        b[4..8].copy_from_slice(&v[1].to_le_bytes());
        b[8..12].copy_from_slice(&v[2].to_le_bytes());
        b[12..16].copy_from_slice(&v[3].to_le_bytes());
        true
    }
}

/// One row of a component read in place from its archetype's columns
/// ([`crate::present::extract::column_rows`]): each read answers what the same read
/// of a [`Row`] over the row's packed bytes would, without packing them.
#[derive(Clone, Copy)]
pub struct ColRow<'a> {
    pub(super) layout: &'a Layout,
    pub(super) cells: &'a Cells<'a>,
    pub(super) row: usize,
}

/// One field's column in an archetype, with what every read of a row
/// needs of the field's type (working both out per read was a quarter of
/// reading 20,000 sprites).
pub(crate) struct Col<'a> {
    pub(super) bytes: std::cell::Ref<'a, [u8]>,
    /// The field's bytes a row.
    pub(super) size: usize,
    /// A list: its JSON is an array, which none of [`Rec`]'s reads answers.
    pub(super) list: bool,
}

impl<'a> Col<'a> {
    /// `bytes` as field `f`'s column: `f`'s size a row.
    pub(crate) fn of(bytes: std::cell::Ref<'a, [u8]>, f: &FieldLayout) -> Col<'a> {
        Col {
            bytes,
            size: f.ty.size(),
            list: f.ty.is_list(),
        }
    }
}

/// One archetype's values of a component.
pub(crate) enum Cells<'a> {
    /// Its columns, one per field of the layout in order.
    Columns(Vec<Col<'a>>),
    /// Its rows packed one after the other, `stride` bytes each: columns
    /// that are not the layout's fields (a [`Row`] reads those bytes by the
    /// layout's offsets, and so does this).
    Rows { bytes: Vec<u8>, stride: usize },
}

impl<'a> ColRow<'a> {
    pub(crate) fn new(layout: &'a Layout, cells: &'a Cells<'a>, row: usize) -> ColRow<'a> {
        ColRow { layout, cells, row }
    }

    /// Reads a `Kind::F32` list field directly into `out` without JSON decoding.
    pub(crate) fn list_f32<K: Key + ?Sized>(&self, key: &K, out: &mut Vec<f32>) -> bool {
        out.clear();
        match self.cells {
            Cells::Columns(cols) => {
                let Some((i, _)) = key.index_in(self.layout) else {
                    return false;
                };
                let Some(c) = cols.get(i) else {
                    return false;
                };
                let Some(f) = self.layout.fields.get(i) else {
                    return false;
                };
                if !c.list || f.kind != Kind::F32 {
                    return false;
                }
                let at = self.row * c.size;
                let Some(slice) = c.bytes.get(at..at + c.size) else {
                    return false;
                };
                for elem in og_core::list_elements(f.ty, slice) {
                    out.push(f32_at(elem, 0));
                }
                true
            }
            Cells::Rows { bytes, stride } => {
                let Some(row) = bytes.get(self.row * stride..(self.row + 1) * stride) else {
                    return false;
                };
                Row::new(self.layout, row).list_f32(key, out)
            }
        }
    }

    /// The row's packed bytes ([`Layout::decode`]'s input) appended to `out`.
    pub(crate) fn pack(&self, out: &mut Vec<u8>) {
        match self.cells {
            Cells::Columns(cols) => {
                for c in cols {
                    out.extend_from_slice(&c.bytes[self.row * c.size..(self.row + 1) * c.size]);
                }
            }
            Cells::Rows { bytes, stride } => {
                out.extend_from_slice(&bytes[self.row * stride..(self.row + 1) * stride]);
            }
        }
    }
}

impl Packed for ColRow<'_> {
    // Always: left as a call it was a fifth of reading 20,000 sprites, some
    // thirty fields each.
    #[inline(always)]
    fn field<K: Key + ?Sized>(&self, key: &K) -> Option<(&FieldLayout, &[u8])> {
        match self.cells {
            Cells::Columns(cols) => {
                let (i, _) = key.index_in(self.layout)?;
                let c = cols.get(i)?;
                if c.list {
                    return None;
                }
                let at = self.row * c.size;
                Some((self.layout.fields.get(i)?, c.bytes.get(at..at + c.size)?))
            }
            Cells::Rows { bytes, stride } => {
                let row = bytes.get(self.row * stride..(self.row + 1) * stride)?;
                Row::new(self.layout, row).cell(key)
            }
        }
    }
}

impl<T: Packed> Rec for T {
    #[inline]
    fn num<K: Key + ?Sized>(&self, key: &K) -> Option<f64> {
        let (f, b) = self.field(key)?;
        Row::float(f, b)
    }
    #[inline]
    fn int<K: Key + ?Sized>(&self, key: &K) -> Option<i64> {
        let (f, b) = self.field(key)?;
        Row::integer(f, b).and_then(|i| i64::try_from(i).ok())
    }
    #[inline]
    fn uint<K: Key + ?Sized>(&self, key: &K) -> Option<u64> {
        let (f, b) = self.field(key)?;
        Row::integer(f, b).and_then(|i| u64::try_from(i).ok())
    }
    #[inline]
    fn flag<K: Key + ?Sized>(&self, key: &K) -> Option<bool> {
        let (f, b) = self.field(key)?;
        match f.kind {
            Kind::Bool => Some(b.iter().any(|x| *x != 0)),
            Kind::F32 | Kind::F64 => Row::float(f, b).map(|x| x != 0.0),
            _ => Row::integer(f, b).map(|i| i != 0),
        }
    }
    #[inline]
    fn lane<K: Key + ?Sized>(&self, key: &K, lane: &str) -> Option<f64> {
        let (f, b) = self.field(key)?;
        finite(f64::from(f32_at(b, f.kind.lane_of(lane)?)))
    }
    #[inline]
    fn text<K: Key + ?Sized>(&self, key: &K) -> Option<std::borrow::Cow<'_, str>> {
        let (f, b) = self.field(key)?;
        match f.kind {
            Kind::Str => Some(std::borrow::Cow::Borrowed(og_core::unpack_str(b))),
            Kind::Ease => Some(std::borrow::Cow::Owned(
                og_core::ease::Ease::from_bytes(b)?.to_text(),
            )),
            Kind::Enum => {
                let i = u32::from_le_bytes(b[..4].try_into().expect("4 bytes")) as usize;
                f.variants
                    .get(i)
                    .map(|n| std::borrow::Cow::Borrowed(n.as_str()))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl_layout(schema: &str) -> Layout {
        let decl = og_api::host::RECORDS
            .iter()
            .find(|d| d.schema == schema)
            .unwrap_or_else(|| panic!("missing IDL decl {schema}"));
        Layout::from_decl(decl).expect("layout")
    }

    #[test]
    fn row_mut_matches_layout_encode_bit_for_bit() {
        // og.Vfx
        let vfx = decl_layout("og.Vfx");
        let base = vfx.encode(None, None).unwrap();
        let mut via_mut = base.clone();
        {
            let mut r = RowMut::new(&vfx, &mut via_mut);
            assert!(r.set_u32(&Slot::of(&vfx, "ran"), 42));
            assert!(r.set_u32(&Slot::of(&vfx, "ranFrom"), 10));
            assert!(r.set_f64(&Slot::of(&vfx, "elapsed"), 1.25));
            assert!(r.set_f64(&Slot::of(&vfx, "stoppedAt"), 0.75));
            assert!(r.set_bool(&Slot::of(&vfx, "ended"), true));
        }
        let mut j = vfx.decode(&base);
        j["ran"] = json!(42);
        j["ranFrom"] = json!(10);
        j["elapsed"] = json!(1.25);
        j["stoppedAt"] = json!(0.75);
        j["ended"] = json!(true);
        let via_json = vfx.encode(Some(&base), Some(&j)).unwrap();
        assert_eq!(via_mut, via_json, "og.Vfx packed bytes differ");

        // og.Transform
        let xf = decl_layout("og.Transform");
        let base = xf.encode(None, None).unwrap();
        let mut via_mut = base.clone();
        {
            let mut r = RowMut::new(&xf, &mut via_mut);
            assert!(r.set_vec3(&Slot::of(&xf, "position"), [1.5, -2.25, 3.0]));
            assert!(r.set_quat(
                &Slot::of(&xf, "quaternion"),
                [0.0, 0.70710677, 0.0, 0.70710677]
            ));
        }
        let mut j = xf.decode(&base);
        j["position"] = json!({ "x": 1.5, "y": -2.25, "z": 3.0 });
        j["quaternion"] = json!({ "x": 0.0, "y": 0.70710677_f32, "z": 0.0, "w": 0.70710677_f32 });
        let via_json = xf.encode(Some(&base), Some(&j)).unwrap();
        assert_eq!(via_mut, via_json, "og.Transform packed bytes differ");

        // og.Flipbook
        let fb = decl_layout("og.Flipbook");
        let base = fb.encode(None, None).unwrap();
        let mut via_mut = base.clone();
        {
            let mut r = RowMut::new(&fb, &mut via_mut);
            assert!(r.set_bool(&Slot::of(&fb, "playing"), false));
            assert!(r.set_f32(&Slot::of(&fb, "time"), 0.35));
            assert!(r.set_u32(&Slot::of(&fb, "frame"), 4));
        }
        let mut j = fb.decode(&base);
        j["playing"] = json!(false);
        j["time"] = json!(0.35_f32);
        j["frame"] = json!(4);
        let via_json = fb.encode(Some(&base), Some(&j)).unwrap();
        assert_eq!(via_mut, via_json, "og.Flipbook packed bytes differ");

        // og.VfxEnded
        let ended = decl_layout("og.VfxEnded");
        let base = ended.encode(None, None).unwrap();
        let mut via_mut = base.clone();
        {
            let mut r = RowMut::new(&ended, &mut via_mut);
            assert!(r.set_u64(&Slot::of(&ended, "entity"), 12345));
            assert!(r.set_u64(&Slot::of(&ended, "asset"), (0x7d_u64 << 32) | 3));
        }
        let via_json = ended
            .encode(
                None,
                Some(&json!({ "entity": 12345, "asset": (0x7d_u64 << 32) | 3 })),
            )
            .unwrap();
        assert_eq!(via_mut, via_json, "og.VfxEnded packed bytes differ");
    }
}
