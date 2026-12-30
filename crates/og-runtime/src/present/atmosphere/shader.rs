//! Material shaders: `og.load.shader`, `og.render.shaderMaterial`,
//! `og.render.setMaterialShader` and `og.render.setShaderParam`.

use crate::engine::engine;
use crate::host::wire;
use crate::world::assets::numbers::{self, Place};
use crate::world::assets::{Assets, index_of};

/// `og.load.shader`: a cooked shader, added to the scene once per path.
pub fn og_load_shader(world: u32, path: String) -> Result<u64, String> {
    (|| -> Result<u64, String> {
        let eng = engine(world)?;
        Ok(crate::world::assets::handle(load_shader(&eng, &path)?))
    })()
}

/// A cooked shader's load index, added to the scene once per path (an
/// effect material's hook loads it too, `crate::present::effect`).
pub(crate) fn load_shader(eng: &crate::engine::Engine, path: &str) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(&i) = eng.render.borrow().atmo.shader_paths.get(&id) {
        return Ok(i);
    }
    let (shader, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let shader = bundle
            .shader(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (shader, owner)
    };
    let mut rs = eng.render.borrow_mut();
    let h = rs.scene.add_shader(shader);
    rs.atmo.shaders.push(h);
    let i = rs.atmo.shaders.len() - 1;
    rs.atmo.shader_paths.insert(id, i);
    if let Some(b) = owner {
        rs.shader_bundles.insert(i, b);
    }
    Ok(i)
}

pub fn og_render_shader_material(
    world: u32,
    shader: f64,
    desc: Option<&[u8]>,
) -> Result<u64, String> {
    (|| -> Result<u64, String> {
        let eng = engine(world)?;
        let typed: wire::StandardMaterialDesc = wire::decode(desc, "desc")?;
        let given: wire::WireValue = wire::decode(desc, "desc")?;
        let rs = eng.render.borrow();
        let s = crate::world::assets::index_of(shader)
            .filter(|i| !rs.released_shaders.contains(i))
            .and_then(|i| rs.atmo.shaders.get(i).copied())
            .ok_or_else(|| format!("shader {shader} is not loaded in this world"))?;
        let m = crate::host::api::material(
            og_render::StandardMaterial::default(),
            &typed,
            &given,
            &rs.textures,
            &rs.texture_arrays,
        )?;
        drop(rs);
        let identity = crate::host::api::material_identity(&eng.assets.borrow(), given);
        let name = Assets::made_name(
            "og.render.shaderMaterial",
            &[&shader.to_le_bytes(), &identity],
        );
        let number = match numbers::place(&eng, numbers::Kind::Material, &name)? {
            Place::Held(i) => return Ok(crate::host::api::material_handle(i)),
            Place::New(number) => number,
        };
        let mut rs = eng.render.borrow_mut();
        let handle = rs.scene.add_standard_material(m);
        rs.scene.set_material_shader(handle, Some(s));
        let handle = crate::host::api::material_handle(rs.materials.put(number, handle));
        eng.assets.borrow_mut().made_as("Material", handle, name);
        Ok(handle)
    })()
}

/// og.render.setMaterialShader: an OGWire shader handle or null.
pub fn og_render_set_material_shader(
    world: u32,
    material: f64,
    shader: &[u8],
) -> Result<(), String> {
    let r = (|| -> Result<(), String> {
        let eng = engine(world)?;
        let shader: Option<u64> = crate::host::wire::decode(Some(shader), "shader")?;
        let mut rs = eng.render.borrow_mut();
        let h = crate::world::assets::index_of(material)
            .and_then(|i| rs.materials.get(i).copied())
            .filter(|m| rs.scene.contains_material(*m))
            .ok_or_else(|| format!("material {material} is not alive"))?;
        let s = match shader {
            None => None,
            Some(handle) => Some(
                crate::world::assets::index_of(handle as f64)
                    .filter(|i| !rs.released_shaders.contains(i))
                    .and_then(|i| rs.atmo.shaders.get(i).copied())
                    .ok_or_else(|| format!("shader {handle} is not loaded in this world"))?,
            ),
        };
        if !rs.scene.set_material_shader(h, s) {
            return Err(format!("material {material} is not a standard material"));
        }
        numbers::changed(&eng, index_of(material).expect("a live material's"));
        Ok(())
    })();
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn og_render_set_shader_param(
    world: u32,
    material: f64,
    name: String,
    value: &[u8],
) -> Result<(), String> {
    let r = (|| -> Result<(), String> {
        let eng = engine(world)?;
        let value: Vec<f32> = wire::decode(Some(value), "value")?;
        let mut rs = eng.render.try_borrow_inputs().expect("render state");
        let submitted = rs.submitted_frame();
        let scene = submitted.map_or_else(|| &rs.scene, |f| f.scene);
        let no_shader = || {
            format!(
                "material {material} has no shader (make it with og.render.shaderMaterial or give it one with og.render.setMaterialShader)"
            )
        };
        let index = index_of(material);
        if rs.deferred_materials.iter().any(|(i, _)| Some(*i) == index) {
            return Err(no_shader());
        }
        let h = index
            .and_then(|i| rs.materials.get(i).copied())
            .filter(|m| scene.contains_material(*m))
            .ok_or_else(|| format!("material {material} is not alive"))?;
        let (shader, _) = scene.material_shader(h).ok_or_else(no_shader)?;
        numbers::changed(&eng, index.expect("a live material's"));
        let accepted = if submitted.is_some() {
            if scene.shaders()[shader.index()].param(&name).is_some() {
                rs.deferred_params
                    .push(crate::present::extract::ParamUpdate::Material(
                        h, name, value,
                    ));
                return Ok(());
            }
            false
        } else {
            rs.scene.set_shader_param(h, &name, &value)
        };
        if !accepted {
            return Err(format!(
                "the material's shader declares no parameter '{name}'"
            ));
        }
        Ok(())
    })();
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}
