//! Classification: biome weights from an authored table over any fields
//! (temperature, rainfall, height, slope, wetness, a mask), material
//! weights from each biome's palette, and blend maps: the strongest four
//! biome or material ids per sample with their blend weights.
//!
//! The table is the game's data: a stage here holds no biome, no material
//! and no threshold. Every weight is a product of smooth bands, normalised
//! over the table, so where two biomes meet their weights cross over the
//! bands' fades with no step, and tiles agree on their edges (a sample's
//! weight reads its own inputs alone).

use crate::graph::{Context, Layer, Stage};
use crate::region::{Field, Region};
use og_core::hash::StableHasher;

/// One condition of a rule: input field `input` (an index into the stage's
/// inputs) inside `range`, fading to nothing over `fade` beyond each end
/// (smoothstep; 0 is a hard edge).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub input: usize,
    pub range: [f32; 2],
    pub fade: f32,
}

impl Band {
    /// 1 inside the range, falling smoothly to 0 over `fade` outside it.
    pub fn at(&self, v: f32) -> f32 {
        let [a, b] = self.range;
        if self.fade <= 0.0 {
            return if v >= a && v <= b { 1.0 } else { 0.0 };
        }
        smoothstep((v - (a - self.fade)) / self.fade) * (1.0 - smoothstep((v - b) / self.fade))
    }
}

/// A row of a table: its `weight` times every band.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub weight: f32,
    pub bands: Vec<Band>,
}

impl Rule {
    fn check(&self, inputs: usize, what: &str) -> Result<(), String> {
        if !(self.weight.is_finite() && self.weight >= 0.0) {
            return Err(format!("{what}.weight must be finite and not negative"));
        }
        for b in &self.bands {
            if b.input >= inputs {
                return Err(format!("{what}: band input {} of {inputs} inputs", b.input));
            }
            let [a, z] = b.range;
            if a.is_nan() || z.is_nan() || a > z {
                return Err(format!("{what}: a band's range must ascend"));
            }
            if !(b.fade.is_finite() && b.fade >= 0.0) {
                return Err(format!(
                    "{what}: a band's fade must be finite and not negative"
                ));
            }
        }
        Ok(())
    }

    fn at(&self, inputs: &[&Field<f32>], i: usize) -> f32 {
        self.bands
            .iter()
            .fold(self.weight, |w, b| w * b.at(inputs[b.input].data[i]))
    }
}

fn region_of(inputs: &[&Field<f32>]) -> Result<Region, String> {
    let region = inputs
        .first()
        .ok_or("classify: at least one input field")?
        .region;
    if inputs.iter().any(|f| f.region != region) {
        return Err("classify: every input over the same region".into());
    }
    Ok(region)
}

fn zeros(region: Region, count: usize) -> Vec<Field<f32>> {
    (0..count)
        .map(|_| Field {
            region,
            data: vec![0.0; region.len()],
        })
        .collect()
}

/// Each biome's weight, one field per row of `table` in its order: the
/// row's rule over `inputs`, normalised so a sample's weights sum to 1
/// (all 0 where no row reaches it).
pub fn biomes(inputs: &[&Field<f32>], table: &[Rule]) -> Result<Vec<Field<f32>>, String> {
    let region = region_of(inputs)?;
    for (k, rule) in table.iter().enumerate() {
        rule.check(inputs.len(), &format!("biome {k}"))?;
    }
    let mut out = zeros(region, table.len());
    let mut w = vec![0.0f32; table.len()];
    for i in 0..region.len() {
        for (k, rule) in table.iter().enumerate() {
            w[k] = rule.at(inputs, i);
        }
        normalise(&mut w);
        for (field, &v) in out.iter_mut().zip(&w) {
            field.data[i] = v;
        }
    }
    Ok(out)
}

/// One entry of a biome's palette: material `material` where `rule` holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub material: u16,
    pub rule: Rule,
}

/// Each material's weight, one field per id up to the highest a palette
/// names: within each biome its palette's rules over `inputs`, normalised
/// to sum to 1 (a biome no entry reaches gives nothing), times the biome's
/// weight, summed over the biomes. `ids` and `weights` are the biomes'
/// [`blend_map`]; `palettes[k]` paints biome `k`.
pub fn materials(
    ids: &Field<u32>,
    weights: &Field<[u8; 4]>,
    palettes: &[Vec<Paint>],
    inputs: &[&Field<f32>],
) -> Result<Vec<Field<f32>>, String> {
    let region = ids.region;
    if weights.region != region || inputs.iter().any(|f| f.region != region) {
        return Err("materials: the biome map and every input over one region".into());
    }
    for (k, palette) in palettes.iter().enumerate() {
        for (j, p) in palette.iter().enumerate() {
            p.rule
                .check(inputs.len(), &format!("palette {k} entry {j}"))?;
        }
    }
    if let Some(id) = ids
        .data
        .iter()
        .zip(&weights.data)
        .flat_map(|(i, w)| i.to_le_bytes().into_iter().zip(*w))
        .find(|&(id, w)| w > 0 && usize::from(id) >= palettes.len())
    {
        return Err(format!(
            "materials: biome {} has no palette ({} palettes)",
            id.0,
            palettes.len()
        ));
    }
    let count = palettes
        .iter()
        .flatten()
        .map(|p| usize::from(p.material) + 1)
        .max()
        .unwrap_or(0);
    let mut out = zeros(region, count);
    let mut w = Vec::new();
    for i in 0..region.len() {
        for (id, b) in ids.data[i].to_le_bytes().into_iter().zip(weights.data[i]) {
            if b == 0 {
                continue;
            }
            let palette = &palettes[usize::from(id)];
            w.clear();
            w.extend(palette.iter().map(|p| p.rule.at(inputs, i)));
            normalise(&mut w);
            let b = f32::from(b) / 255.0;
            for (p, &v) in palette.iter().zip(&w) {
                out[usize::from(p.material)].data[i] += b * v;
            }
        }
    }
    Ok(out)
}

/// The blend map of `weights` (one field per id, as [`biomes`] or
/// [`materials`] write them, at most 256): the four strongest ids per
/// sample, strongest first, packed as bytes of a `u32` (the first in the
/// lowest byte), and their weights in 255ths summing to 255 (all 0 where
/// no id reaches the sample; an unused slot has id 0 and weight 0). The
/// fifth strongest weight is taken from the four kept before they are
/// normalised, so an id leaving the four fades out instead of dropping a
/// step. Ties keep the lower id.
pub fn blend_map(weights: &[Field<f32>]) -> Result<(Field<u32>, Field<[u8; 4]>), String> {
    let region = weights
        .first()
        .ok_or("blend map: at least one weight field")?
        .region;
    if weights.len() > 256 {
        return Err(format!("blend map: {} ids, at most 256", weights.len()));
    }
    if weights.iter().any(|f| f.region != region) {
        return Err("blend map: every weight over the same region".into());
    }
    let mut ids = Vec::with_capacity(region.len());
    let mut shares = Vec::with_capacity(region.len());
    for i in 0..region.len() {
        // The five strongest, strongest first, the lower id first on a tie.
        let mut top = [(0usize, 0.0f32); 5];
        let mut n = 0usize;
        for (id, f) in weights.iter().enumerate() {
            let v = f.data[i];
            if v.is_nan() || v <= 0.0 {
                continue;
            }
            let mut at = n;
            while at > 0 && top[at - 1].1 < v {
                at -= 1;
            }
            if at < 5 {
                for k in (at + 1..5).rev() {
                    top[k] = top[k - 1];
                }
                top[at] = (id, v);
                n = (n + 1).min(5);
            }
        }
        let floor = if n == 5 { top[4].1 } else { 0.0 };
        let mut w = [0.0f32; 4];
        for k in 0..n.min(4) {
            w[k] = top[k].1 - floor;
        }
        let (id, share) = quantise(&top, w);
        ids.push(u32::from_le_bytes(id));
        shares.push(share);
    }
    Ok((
        Field { region, data: ids },
        Field {
            region,
            data: shares,
        },
    ))
}

/// `w` in 255ths summing to 255: each floored, then the remainder to the
/// largest fractions (the earlier slot on a tie).
fn quantise(top: &[(usize, f32); 5], w: [f32; 4]) -> ([u8; 4], [u8; 4]) {
    let sum: f32 = w.iter().sum();
    let (mut ids, mut weights) = ([0u8; 4], [0u8; 4]);
    if sum.is_nan() || sum <= 0.0 {
        return (ids, weights);
    }
    let mut frac = [0.0f32; 4];
    let mut used = 0u32;
    for k in 0..4 {
        if w[k] > 0.0 {
            ids[k] = top[k].0 as u8;
        }
        let x = (w[k] / sum * 255.0).min(255.0);
        let f = x.floor();
        weights[k] = f as u8;
        frac[k] = if w[k] > 0.0 { x - f } else { -1.0 };
        used += f as u32;
    }
    for _ in used..255 {
        let mut best = 0;
        for k in 1..4 {
            if frac[k] > frac[best] {
                best = k;
            }
        }
        weights[best] += 1;
        frac[best] = -1.0;
    }
    (ids, weights)
}

/// `w` scaled to sum to 1, or left at 0 where it sums to nothing.
fn normalise(w: &mut [f32]) {
    let sum: f32 = w.iter().sum();
    if sum > 0.0 {
        for v in w.iter_mut() {
            *v /= sum;
        }
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The most input fields a [`Biomes`] or [`Materials`] stage reads.
pub const MAX_INPUTS: usize = 8;

const INPUTS: [&str; MAX_INPUTS] = [
    "input0", "input1", "input2", "input3", "input4", "input5", "input6", "input7",
];
const MATERIAL_INPUTS: [&str; MAX_INPUTS + 2] = [
    "biome",
    "biomeWeight",
    "input0",
    "input1",
    "input2",
    "input3",
    "input4",
    "input5",
    "input6",
    "input7",
];

fn hash_rule(h: &mut StableHasher, r: &Rule) {
    h.write_u32(r.weight.to_bits());
    h.write_u32(r.bands.len() as u32);
    for b in &r.bands {
        h.write_u32(b.input as u32);
        h.write_u32(b.range[0].to_bits());
        h.write_u32(b.range[1].to_bits());
        h.write_u32(b.fade.to_bits());
    }
}

fn fields<'a>(layers: &[&'a Layer]) -> Result<Vec<&'a Field<f32>>, String> {
    layers.iter().map(|l| l.f32()).collect()
}

/// [`biomes`] as a stage over `inputs` fields (`input0`, `input1`, …, at
/// least one and at most [`MAX_INPUTS`]), writing its [`blend_map`]:
/// `biome` (ids, `U32`) and `biomeWeight` (`Rgba8`).
#[derive(Clone, Debug, PartialEq)]
pub struct Biomes {
    pub inputs: usize,
    pub table: Vec<Rule>,
}

impl Stage for Biomes {
    fn kind(&self) -> &'static str {
        "biomes"
    }
    fn reads(&self) -> &'static [&'static str] {
        &INPUTS[..self.inputs.min(MAX_INPUTS)]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["biome", "biomeWeight"]
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.inputs as u32);
        h.write_u32(self.table.len() as u32);
        for r in &self.table {
            hash_rule(h, r);
        }
    }
    fn run(&self, _: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        if self
            .table
            .iter()
            .flat_map(|r| &r.bands)
            .any(|b| b.input >= MAX_INPUTS)
        {
            return Err(format!("a band reads input {MAX_INPUTS} or above"));
        }
        let weights = biomes(&fields(i)?, &self.table)?;
        let (ids, shares) = blend_map(&weights)?;
        Ok(vec![Layer::U32(ids), Layer::Rgba8(shares)])
    }
}

/// [`materials`] as a stage: `biome` and `biomeWeight` (a [`Biomes`]
/// stage's outputs) and `inputs` fields (`input0`, …, at most
/// [`MAX_INPUTS`]), writing the materials' [`blend_map`]: `material` (ids,
/// `U32`) and `materialWeight` (`Rgba8`).
#[derive(Clone, Debug, PartialEq)]
pub struct Materials {
    pub inputs: usize,
    /// `palettes[k]` paints biome `k`.
    pub palettes: Vec<Vec<Paint>>,
}

impl Stage for Materials {
    fn kind(&self) -> &'static str {
        "materials"
    }
    fn reads(&self) -> &'static [&'static str] {
        &MATERIAL_INPUTS[..2 + self.inputs.min(MAX_INPUTS)]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["material", "materialWeight"]
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.inputs as u32);
        h.write_u32(self.palettes.len() as u32);
        for palette in &self.palettes {
            h.write_u32(palette.len() as u32);
            for p in palette {
                h.write_u32(u32::from(p.material));
                hash_rule(h, &p.rule);
            }
        }
    }
    fn run(&self, _: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (Layer::U32(ids), Layer::Rgba8(weights)) = (i[0], i[1]) else {
            return Err("expected a biome map (U32 ids, Rgba8 weights)".into());
        };
        if self.inputs > MAX_INPUTS {
            return Err(format!("inputs is {}: at most {MAX_INPUTS}", self.inputs));
        }
        let weights = materials(ids, weights, &self.palettes, &fields(&i[2..])?)?;
        if weights.is_empty() {
            return Err("no palette names a material".into());
        }
        let (ids, shares) = blend_map(&weights)?;
        Ok(vec![Layer::U32(ids), Layer::Rgba8(shares)])
    }
}
