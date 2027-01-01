//! Captured native model inputs, shared by import and face-budget rebuilding.
use super::worn::Surfaces;
use super::*;
use crate::cook::source_schemas::world::{geometry::Geometry, model as input};
use std::sync::{Arc, OnceLock};

pub(crate) struct Prepared {
    input: Arc<input::GeometryModel>,
    /// Which of its plant's individuals this is; 0 is the plant as written.
    individual: u32,
    /// The shape language of the project's look.
    form: og_core::form::Form,
    pub operands: OnceLock<BTreeMap<(String, Option<String>), Mesh>>,
    images: BTreeMap<String, Vec<u8>>,
    surfaces: Surfaces,
    pub hash: Vec<u8>,
}

impl Prepared {
    pub fn new(
        input: Box<input::GeometryModel>,
        mut hash: Vec<u8>,
        surfaces: Surfaces,
        form: og_core::form::Form,
        read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        if !form.is_life() {
            for share in [form.roundness, form.simplicity, form.exaggeration] {
                hash.extend(share.to_le_bytes());
            }
        }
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
        let surfaces = surfaces.with_own(&input)?;
        let mut images: BTreeMap<_, _> = surfaces.images(form).collect();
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
            input: Arc::from(input),
            individual: 0,
            form,
            operands: OnceLock::new(),
            images,
            surfaces,
            hash,
        })
    }

    pub fn process(&self) -> Option<&input::process::Process> {
        self.input.process.as_ref()
    }

    pub fn conform(&self) -> Option<&input::Conform> {
        self.input.conform.as_ref()
    }

    /// Its item of kind plant.
    fn plant(&self) -> Option<&input::plant::Plant> {
        self.input.items.iter().find_map(|i| match &i.input {
            input::ItemInput::Plant(p) => Some(&**p),
            _ => None,
        })
    }

    pub fn grows_plant(&self) -> bool {
        self.plant().is_some()
    }

    /// The models its plant's set cooks to besides itself, in order.
    pub fn others(&self) -> Vec<Self> {
        (1..self.plant().map_or(1, input::plant::Plant::individuals))
            .map(|individual| {
                let mut hash = self.hash.clone();
                hash.extend(individual.to_le_bytes());
                Self {
                    input: self.input.clone(),
                    individual,
                    form: self.form,
                    operands: OnceLock::new(),
                    images: self.images.clone(),
                    surfaces: self.surfaces.clone(),
                    hash,
                }
            })
            .collect()
    }

    /// The plants its description grows as models, itself first; none when it
    /// grows no plant.
    pub fn set(&self) -> Result<Vec<og_shape::generators::plant::Individual>, String> {
        let Some(input) = self.plant() else {
            return Ok(Vec::new());
        };
        let (p, _) =
            super::plant_input::plant(input, &|id, node| self.operand(id, node), self.form)?;
        Ok((0..input.individuals())
            .map(|at| og_shape::generators::plant::individual(&p, at))
            .collect())
    }

    fn operand(&self, id: &str, node: Option<&str>) -> Result<Mesh, String> {
        self.operands
            .get()
            .and_then(|m| m.get(&(id.to_string(), node.map(str::to_string))))
            .cloned()
            .ok_or_else(|| format!("{id}: modelGeometry has no imported operand"))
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
    /// a plant's crown drawn as `canopy`. One with an `sdfGeometry`, whose
    /// function takes seconds to minutes to mesh and paint, is made once and
    /// then read from `cache`.
    pub fn glb(
        &self,
        budget: u32,
        canopy: og_shape::generators::Canopy,
        cache: Option<&std::path::Path>,
    ) -> Result<(Vec<u8>, f64), String> {
        fn sdf(g: &Geometry) -> bool {
            match g {
                Geometry::SdfGeometry(_) => true,
                Geometry::CsgGeometry(d) => sdf(&d.1.a.geometry) || sdf(&d.1.b.geometry),
                Geometry::MergeGeometries(d) => d.1.parts.iter().any(|p| sdf(&p.geometry)),
                _ => false,
            }
        }
        let slow = (self.input.items.iter())
            .any(|i| matches!(&i.input, input::ItemInput::Part(p) if sdf(&p.geometry)));
        // Another model's mesh is no part of the key.
        let store = cache
            .filter(|_| slow && self.references().is_empty())
            .map(|p| crate::cook::cache::Store::new(p.to_owned()));
        let Some(store) = store else {
            return self.build(budget, canopy);
        };
        let of = [budget.to_le_bytes(), (canopy as u32).to_le_bytes()].concat();
        let mut inputs = vec![self.hash.as_slice(), &of];
        for (name, bytes) in &self.images {
            inputs.extend([name.as_bytes(), bytes]);
        }
        // The functions it may call are shaders' as well.
        let areas = [crate::format::Area::Model, crate::format::Area::Shader];
        let key = crate::cook::cache::key(&areas, "sdf-model", &inputs);
        if let Some((mut glb, _)) = store.action(&key)
            && let Some(at) = glb.len().checked_sub(8)
            && let Ok(detail) = glb.split_off(at).try_into()
        {
            return Ok((glb, f64::from_le_bytes(detail)));
        }
        let (glb, detail) = self.build(budget, canopy)?;
        let _ = store.put_action(&key, &[&glb[..], &detail.to_le_bytes()].concat(), &[]);
        Ok((glb, detail))
    }

    fn build(
        &self,
        budget: u32,
        canopy: og_shape::generators::Canopy,
    ) -> Result<(Vec<u8>, f64), String> {
        let input = &self.input;
        let models = |id: &str, node: Option<&str>| self.operand(id, node);
        let worn = &self.surfaces;
        let read: &native::Read<'_> = &|file| self.read(file);
        let b = native::build(
            input,
            self.individual,
            (1.0, Some(read)),
            self.form,
            canopy,
            &models,
            worn,
        )?;
        if budget == 0 || b.drawn <= budget as usize {
            return Ok((b.bin.finish(b.json)?, 1.0));
        }
        let (mut lo, mut hi) = (0u32, 256u32);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if native::build(
                input,
                self.individual,
                (f64::from(mid) / 256.0, None),
                self.form,
                canopy,
                &models,
                worn,
            )?
            .drawn
                <= budget as usize
            {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let detail = f64::from(lo) / 256.0;
        let b = native::build(
            input,
            self.individual,
            (detail, Some(read)),
            self.form,
            canopy,
            &models,
            worn,
        )?;
        Ok((b.bin.finish(b.json)?, detail))
    }
}
