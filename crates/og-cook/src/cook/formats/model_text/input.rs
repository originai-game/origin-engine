//! Captured native model inputs, shared by import and face-budget rebuilding.
use super::*;
use crate::cook::source_schemas::world::{geometry::Geometry, model as input};
use std::sync::OnceLock;

pub(crate) struct Prepared {
    input: Box<input::GeometryModel>,
    pub operands: OnceLock<BTreeMap<(String, Option<String>), Mesh>>,
    images: BTreeMap<String, Vec<u8>>,
    pub hash: Vec<u8>,
}

impl Prepared {
    pub fn new(
        input: Box<input::GeometryModel>,
        mut hash: Vec<u8>,
        read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        let mut paths = Vec::new();
        let mut surface = |m: &crate::cook::source_schemas::world::materials::Material| {
            paths.extend(
                [&m.map, &m.normal_map, &m.metalness_map, &m.ao_map]
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
        };
        for item in &input.items {
            if let input::ItemInput::Material(m) = &item.input {
                surface(m);
            }
        }
        if input
            .items
            .iter()
            .any(|i| matches!(i.input, input::ItemInput::Human(_)))
        {
            hash.extend(crate::cook::formats::human_model::digest()?.bytes());
        }
        if let Some(f) = &input.fracture {
            for m in [&f.interior, &f.mortar].into_iter().flatten() {
                surface(m);
            }
        }
        if let Some(p) = input.process.as_ref().and_then(|p| p.project.as_ref()) {
            paths.extend(p.views.iter().map(|v| v.image.clone()));
        }
        paths.sort();
        paths.dedup();
        let mut images = BTreeMap::new();
        for path in paths {
            if !path.starts_with("assets/") && !path.starts_with("sources/") {
                return Err(format!(
                    "{path}: model inputs belong under the owning module's assets/ or sources/"
                ));
            }
            let bytes = read(&path)?;
            images.insert(path, bytes);
        }
        Ok(Self {
            input,
            operands: OnceLock::new(),
            images,
            hash,
        })
    }

    pub fn process(&self) -> Option<&input::process::Process> {
        self.input.process.as_ref()
    }

    pub fn conform(&self) -> Option<&input::Conform> {
        self.input.conform.as_ref()
    }

    /// Whether it grows a plant (an item of kind plant).
    pub fn grows_plant(&self) -> bool {
        self.input
            .items
            .iter()
            .any(|i| matches!(i.input, input::ItemInput::Plant(_)))
    }

    pub fn options(&self) -> Option<&input::ModelOptions> {
        self.input.options.as_ref()
    }

    pub fn fracture(&self) -> Result<Option<crate::cook::fracture::Settings>, String> {
        self.input
            .fracture
            .as_ref()
            .map(crate::cook::fracture::Settings::from_input)
            .transpose()
    }

    pub fn references(&self) -> Vec<(String, Option<String>)> {
        fn geometry(g: &Geometry, out: &mut Vec<(String, Option<String>)>) {
            match g {
                Geometry::ModelGeometry(d) => out.push((d.source.id.clone(), d.node.clone())),
                Geometry::CsgGeometry(d) => {
                    geometry(&d.1.a.geometry, out);
                    geometry(&d.1.b.geometry, out);
                }
                Geometry::MergeGeometries(d) => {
                    for p in &d.1.parts {
                        geometry(&p.geometry, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for item in &self.input.items {
            match &item.input {
                input::ItemInput::Part(p) => geometry(&p.geometry, &mut out),
                input::ItemInput::Plant(p) => {
                    for g in [&p.leaf_geometry, &p.flower_geometry].into_iter().flatten() {
                        geometry(g, &mut out);
                    }
                }
                _ => {}
            }
        }
        out.sort();
        out.dedup();
        out
    }

    pub fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        self.images
            .get(file)
            .cloned()
            .ok_or_else(|| format!("{file}: not a captured model input"))
    }

    /// The model as a glTF binary within `budget` triangles (0: as written),
    /// a plant's crown drawn as `canopy`.
    pub fn glb(
        &self,
        budget: u32,
        canopy: og_shape::generators::Canopy,
    ) -> Result<(Vec<u8>, f64), String> {
        let input = &self.input;
        let models = |id: &str, node: Option<&str>| {
            self.operands
                .get()
                .and_then(|m| m.get(&(id.to_string(), node.map(str::to_string))))
                .cloned()
                .ok_or_else(|| format!("{id}: modelGeometry has no imported operand"))
        };
        let b = native::build(input, 1.0, canopy, &models)?;
        if budget == 0 || b.drawn <= budget as usize {
            return Ok((b.bin.finish(b.json)?, 1.0));
        }
        let (mut lo, mut hi) = (0u32, 256u32);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if native::build(input, f64::from(mid) / 256.0, canopy, &models)?.drawn
                <= budget as usize
            {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let detail = f64::from(lo) / 256.0;
        let b = native::build(input, detail, canopy, &models)?;
        Ok((b.bin.finish(b.json)?, detail))
    }
}
