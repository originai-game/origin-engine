//! Wave function collapse on a grid of socketed tiles: incremental AC-4
//! constraint propagation, binary min-heap Shannon entropy selection with
//! deterministic tie-breaking, and bounded backtracking.

use super::weighted;
use crate::{Error, ErrorKind, Result, Rng, math};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A tile of a [`Wfc`]: its weight and the socket on each edge (up, right,
/// down, left); two tiles may sit side by side when the sockets they turn
/// to each other are equal. With `rotations` it also comes turned 90°,
/// 180° and 270° clockwise (its sockets turned with it).
#[derive(Clone, Debug, PartialEq)]
pub struct WfcTile {
    pub weight: f32,
    pub sockets: [u32; 4],
    pub rotations: bool,
}

/// What [`wfc`] is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Wfc {
    pub seed: u32,
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<WfcTile>,
    /// Cells fixed before the first draw: `(x, y, tile, quarter_turns)`.
    pub fixed: Vec<(u32, u32, u32, u32)>,
    /// Per-cell tile domains, row-major; an empty outer list leaves all
    /// cells unrestricted. Rotations of an allowed tile remain available.
    pub allowed: Vec<Vec<u32>>,
    /// Edges wrap around (a tiling texture).
    pub wrap: bool,
    /// Tries before refusing, each on the seed's fork `attempt-<n>`.
    pub attempts: u32,
    /// Solve in square chunks of this many cells a side, each on its own
    /// fork of the seed with the cells of chunks already solved fixed
    /// ([`collapse_chunks`]); 0 solves the grid at once.
    pub chunk: u32,
}

/// What [`wfc`] made: per cell (row-major from the top) its tile and rotation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WfcOut {
    pub tiles: Vec<u32>,
    pub rotations: Vec<u32>,
    /// The try that succeeded, from 1.
    pub attempt: u32,
}

#[derive(Clone, Copy)]
struct Variant {
    tile: u32,
    rot: u32,
    sockets: [u32; 4],
    weight: f64,
}

/// What [`collapse`] solves: a grid of cells, each to become one of
/// `weights.len()` variants (tiles, turned tiles or overlapping patterns),
/// where `compat[d][a]` lists the variants that may sit in direction `d`
/// (0 up, 1 right, 2 down, 3 left) of variant `a`. At most 1,024 variants.
pub struct Adjacency<'a> {
    pub width: u32,
    pub height: u32,
    /// Edges wrap around.
    pub wrap: bool,
    /// Each variant's weight; zero or non-finite is drawn only when no
    /// positive weight is left in the cell.
    pub weights: &'a [f64],
    pub compat: &'a [Vec<Vec<u16>>; 4],
}

/// [`collapse`] up to `attempts` times, the first on `seed` and each later
/// one on its fork `attempt-<n>`: the variant of every cell and the try that
/// succeeded (from 1), or the cell the last try ran out of variants at.
pub fn collapse_tries(
    seed: u32,
    attempts: u32,
    model: &Adjacency,
    domains: &[(usize, Vec<u16>)],
    fixed: &[(usize, usize)],
) -> std::result::Result<(Vec<usize>, u32), usize> {
    let root = Rng::new(seed);
    let mut last = 0;
    for attempt in 1..=attempts.max(1) {
        let mut rng = if attempt == 1 {
            root
        } else {
            root.fork(&format!("attempt-{attempt}"))
        };
        match collapse(&mut rng, model, domains, fixed) {
            Ok(cells) => return Ok((cells, attempt)),
            Err(cell) => last = cell,
        }
    }
    Err(last)
}

/// The most cells [`collapse`] solves at once.
pub const MAX_SOLVE_CELLS: u64 = 1 << 20;
/// The most cells [`collapse_chunks`] solves in chunks.
pub const MAX_CHUNKED_CELLS: u64 = 1 << 24;
/// Unsolved cells a chunk solves past each edge and discards, and the
/// solved cells around it a failed chunk solves again. Overlapping model,
/// an 8 × 8 rooms sample (n 3, 75 patterns), 64 × 48 in 12- and 16-cell
/// chunks, 20 seeds: a margin of 1 solved 15 of 40 grids, 4 solved 29 and
/// 6 solved 35. A margin of 4 with the re-solve solved all 80 grids of 40
/// seeds, and all 80 of a 34-pattern sample with a fixed cell.
const CHUNK_MARGIN: usize = 4;

/// [`collapse_tries`] over `model`'s grid in `chunk` × `chunk` chunks, row by
/// row from the top left, so a grid larger than one solve can hold is filled
/// and each chunk costs its own cells only. Chunk `[cx, cy]` solves on the
/// seed's fork `chunk-<cx>-<cy>` over its cells plus one cell on every side
/// inside the grid: the cells of chunks already solved are fixed there, so
/// every edge between two chunks fits, and the unsolved ring ahead keeps
/// the next chunk's border satisfiable. Returns every cell's variant and the
/// most tries a chunk took, or the chunk and cell the last try of a chunk
/// ran out at. `chunk` 0 or covering the grid is one [`collapse_tries`];
/// a wrapped model needs that.
pub fn collapse_chunks(
    seed: u32,
    attempts: u32,
    model: &Adjacency,
    domains: &[(usize, Vec<u16>)],
    fixed: &[(usize, usize)],
    chunk: u32,
) -> std::result::Result<(Vec<usize>, u32), ([u32; 2], usize)> {
    let (w, h) = (model.width as usize, model.height as usize);
    let c = chunk as usize;
    if c == 0 || (c >= w && c >= h) {
        return collapse_tries(seed, attempts, model, domains, fixed)
            .map_err(|cell| ([0, 0], cell));
    }
    let mut domain_of: Vec<Option<usize>> = vec![None; w * h];
    for (i, (cell, _)) in domains.iter().enumerate() {
        domain_of[*cell] = Some(i);
    }
    let mut fixed_of: Vec<Option<usize>> = vec![None; w * h];
    for &(cell, v) in fixed {
        fixed_of[cell] = Some(v);
    }
    let mut out: Vec<Option<usize>> = vec![None; w * h];
    let root = Rng::new(seed);
    let mut most = 1;
    let m = CHUNK_MARGIN;
    for cy in 0..h.div_ceil(c) {
        for cx in 0..w.div_ceil(c) {
            let (x0, y0) = (cx * c, cy * c);
            let (x1, y1) = ((x0 + c).min(w), (y0 + c).min(h));
            let label = format!("chunk-{cx}-{cy}");
            let mut failed = 0;
            // First the chunk alone; then the chunk with the solved cells
            // within the margin solved again.
            for reopen in [0, m] {
                let (rx0, ry0) = (x0.saturating_sub(reopen), y0.saturating_sub(reopen));
                let (rx1, ry1) = ((x1 + reopen).min(w), (y1 + reopen).min(h));
                let (sx0, sy0) = (rx0.saturating_sub(m), ry0.saturating_sub(m));
                let (sx1, sy1) = ((rx1 + m).min(w), (ry1 + m).min(h));
                let sw = sx1 - sx0;
                let inner = |x: usize, y: usize| x >= rx0 && x < rx1 && y >= ry0 && y < ry1;
                let mut sub_domains = Vec::new();
                let mut sub_fixed = Vec::new();
                for y in sy0..sy1 {
                    for x in sx0..sx1 {
                        let (g, l) = (y * w + x, (y - sy0) * sw + (x - sx0));
                        let solved = if inner(x, y) { None } else { out[g] };
                        if let Some(v) = fixed_of[g].or(solved) {
                            sub_fixed.push((l, v));
                        } else if let Some(i) = domain_of[g] {
                            sub_domains.push((l, domains[i].1.clone()));
                        }
                    }
                }
                let sub = Adjacency {
                    width: sw as u32,
                    height: (sy1 - sy0) as u32,
                    wrap: false,
                    weights: model.weights,
                    compat: model.compat,
                };
                let fork = if reopen == 0 {
                    label.clone()
                } else {
                    format!("{label}-reopened")
                };
                match collapse_tries(
                    root.fork(&fork).seed(),
                    attempts,
                    &sub,
                    &sub_domains,
                    &sub_fixed,
                ) {
                    Ok((cells, attempt)) => {
                        most = most.max(attempt);
                        for y in ry0..ry1 {
                            for x in rx0..rx1 {
                                let g = y * w + x;
                                let chunk_cell = x >= x0 && x < x1 && y >= y0 && y < y1;
                                if chunk_cell || out[g].is_some() {
                                    out[g] = Some(cells[(y - sy0) * sw + (x - sx0)]);
                                }
                            }
                        }
                        failed = 0;
                        break;
                    }
                    Err(l) => failed = (sy0 + l / sw) * w + sx0 + l % sw,
                }
            }
            if out[y0 * w + x0].is_none() {
                return Err(([cx as u32, cy as u32], failed));
            }
        }
    }
    Ok((
        out.into_iter()
            .map(|v| v.expect("every chunk solved"))
            .collect(),
        most,
    ))
}

/// Deterministic min-heap entry ordered by `(entropy_bits, cell_index)`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct HeapEntry {
    entropy_bits: u64,
    cell: usize,
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse order for BinaryHeap (max-heap -> min-heap).
        other
            .entropy_bits
            .cmp(&self.entropy_bits)
            .then_with(|| other.cell.cmp(&self.cell))
    }
}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[inline]
fn f64_order_bits(x: f64) -> u64 {
    let b = x.to_bits();
    if (b >> 63) != 0 { !b } else { b ^ (1u64 << 63) }
}

#[inline]
fn rotate_sockets(s: [u32; 4], r: u32) -> [u32; 4] {
    let r = (r & 3) as usize;
    [
        s[(4 - r) & 3],
        s[(5 - r) & 3],
        s[(6 - r) & 3],
        s[(7 - r) & 3],
    ]
}

/// The simple tiled model of a [`Wfc`] as an [`Adjacency`]'s parts: its
/// variants (a tile and a unique quarter turn), their weights and
/// compatibility lists, each cell's domain and the fixed cells.
pub struct Tiled {
    /// Each variant's `(tile, quarter_turns)`.
    pub variants: Vec<(u32, u32)>,
    pub weights: Vec<f64>,
    pub compat: [Vec<Vec<u16>>; 4],
    /// `(cell, variants it may take)` for each restricted cell.
    pub domains: Vec<(usize, Vec<u16>)>,
    /// `(cell, variant)` decided before the first draw.
    pub fixed: Vec<(usize, usize)>,
    /// The quarter turn each fixed cell asked for.
    turns: Vec<(usize, u32)>,
}

impl Tiled {
    /// What a solve's variant per cell means: each cell's tile and turn.
    pub fn out(&self, desc: &Wfc, cells: &[usize], attempt: u32) -> WfcOut {
        let mut tiles = Vec::with_capacity(cells.len());
        let mut rotations = Vec::with_capacity(cells.len());
        for &v in cells {
            tiles.push(self.variants[v].0);
            rotations.push(self.variants[v].1);
        }
        // Preserve exact requested quarter turns on symmetric fixed cells.
        for &(idx, rot) in &self.turns {
            if desc.tiles[tiles[idx] as usize].rotations {
                rotations[idx] = rot;
            }
        }
        WfcOut {
            tiles,
            rotations,
            attempt,
        }
    }
}

/// Wave function collapse, the simple tiled model: every cell starts as every
/// variant (a tile and a unique rotation); the cell with lowest Shannon
/// entropy (ties broken deterministically by per-cell noise) collapses to one
/// drawn by weight, and the choice propagates incrementally via AC-4 support
/// counts. Contradictions backtrack before restarting on a fork of the seed,
/// up to `attempts` tries.
pub fn wfc(desc: &Wfc) -> Result<WfcOut> {
    let chunked = desc.chunk > 0 && (desc.chunk < desc.width || desc.chunk < desc.height);
    if chunked && desc.wrap {
        return Err(Error::new(
            ErrorKind::Invalid,
            "WFC: a wrapped grid is solved at once: chunk must be 0",
        ));
    }
    if u64::from(desc.chunk).pow(2) > MAX_SOLVE_CELLS {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("WFC: chunk {} is more than 1,024 cells a side", desc.chunk),
        ));
    }
    let model = tiled(
        desc,
        if chunked {
            MAX_CHUNKED_CELLS
        } else {
            MAX_SOLVE_CELLS
        },
    )?;
    let adjacency = Adjacency {
        width: desc.width,
        height: desc.height,
        wrap: desc.wrap,
        weights: &model.weights,
        compat: &model.compat,
    };
    match collapse_chunks(
        desc.seed,
        desc.attempts,
        &adjacency,
        &model.domains,
        &model.fixed,
        desc.chunk,
    ) {
        Ok((cells, attempt)) => Ok(model.out(desc, &cells, attempt)),
        Err((at, cell)) => Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "WFC: no tiling in {} tries{}; the last ran out of tiles at cell ({}, {}): the sockets may not fit",
                desc.attempts.max(1),
                if chunked {
                    format!(" of chunk ({}, {})", at[0], at[1])
                } else {
                    String::new()
                },
                cell % desc.width as usize,
                cell / desc.width as usize
            ),
        )),
    }
}

/// `desc`'s simple tiled model, refused past `max_cells` cells, for no
/// tiles, bad domains or fixed cells.
pub fn tiled(desc: &Wfc, max_cells: u64) -> Result<Tiled> {
    let cells_u64 = u64::from(desc.width).saturating_mul(u64::from(desc.height));
    if cells_u64 == 0 || cells_u64 > max_cells {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "WFC: the grid is {} x {}; it must have 1 to {} cells",
                desc.width,
                desc.height,
                thousands(max_cells)
            ),
        ));
    }
    let (w, h) = (desc.width as usize, desc.height as usize);
    if desc.tiles.is_empty() {
        return Err(Error::new(ErrorKind::Invalid, "WFC: no tiles"));
    }
    if !desc.allowed.is_empty()
        && (desc.allowed.len() != w * h
            || desc.allowed.iter().any(|domain| {
                domain.is_empty() || domain.iter().any(|&t| t as usize >= desc.tiles.len())
            }))
    {
        return Err(Error::new(
            ErrorKind::Invalid,
            "WFC: allowed needs width × height nonempty lists of valid tile indices",
        ));
    }

    // Build deduplicated variants per tile while preserving total tile weight
    // across symmetric rotations and mapping every (tile, rot) to its exact
    // rotated socket variant.
    let mut variants: Vec<Variant> = Vec::new();
    let mut tile_rot_map: Vec<[Option<usize>; 4]> = vec![[None; 4]; desc.tiles.len()];
    for (i, t) in desc.tiles.iter().enumerate() {
        let turns = if t.rotations { 4 } else { 1 };
        let raw_w = if t.weight.is_finite() && t.weight > 0.0 {
            f64::from(t.weight)
        } else {
            0.0
        };
        let mut unique: Vec<(u32, [u32; 4])> = Vec::new();
        for r in 0..turns {
            let turned = rotate_sockets(t.sockets, r);
            if !unique.iter().any(|&(_, s)| s == turned) {
                unique.push((r, turned));
            }
        }
        let share = if unique.is_empty() {
            0.0
        } else {
            raw_w / unique.len() as f64
        };
        let base = variants.len();
        for (r, turned) in &unique {
            variants.push(Variant {
                tile: i as u32,
                rot: *r,
                sockets: *turned,
                weight: share,
            });
        }
        for r in 0..turns {
            let turned = rotate_sockets(t.sockets, r);
            if let Some(off) = unique.iter().position(|&(_, s)| s == turned) {
                tile_rot_map[i][r as usize] = Some(base + off);
            }
        }
    }

    let n = variants.len();
    if n > 1024 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("WFC: {n} tile variants; at most 1,024"),
        ));
    }

    // Precompute compatibility lists: compat[d][a] = all variants b that may
    // sit in direction d (0=up, 1=right, 2=down, 3=left) of variant a.
    let mut compat: [Vec<Vec<u16>>; 4] = [
        vec![Vec::new(); n],
        vec![Vec::new(); n],
        vec![Vec::new(); n],
        vec![Vec::new(); n],
    ];
    for d in 0..4 {
        let opp = (d + 2) & 3;
        for a in 0..n {
            for b in 0..n {
                if variants[a].sockets[d] == variants[b].sockets[opp] {
                    compat[d][a].push(b as u16);
                }
            }
        }
    }

    // Validate fixed cells and map each to its exact socket-matched variant.
    let mut fixed: Vec<(usize, usize, u32)> = Vec::new();
    for &(x, y, tile, rot) in &desc.fixed {
        if x >= desc.width || y >= desc.height {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("WFC: fixed cell ({x}, {y}) is outside the grid"),
            ));
        }
        let ti = tile as usize;
        if ti >= desc.tiles.len() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("WFC: fixed cell ({x}, {y}) names tile {tile}, past the last"),
            ));
        }
        let r_mod = rot & 3;
        let v = tile_rot_map[ti][r_mod as usize]
            .or(tile_rot_map[ti][0])
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::Invalid,
                    format!("WFC: fixed cell ({x}, {y}) names tile {tile}, past the last"),
                )
            })?;
        fixed.push((y as usize * w + x as usize, v, r_mod));
    }

    let weights: Vec<f64> = variants.iter().map(|v| v.weight).collect();
    let domains: Vec<(usize, Vec<u16>)> = desc
        .allowed
        .iter()
        .enumerate()
        .map(|(c, domain)| {
            let vs = (0..n)
                .filter(|&v| domain.contains(&variants[v].tile))
                .map(|v| v as u16)
                .collect();
            (c, vs)
        })
        .collect();
    Ok(Tiled {
        variants: variants.iter().map(|v| (v.tile, v.rot)).collect(),
        weights,
        compat,
        domains,
        fixed: fixed.iter().map(|&(c, v, _)| (c, v)).collect(),
        turns: fixed.iter().map(|&(c, _, r)| (c, r)).collect(),
    })
}

/// `n` with a comma between each three digits.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[inline]
fn neighbour(c: usize, d: usize, w: usize, h: usize, wrap: bool) -> Option<usize> {
    let x = c % w;
    let y = c / w;
    match d {
        0 => {
            if y > 0 {
                Some(c - w)
            } else if wrap {
                Some((h - 1) * w + x)
            } else {
                None
            }
        }
        1 => {
            if x + 1 < w {
                Some(c + 1)
            } else if wrap {
                Some(y * w)
            } else {
                None
            }
        }
        2 => {
            if y + 1 < h {
                Some(c + w)
            } else if wrap {
                Some(x)
            } else {
                None
            }
        }
        _ => {
            if x > 0 {
                Some(c - 1)
            } else if wrap {
                Some(y * w + (w - 1))
            } else {
                None
            }
        }
    }
}

struct Solver<'a> {
    w: usize,
    h: usize,
    wrap: bool,
    n: usize,
    words: usize,
    weights: &'a [f64],
    /// Each variant's `weight · ln(weight)`, 0 for a weight that is not positive.
    w_log_w: Vec<f64>,
    compat: &'a [Vec<Vec<u16>>; 4],
    /// Bitset of remaining variants per cell (`cells * words`).
    wave: Vec<u64>,
    /// AC-4 support counter: `support[(cell * n + v) * 4 + d]` = remaining
    /// variants in neighbour `d` compatible with variant `v` at `cell`.
    support: Vec<u16>,
    count: Vec<u16>,
    pos_count: Vec<u16>,
    sum_w: Vec<f64>,
    sum_w_log_w: Vec<f64>,
    tie: Vec<f64>,
    stack: Vec<(usize, usize)>,
    heap: BinaryHeap<HeapEntry>,
    /// Trail of banished `(cell, variant)` pairs for fast O(delta) backtracking.
    trail: Vec<(usize, usize)>,
    /// Trail of `(cell, variant)` pairs whose neighbour AC-4 support counters
    /// were decremented, ensuring exact 1-to-1 restoration on undo.
    prop_trail: Vec<(usize, usize)>,
    /// Scratch buffer for zero-support candidates discovered during propagation.
    pending: Vec<(usize, usize)>,
}

impl<'a> Solver<'a> {
    fn new(
        rng: &mut Rng,
        w: usize,
        h: usize,
        wrap: bool,
        weights: &'a [f64],
        compat: &'a [Vec<Vec<u16>>; 4],
    ) -> Self {
        let cells = w * h;
        let n = weights.len();
        let weights_ok: Vec<f64> = weights
            .iter()
            .map(|&w| if w.is_finite() && w > 0.0 { w } else { 0.0 })
            .collect();
        let w_log_w: Vec<f64> = weights_ok
            .iter()
            .map(|&w| {
                if w > 0.0 {
                    w * f64::from(math::ln(w as f32))
                } else {
                    0.0
                }
            })
            .collect();
        let words = n.div_ceil(64);
        let mut full = vec![!0u64; words];
        if !n.is_multiple_of(64) {
            full[words - 1] = (1u64 << (n % 64)) - 1;
        }
        let mut wave = Vec::with_capacity(cells * words);
        for _ in 0..cells {
            wave.extend_from_slice(&full);
        }

        // Initial AC-4 support counts: every cell starts with all variants.
        let mut base_sup = vec![0u16; n * 4];
        for v in 0..n {
            for d in 0..4 {
                base_sup[v * 4 + d] = compat[d][v].len() as u16;
            }
        }
        let mut support = Vec::with_capacity(cells * n * 4);
        for _ in 0..cells {
            support.extend_from_slice(&base_sup);
        }

        let total_w: f64 = weights.iter().filter(|&&w| w.is_finite() && w > 0.0).sum();
        let total_w_log_w: f64 = w_log_w.iter().sum();
        let total_pos = weights
            .iter()
            .filter(|&&w| w.is_finite() && w > 0.0)
            .count() as u16;

        let mut tie = Vec::with_capacity(cells);
        for _ in 0..cells {
            tie.push(rng.next_f64() * 1e-6);
        }

        let mut s = Self {
            w,
            h,
            wrap,
            n,
            words,
            weights,
            w_log_w,
            compat,
            wave,
            support,
            count: vec![n as u16; cells],
            pos_count: vec![total_pos; cells],
            sum_w: vec![total_w; cells],
            sum_w_log_w: vec![total_w_log_w; cells],
            tie,
            stack: Vec::new(),
            heap: BinaryHeap::with_capacity(cells),
            trail: Vec::new(),
            prop_trail: Vec::new(),
            pending: Vec::new(),
        };

        // Push initial entropy for every undecided cell.
        if n > 1 {
            for c in 0..cells {
                let e = s.entropy(c);
                s.heap.push(HeapEntry {
                    entropy_bits: f64_order_bits(e),
                    cell: c,
                });
            }
        }
        s
    }

    /// Variant `v`'s weight, 0 when it is not positive and finite.
    #[inline]
    fn weights_ok(&self, v: usize) -> f64 {
        let w = self.weights[v];
        if w.is_finite() && w > 0.0 { w } else { 0.0 }
    }

    #[inline]
    fn has(&self, c: usize, v: usize) -> bool {
        (self.wave[c * self.words + (v >> 6)] >> (v & 63)) & 1 == 1
    }

    #[inline]
    fn entropy(&self, c: usize) -> f64 {
        let k = self.count[c];
        if k <= 1 {
            return -1.0;
        }
        let sw = self.sum_w[c];
        let h = if sw > 0.0 && self.pos_count[c] > 0 {
            f64::from(math::ln(sw as f32)) - self.sum_w_log_w[c] / sw
        } else {
            // All remaining variants have weight 0: fall back to log(count).
            f64::from(math::ln(f32::from(k)))
        };
        h + self.tie[c]
    }

    /// Banish variant `v` from cell `c`, recording the change on `trail`.
    fn banish(&mut self, c: usize, v: usize) -> std::result::Result<(), usize> {
        let word = &mut self.wave[c * self.words + (v >> 6)];
        let bit = 1u64 << (v & 63);
        if (*word & bit) == 0 {
            return Ok(());
        }
        *word &= !bit;
        self.count[c] -= 1;
        let weight = self.weights[v];
        if weight.is_finite() && weight > 0.0 {
            self.pos_count[c] -= 1;
            self.sum_w[c] = (self.sum_w[c] - weight).max(0.0);
            self.sum_w_log_w[c] -= self.w_log_w[v];
        }
        self.trail.push((c, v));
        self.stack.push((c, v));
        if self.count[c] == 0 {
            return Err(c);
        }
        if self.count[c] > 1 {
            let e = self.entropy(c);
            self.heap.push(HeapEntry {
                entropy_bits: f64_order_bits(e),
                cell: c,
            });
        }
        Ok(())
    }

    fn propagate(&mut self) -> std::result::Result<(), usize> {
        while let Some((c, v)) = self.stack.pop() {
            self.pending.clear();
            for d in 0..4 {
                let Some(nb) = neighbour(c, d, self.w, self.h, self.wrap) else {
                    continue;
                };
                let opp = (d + 2) & 3;
                let nb_base = nb * self.n * 4 + opp;
                for &u_u16 in &self.compat[d][v] {
                    let u = u_u16 as usize;
                    let idx = nb_base + u * 4;
                    let sup = &mut self.support[idx];
                    *sup -= 1;
                    if *sup == 0 && (self.wave[nb * self.words + (u >> 6)] >> (u & 63)) & 1 == 1 {
                        self.pending.push((nb, u));
                    }
                }
            }
            // Record all 4 directions as decremented before any banish may error.
            self.prop_trail.push((c, v));
            for i in 0..self.pending.len() {
                let (nb, u) = self.pending[i];
                self.banish(nb, u)?;
            }
        }
        Ok(())
    }

    /// Undo all banishments and AC-4 decrements back to `(mark, prop_mark)`.
    fn undo_to(&mut self, mark: usize, prop_mark: usize) {
        self.stack.clear();
        self.pending.clear();
        while self.prop_trail.len() > prop_mark {
            let (c, v) = self.prop_trail.pop().unwrap();
            for d in 0..4 {
                let Some(nb) = neighbour(c, d, self.w, self.h, self.wrap) else {
                    continue;
                };
                let opp = (d + 2) & 3;
                let nb_base = nb * self.n * 4 + opp;
                for &u_u16 in &self.compat[d][v] {
                    let u = u_u16 as usize;
                    self.support[nb_base + u * 4] += 1;
                }
            }
        }
        while self.trail.len() > mark {
            let (c, v) = self.trail.pop().unwrap();
            let word = &mut self.wave[c * self.words + (v >> 6)];
            *word |= 1u64 << (v & 63);
            self.count[c] += 1;
            let weight = self.weights[v];
            if weight.is_finite() && weight > 0.0 {
                self.pos_count[c] += 1;
                self.sum_w[c] += weight;
                self.sum_w_log_w[c] += self.w_log_w[v];
            }
            if self.count[c] > 1 {
                let e = self.entropy(c);
                self.heap.push(HeapEntry {
                    entropy_bits: f64_order_bits(e),
                    cell: c,
                });
            }
        }
    }

    fn next_cell(&mut self) -> Option<usize> {
        while let Some(top) = self.heap.pop() {
            let c = top.cell;
            if self.count[c] <= 1 {
                continue;
            }
            let current = f64_order_bits(self.entropy(c));
            if current == top.entropy_bits {
                return Some(c);
            }
            // Stale entry (entropy changed due to undo or update); re-push once.
            self.heap.push(HeapEntry {
                entropy_bits: current,
                cell: c,
            });
        }
        // Fallback linear scan in case a cell's heap entry was evicted across backtracks.
        let mut best: Option<(u64, usize)> = None;
        for c in 0..(self.w * self.h) {
            if self.count[c] > 1 {
                let bits = f64_order_bits(self.entropy(c));
                if best.is_none_or(|b| (bits, c) < b) {
                    best = Some((bits, c));
                }
            }
        }
        best.map(|(_, c)| c)
    }

    fn collapse_to(&mut self, c: usize, chosen: usize) -> std::result::Result<(), usize> {
        for v in 0..self.n {
            if v != chosen && self.has(c, v) {
                self.banish(c, v)?;
            }
        }
        self.propagate()
    }
}

/// One solve of `model` with bounded chronological backtracking, drawing
/// from `rng`: the variant of every cell (row-major from the top), or the
/// cell that ran out of variants. `domains` restricts `(cell, variants)`;
/// `fixed` decides `(cell, variant)` pairs before the first draw.
pub fn collapse(
    rng: &mut Rng,
    model: &Adjacency,
    domains: &[(usize, Vec<u16>)],
    fixed: &[(usize, usize)],
) -> std::result::Result<Vec<usize>, usize> {
    let (w, h, wrap) = (model.width as usize, model.height as usize, model.wrap);
    let variants = model.weights;
    let mut s = Solver::new(rng, w, h, wrap, variants, model.compat);
    let cells = w * h;
    let n = variants.len();

    let mut keep = vec![false; n];
    for &(c, ref domain) in domains {
        keep.fill(false);
        for &v in domain {
            if let Some(k) = keep.get_mut(usize::from(v)) {
                *k = true;
            }
        }
        for (v, &kept) in keep.iter().enumerate() {
            if !kept {
                s.banish(c, v)?;
            }
        }
    }

    // Eliminate variants that have zero compatibility in any present neighbour direction.
    for c in 0..cells {
        for v in 0..n {
            if !s.has(c, v) {
                continue;
            }
            let mut dead = false;
            for d in 0..4 {
                if neighbour(c, d, w, h, wrap).is_some() && s.support[(c * n + v) * 4 + d] == 0 {
                    dead = true;
                    break;
                }
            }
            if dead {
                s.banish(c, v)?;
            }
        }
    }

    // Apply fixed cells before the first draw.
    for &(c, v) in fixed {
        if !s.has(c, v) {
            return Err(c);
        }
        for other in 0..n {
            if other != v && s.has(c, other) {
                s.banish(c, other)?;
            }
        }
    }
    s.propagate()?;

    // Decision stack for bounded backtracking: (trail_mark, prop_mark, cell, tried_variant).
    const MAX_BACKTRACKS: usize = 64;
    let mut backtracks = 0usize;
    let mut decisions: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut weights = vec![0.0f64; n];

    while let Some(c) = s.next_cell() {
        let has_pos = s.pos_count[c] > 0;
        for (v, wt) in weights.iter_mut().enumerate() {
            *wt = if s.has(c, v) {
                if has_pos { s.weights_ok(v) } else { 1.0 }
            } else {
                0.0
            };
        }
        let chosen = weighted(rng, &weights).ok_or(c)?;
        let mark = s.trail.len();
        let prop_mark = s.prop_trail.len();
        match s.collapse_to(c, chosen) {
            Ok(()) => {
                decisions.push((mark, prop_mark, c, chosen));
            }
            Err(conflict) => {
                // Undo the failed collapse and banish `chosen` from `c`; if that
                // also contradicts, walk back up the decision stack.
                let mut err_cell = conflict;
                s.undo_to(mark, prop_mark);
                let mut cur = Some((c, chosen));
                loop {
                    if backtracks >= MAX_BACKTRACKS {
                        return Err(err_cell);
                    }
                    backtracks += 1;
                    if let Some((bc, bv)) = cur.take()
                        && s.banish(bc, bv).and_then(|()| s.propagate()).is_ok()
                    {
                        break;
                    }
                    let Some((prev_mark, prev_prop, prev_c, prev_v)) = decisions.pop() else {
                        return Err(err_cell);
                    };
                    err_cell = prev_c;
                    s.undo_to(prev_mark, prev_prop);
                    cur = Some((prev_c, prev_v));
                }
            }
        }
    }

    let mut result = Vec::with_capacity(cells);
    for c in 0..cells {
        let v = (0..n)
            .find(|&v| s.has(c, v))
            .expect("a decided cell has one variant");
        result.push(v);
    }
    Ok(result)
}
